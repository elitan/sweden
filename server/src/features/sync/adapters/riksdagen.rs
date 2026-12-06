//! Tier 1 adapter: `https://data.riksdagen.se` (ministers, historical tenures, and parliamentary documents).

use std::collections::HashSet;
use std::sync::Arc;

use anyhow::Context;
use chrono::{NaiveDate, Utc};
use reqwest::Client;
use serde_json::Value;
use tokio::sync::Semaphore;
use tracing::{debug, warn};

use crate::db::{
    ChainDocumentLinkSource, DocumentDocType, DocumentOutcome, DocumentSourceSystem, SyncRunMode,
    TenureRoleKind,
};
use crate::features::sync::adapters::{
    IngestedDocument, IngestedPerson, IngestedTenure, Tier1Payload, json_one_or_many, json_str,
    parse_date_prefix,
};
use crate::features::sync::chain_linker::{ExplicitDocEdge, format_canonical_code};
use crate::features::sync::slug::{department_code_from_committee, normalize_department_code};

const BASE_URL: &str = "https://data.riksdagen.se";
const MIN_TENURE_DATE: &str = "2022-10-01";

/// Fetch active & recent historical ministers (`typ == "Departement"`) and parliamentary documents.
pub async fn fetch_tier1(client: &Client, mode: SyncRunMode) -> anyhow::Result<Tier1Payload> {
    let today = Utc::now().date_naive();
    let (people, tenures) = fetch_ministers(client, today).await?;
    let (documents, edges) = fetch_documents(client, mode).await?;
    Ok(Tier1Payload {
        people,
        tenures,
        documents,
        edges,
    })
}

async fn fetch_ministers(
    client: &Client,
    today: NaiveDate,
) -> anyhow::Result<(Vec<IngestedPerson>, Vec<IngestedTenure>)> {
    let url = format!("{BASE_URL}/personlista/?utformat=json&rdlstatus=samtliga");
    let body: Value = client
        .get(&url)
        .send()
        .await
        .context("requesting Riksdagen personlista")?
        .error_for_status()
        .context("Riksdagen personlista returned error status")?
        .json()
        .await
        .context("parsing Riksdagen personlista JSON")?;

    let min_date = NaiveDate::parse_from_str(MIN_TENURE_DATE, "%Y-%m-%d").expect("valid constant");
    let persons = json_one_or_many(body.pointer("/personlista/person"));

    let mut people = Vec::new();
    let mut tenures = Vec::new();
    let mut seen_people = HashSet::new();

    for p in persons {
        let upps = json_one_or_many(p.pointer("/personuppdrag/uppdrag"));
        let mut person_tenures = Vec::new();

        for u in upps {
            if json_str(u, "typ") != Some("Departement") {
                continue;
            }
            let Some(valid_from) = json_str(u, "from").and_then(parse_date_prefix) else {
                continue;
            };
            let valid_to = json_str(u, "tom").and_then(parse_date_prefix);

            // Keep all tenures active on or after 2022-10-01 so recent reshuffle history is preserved
            if let Some(end) = valid_to
                && end < min_date
            {
                continue;
            }

            let raw_dept = json_str(u, "organ_kod").or_else(|| {
                u.get("uppgift")
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.first())
                    .and_then(|v| v.as_str())
            });
            let Some(dept_code) = raw_dept.and_then(normalize_department_code) else {
                continue;
            };

            let role_title = json_str(u, "roll_kod").unwrap_or("Statsråd").to_string();
            let role_kind = if role_title.eq_ignore_ascii_case("statsminister") {
                TenureRoleKind::PrimeMinister
            } else {
                TenureRoleKind::Minister
            };
            let is_current = valid_from <= today && valid_to.is_none_or(|end| end >= today);

            person_tenures.push((
                dept_code, role_title, role_kind, valid_from, valid_to, is_current,
            ));
        }

        if person_tenures.is_empty() {
            continue;
        }

        // `sourceid` is always populated (even when `intressent_id` is empty for new ministers)
        let external_id = json_str(p, "sourceid")
            .or_else(|| json_str(p, "hangar_guid"))
            .or_else(|| json_str(p, "intressent_id"))
            .map(ToOwned::to_owned);
        let Some(external_id) = external_id else {
            continue;
        };

        let first_name = json_str(p, "tilltalsnamn").unwrap_or("").to_string();
        let last_name = json_str(p, "efternamn").unwrap_or("").to_string();
        let full_name = format!("{first_name} {last_name}").trim().to_string();
        if full_name.is_empty() {
            continue;
        }

        let intressent_id = json_str(p, "intressent_id").map(ToOwned::to_owned);
        let party = json_str(p, "parti").map(ToOwned::to_owned);
        let portrait_url = json_str(p, "bild_url_192")
            .or_else(|| json_str(p, "bild_url_80"))
            .map(ToOwned::to_owned);
        let source_url = json_str(p, "person_url_xml").map(ToOwned::to_owned);

        if seen_people.insert(external_id.clone()) {
            people.push(IngestedPerson {
                external_id: external_id.clone(),
                intressent_id,
                full_name,
                first_name,
                last_name,
                party,
                portrait_url,
                source_url: source_url.clone(),
            });
        }

        for (dept_code, role_title, role_kind, valid_from, valid_to, is_current) in person_tenures {
            tenures.push(IngestedTenure {
                person_external_id: external_id.clone(),
                department_code: dept_code.to_string(),
                reports_to_name: None,
                role_title,
                role_kind,
                valid_from,
                valid_to,
                is_current,
                source_system: "riksdagen".to_string(),
                source_url: source_url.clone(),
            });
        }
    }

    debug!(
        people = people.len(),
        tenures = tenures.len(),
        "fetched Riksdagen ministers and tenures"
    );
    Ok((people, tenures))
}

struct DocQuery {
    doktyp: &'static str,
    doc_type: DocumentDocType,
    rm: Option<&'static str>,
    limit: usize,
    fetch_status: bool,
}

async fn fetch_documents(
    client: &Client,
    mode: SyncRunMode,
) -> anyhow::Result<(Vec<IngestedDocument>, Vec<ExplicitDocEdge>)> {
    // In `sample` mode we pull a balanced slice across the latest 2026/27 session AND
    // completed 2025/26 items (decided committee reports + answered questions/interpellations)
    // so Cycle Time, Answer SLA, Friction, and 12-week Sparkline all operate on genuine data.
    let queries = match mode {
        SyncRunMode::Sample => vec![
            DocQuery {
                doktyp: "prop",
                doc_type: DocumentDocType::Prop,
                rm: Some("2026/27"),
                limit: 18,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "prop",
                doc_type: DocumentDocType::Prop,
                rm: Some("2025/26"),
                limit: 20,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "bet",
                doc_type: DocumentDocType::Bet,
                rm: Some("2026/27"),
                limit: 15,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "bet",
                doc_type: DocumentDocType::Bet,
                rm: Some("2025/26"),
                limit: 22,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "ip",
                doc_type: DocumentDocType::Ip,
                rm: None,
                limit: 22,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "fr",
                doc_type: DocumentDocType::Fr,
                rm: None,
                limit: 28,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "dir",
                doc_type: DocumentDocType::Dir,
                rm: None,
                limit: 15,
                fetch_status: false,
            },
            DocQuery {
                doktyp: "sou",
                doc_type: DocumentDocType::Sou,
                rm: None,
                limit: 15,
                fetch_status: false,
            },
            DocQuery {
                doktyp: "sfs",
                doc_type: DocumentDocType::Sfs,
                rm: None,
                limit: 10,
                fetch_status: false,
            },
        ],
        SyncRunMode::Full => vec![
            DocQuery {
                doktyp: "prop",
                doc_type: DocumentDocType::Prop,
                rm: Some("2026/27"),
                limit: 80,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "prop",
                doc_type: DocumentDocType::Prop,
                rm: Some("2025/26"),
                limit: 120,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "bet",
                doc_type: DocumentDocType::Bet,
                rm: Some("2026/27"),
                limit: 80,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "bet",
                doc_type: DocumentDocType::Bet,
                rm: Some("2025/26"),
                limit: 120,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "ip",
                doc_type: DocumentDocType::Ip,
                rm: None,
                limit: 120,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "fr",
                doc_type: DocumentDocType::Fr,
                rm: None,
                limit: 150,
                fetch_status: true,
            },
            DocQuery {
                doktyp: "dir",
                doc_type: DocumentDocType::Dir,
                rm: None,
                limit: 60,
                fetch_status: false,
            },
            DocQuery {
                doktyp: "sou",
                doc_type: DocumentDocType::Sou,
                rm: None,
                limit: 60,
                fetch_status: false,
            },
            DocQuery {
                doktyp: "sfs",
                doc_type: DocumentDocType::Sfs,
                rm: None,
                limit: 40,
                fetch_status: false,
            },
        ],
    };

    let mut raw_docs: Vec<(DocumentDocType, bool, Value)> = Vec::new();
    let mut seen_ids: HashSet<String> = HashSet::new();

    for q in queries {
        let mut url = format!(
            "{BASE_URL}/dokumentlista/?doktyp={}&utformat=json&sz={}&sort=datum&sortorder=desc",
            q.doktyp, q.limit
        );
        if let Some(rm) = q.rm {
            url.push_str("&rm=");
            url.push_str(rm);
        }
        match client.get(&url).send().await {
            Ok(resp) => match resp.error_for_status() {
                Ok(ok_resp) => match ok_resp.json::<Value>().await {
                    Ok(body) => {
                        for item in json_one_or_many(body.pointer("/dokumentlista/dokument")) {
                            if let Some(dok_id) = json_str(item, "dok_id")
                                && seen_ids.insert(dok_id.to_string())
                            {
                                raw_docs.push((q.doc_type, q.fetch_status, item.clone()));
                            }
                        }
                    }
                    Err(e) => warn!(url, error = %e, "failed parsing Riksdagen dokumentlista JSON"),
                },
                Err(e) => warn!(url, error = %e, "Riksdagen dokumentlista HTTP error"),
            },
            Err(e) => warn!(url, error = %e, "failed requesting Riksdagen dokumentlista"),
        }
    }

    // Fetch `dokumentstatus/{dok_id}.json` concurrently with bounded parallelism
    let sem = Arc::new(Semaphore::new(8));
    let mut handles = Vec::with_capacity(raw_docs.len());

    for (doc_type, fetch_status, item) in raw_docs {
        let client = client.clone();
        let sem = sem.clone();
        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.ok()?;
            build_document(&client, doc_type, fetch_status, &item).await
        }));
    }

    let mut documents = Vec::new();
    let mut edges = Vec::new();
    for handle in handles {
        if let Ok(Some((doc, doc_edges))) = handle.await {
            documents.push(doc);
            edges.extend(doc_edges);
        }
    }

    debug!(
        documents = documents.len(),
        edges = edges.len(),
        "fetched Riksdagen documents and status metadata"
    );
    Ok((documents, edges))
}

async fn build_document(
    client: &Client,
    doc_type: DocumentDocType,
    fetch_status: bool,
    item: &Value,
) -> Option<(IngestedDocument, Vec<ExplicitDocEdge>)> {
    let dok_id = json_str(item, "dok_id")?.to_string();
    let title = json_str(item, "titel")
        .or_else(|| json_str(item, "rubrik"))
        .unwrap_or(&dok_id)
        .to_string();
    let rm = json_str(item, "rm").map(ToOwned::to_owned);
    let designation = json_str(item, "beteckning").map(ToOwned::to_owned);
    let published_date = json_str(item, "datum")
        .or_else(|| json_str(item, "publicerad"))
        .and_then(parse_date_prefix)?;
    let organ = json_str(item, "organ");

    let committee_code = if doc_type == DocumentDocType::Bet {
        organ.map(ToOwned::to_owned)
    } else {
        None
    };

    let mut department_code = organ
        .and_then(normalize_department_code)
        .or_else(|| {
            committee_code
                .as_deref()
                .and_then(department_code_from_committee)
        })
        .map(ToOwned::to_owned);

    if department_code.is_none()
        && doc_type == DocumentDocType::Prop
        && (title.starts_with("Budgetpropositionen") || title.contains("Ålderspensionssystemet"))
    {
        department_code = Some("Fi".to_string());
    }

    let mut status_text = json_str(item, "status").map(ToOwned::to_owned);
    let mut submitted_date = Some(published_date);
    let mut answered_date: Option<NaiveDate> = None;
    let mut decided_date: Option<NaiveDate> = None;
    let mut addressed_intressent_id: Option<String> = None;
    let mut outcome: Option<DocumentOutcome> = None;
    let mut party_votes_json: Option<Value> = None;
    let mut motions_json: Option<Value> = None;
    let mut edges = Vec::new();

    let summary_excerpt = json_str(item, "summary")
        .map(|s| clean_whitespace_excerpt(s, 1400))
        .filter(|s| !s.is_empty());

    let source_url = match json_str(item, "dokument_url_html") {
        Some(u) if u.starts_with("//") => format!("https:{u}"),
        Some(u) if u.starts_with("http") => u.to_string(),
        _ => format!("{BASE_URL}/dokument/{dok_id}"),
    };

    if fetch_status {
        let status_url = format!("{BASE_URL}/dokumentstatus/{dok_id}.json");
        if let Ok(resp) = client.get(&status_url).send().await
            && let Ok(ok) = resp.error_for_status()
            && let Ok(body) = ok.json::<Value>().await
            && let Some(ds) = body.get("dokumentstatus")
        {
            // Activities: submitted (INL / Överlämnad), answered (BESV), decided (BES)
            for act in json_one_or_many(ds.pointer("/dokaktivitet/aktivitet")) {
                let kod = json_str(act, "kod").unwrap_or("");
                let namn = json_str(act, "namn").unwrap_or("");
                let Some(act_date) = json_str(act, "datum").and_then(parse_date_prefix) else {
                    continue;
                };
                match kod {
                    "INL" | "Överlämnad" => {
                        submitted_date = Some(match submitted_date {
                            Some(prev) => prev.min(act_date),
                            None => act_date,
                        });
                    }
                    "BESV" => {
                        answered_date = Some(act_date);
                    }
                    "BES" => {
                        decided_date = Some(act_date);
                    }
                    _ => {
                        if namn.eq_ignore_ascii_case("Besvarad")
                            || namn.eq_ignore_ascii_case("Svarsdatum")
                        {
                            answered_date = Some(act_date);
                        }
                    }
                }
            }

            // Intressenter: for fr/ip prefer besvaradav then stalldtill; for prop prefer Statsråd2 then Statsråd1
            let ints = json_one_or_many(ds.pointer("/dokintressent/intressent"));
            if matches!(doc_type, DocumentDocType::Fr | DocumentDocType::Ip) {
                addressed_intressent_id = find_intressent(&ints, "besvaradav")
                    .or_else(|| find_intressent(&ints, "stalldtill"));
            } else if doc_type == DocumentDocType::Prop {
                addressed_intressent_id = find_intressent(&ints, "Statsråd2")
                    .or_else(|| find_intressent(&ints, "Statsråd1"));
            }

            // Check `dokuppgift` for department (`inlamnatav`) if still missing
            if department_code.is_none() {
                for upg in json_one_or_many(ds.pointer("/dokuppgift/uppgift")) {
                    if json_str(upg, "kod") == Some("inlamnatav")
                        && let Some(text) = json_str(upg, "text")
                        && let Some(code) = normalize_department_code(text)
                    {
                        department_code = Some(code.to_string());
                    }
                }
            }

            // Update status_text if dokumentstatus has a richer value
            if let Some(st) = json_str(ds.get("dokument").unwrap_or(&Value::Null), "status") {
                status_text = Some(st.to_string());
            }

            // Explicit references (`dokreferens`) for prop <-> bet linking
            for r in json_one_or_many(ds.pointer("/dokreferens/referens")) {
                let rtype = json_str(r, "referenstyp").unwrap_or("");
                let ref_typ = json_str(r, "ref_dok_typ").unwrap_or("");
                let Some(ref_id) = json_str(r, "ref_dok_id") else {
                    continue;
                };
                if matches!(rtype, "behandlar" | "behandlas_i")
                    && matches!(ref_typ, "prop" | "bet" | "skr")
                {
                    let ref_rm = json_str(r, "ref_dok_rm");
                    let ref_bet = json_str(r, "ref_dok_bet");
                    let matched = match ref_typ {
                        "prop" => format_canonical_code(DocumentDocType::Prop, ref_rm, ref_bet),
                        "bet" => format_canonical_code(DocumentDocType::Bet, ref_rm, ref_bet),
                        _ => None,
                    };
                    edges.push(ExplicitDocEdge {
                        from_external_id: dok_id.clone(),
                        to_external_id: ref_id.to_string(),
                        link_source: ChainDocumentLinkSource::RiksdagenRef,
                        matched_citation: matched,
                    });
                }
            }

            // Committee proposal outcomes (`dokutskottsforslag`), party voting & follow-up motions
            if doc_type == DocumentDocType::Bet {
                outcome = classify_committee_outcome(ds, decided_date.is_some());
                party_votes_json = extract_party_votes_json(ds);
                motions_json = extract_motions_json(ds);
            }
        }
    }

    let canonical_code = format_canonical_code(doc_type, rm.as_deref(), designation.as_deref());

    Some((
        IngestedDocument {
            external_id: dok_id,
            doc_type,
            canonical_code,
            parliament_session: rm,
            designation,
            title,
            department_code,
            addressed_intressent_id,
            committee_code,
            published_date,
            submitted_date,
            answered_date,
            decided_date,
            status_text,
            outcome,
            source_system: DocumentSourceSystem::Riksdagen,
            source_url,
            summary_excerpt,
            party_votes_json,
            motions_json,
        },
        edges,
    ))
}

/// Extract party-by-party Riksdag voting results from `dokutskottsforslag.utskottsforslag`.
fn extract_party_votes_json(ds: &Value) -> Option<Value> {
    let mut votes = Vec::new();
    for u in json_one_or_many(ds.pointer("/dokutskottsforslag/utskottsforslag")) {
        let Some(table) = u.pointer("/votering_sammanfattning_html/table") else {
            continue;
        };
        if !table.is_object() {
            continue;
        }
        let point = json_str(u, "punkt").unwrap_or("").to_string();
        let title = json_str(u, "rubrik").unwrap_or("").to_string();
        let decision_type = json_str(u, "beslutstyp").unwrap_or("röstning").to_string();
        let caption = table
            .pointer("/caption/#text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let parse_count = |v: Option<&Value>| -> i64 {
            v.and_then(|x| {
                x.as_i64()
                    .or_else(|| x.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
            })
            .unwrap_or(0)
        };

        let mut parties = Vec::new();
        for row in json_one_or_many(table.pointer("/tbody/tr")) {
            let Some(party) = json_str(row, "th") else {
                continue;
            };
            let tds = row
                .get("td")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            if tds.len() < 4 {
                continue;
            }
            parties.push(serde_json::json!({
                "party": party,
                "yes": parse_count(tds.first()),
                "no": parse_count(tds.get(1)),
                "abstain": parse_count(tds.get(2)),
                "absent": parse_count(tds.get(3)),
            }));
        }

        if parties.is_empty() {
            continue;
        }

        let footer_tds = table
            .pointer("/tfooter/tr/td")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let total_yes = if footer_tds.len() >= 4 {
            parse_count(footer_tds.first())
        } else {
            parties.iter().map(|p| p["yes"].as_i64().unwrap_or(0)).sum()
        };
        let total_no = if footer_tds.len() >= 4 {
            parse_count(footer_tds.get(1))
        } else {
            parties.iter().map(|p| p["no"].as_i64().unwrap_or(0)).sum()
        };
        let total_abstain = if footer_tds.len() >= 4 {
            parse_count(footer_tds.get(2))
        } else {
            parties
                .iter()
                .map(|p| p["abstain"].as_i64().unwrap_or(0))
                .sum()
        };
        let total_absent = if footer_tds.len() >= 4 {
            parse_count(footer_tds.get(3))
        } else {
            parties
                .iter()
                .map(|p| p["absent"].as_i64().unwrap_or(0))
                .sum()
        };

        votes.push(serde_json::json!({
            "point": point,
            "title": title,
            "decisionType": decision_type,
            "caption": caption,
            "parties": parties,
            "totalYes": total_yes,
            "totalNo": total_no,
            "totalAbstain": total_abstain,
            "totalAbsent": total_absent,
        }));
    }

    if votes.is_empty() {
        None
    } else {
        Some(Value::Array(votes))
    }
}

/// Extract opposition follow-up motions (`ref_dok_typ == "mot"`) from `dokreferens.referens`.
fn extract_motions_json(ds: &Value) -> Option<Value> {
    let mut motions = Vec::new();
    for r in json_one_or_many(ds.pointer("/dokreferens/referens")) {
        if json_str(r, "ref_dok_typ") != Some("mot") {
            continue;
        }
        let Some(dok_id) = json_str(r, "ref_dok_id") else {
            continue;
        };
        let rm = json_str(r, "ref_dok_rm").unwrap_or("");
        let bet = json_str(r, "ref_dok_bet").unwrap_or("");
        let code = if !rm.is_empty() && !bet.is_empty() {
            format!("Mot. {rm}:{bet}")
        } else {
            dok_id.to_string()
        };
        let title = json_str(r, "ref_dok_titel")
            .or_else(|| json_str(r, "uppgift"))
            .unwrap_or("")
            .to_string();
        let subtitle = json_str(r, "ref_dok_subtitel").map(ToOwned::to_owned);
        let party = subtitle.as_deref().and_then(extract_trailing_party);
        let source_url =
            format!("https://www.riksdagen.se/sv/dokument-och-lagar/dokument/motion/_{dok_id}/");
        motions.push(serde_json::json!({
            "dokId": dok_id,
            "code": code,
            "title": title,
            "subtitle": subtitle,
            "party": party,
            "sourceUrl": source_url,
        }));
        if motions.len() >= 25 {
            break;
        }
    }

    if motions.is_empty() {
        None
    } else {
        Some(Value::Array(motions))
    }
}

/// Extract party code from e.g. `"av Märta Stenevi m.fl. (MP)"` -> `Some("MP")`.
fn extract_trailing_party(subtitle: &str) -> Option<String> {
    let trimmed = subtitle.trim();
    let open = trimmed.rfind('(')?;
    let close = trimmed.rfind(')')?;
    if close <= open + 1 {
        return None;
    }
    let inside = trimmed[open + 1..close].trim();
    match inside {
        "S" | "SD" | "M" | "V" | "C" | "KD" | "MP" | "L" | "-" => Some(inside.to_string()),
        _ => None,
    }
}

fn find_intressent(ints: &[&Value], role: &str) -> Option<String> {
    ints.iter().find_map(|i| {
        if json_str(i, "roll").is_some_and(|r| r.eq_ignore_ascii_case(role)) {
            json_str(i, "intressent_id").map(ToOwned::to_owned)
        } else {
            None
        }
    })
}

fn classify_committee_outcome(ds: &Value, is_decided: bool) -> Option<DocumentOutcome> {
    let proposals = json_one_or_many(ds.pointer("/dokutskottsforslag/utskottsforslag"));
    if proposals.is_empty() {
        return None;
    }

    let mut saw_rejected = false;
    let mut saw_remarks = false;
    let mut saw_approved = false;

    for p in proposals {
        let forslag = json_str(p, "forslag").unwrap_or("").to_lowercase();
        let vinnare = json_str(p, "vinnare").unwrap_or("").to_lowercase();
        let rubrik = json_str(p, "rubrik").unwrap_or("").to_lowercase();

        if forslag.contains("avslår regeringens")
            || forslag.contains("avslår proposition")
            || (vinnare.contains("reservation") && rubrik.contains("regeringens"))
        {
            saw_rejected = true;
        } else if forslag.contains("tillkännager")
            || forslag.contains("tillkännagivande")
            || forslag.contains("delvis bifall")
            || vinnare.contains("reservation")
        {
            saw_remarks = true;
        } else if forslag.contains("antar regeringens")
            || forslag.contains("bifaller regeringens")
            || forslag.contains("bifaller proposition")
            || forslag.contains("godkänner regeringens")
        {
            saw_approved = true;
        }
    }

    if saw_rejected {
        Some(DocumentOutcome::Rejected)
    } else if saw_remarks {
        Some(DocumentOutcome::Remarks)
    } else if saw_approved {
        Some(DocumentOutcome::Approved)
    } else if is_decided {
        Some(DocumentOutcome::Neutral)
    } else {
        None
    }
}

fn clean_whitespace_excerpt(raw: &str, max_chars: usize) -> String {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        collapsed
    } else {
        collapsed.chars().take(max_chars).collect()
    }
}
