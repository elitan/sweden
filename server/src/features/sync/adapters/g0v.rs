//! Tier 2 defensive adapter: `https://g0v.se` open JSON feeds & `regeringen.se` state secretary announcements.
//!
//! Fetches pre-parliamentary documents (`Dir.`, `SOU`, `Remiss`, `Lagrådsremiss`),
//! pre-linked legislative chain groups (`g0v.se/api/chains.json`), and current state secretaries.
//! Any network or format error is isolated so Tier 1 (`data.riksdagen.se`) always remains authoritative.

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::Context;
use chrono::{NaiveDate, Utc};
use regex::Regex;
use reqwest::Client;
use serde_json::Value;
use tracing::{debug, warn};

use crate::db::{DocumentDocType, DocumentSourceSystem, SyncRunMode, TenureRoleKind};
use crate::features::sync::adapters::{
    IngestedDocument, IngestedPerson, IngestedTenure, Tier2Payload, json_str, parse_date_prefix,
};
use crate::features::sync::chain_linker::extract_citations;
use crate::features::sync::slug::{normalize_department_code, slugify};

const G0V_BASE: &str = "https://g0v.se";
const REGERINGEN_BASE: &str = "https://www.regeringen.se";

/// Fetch Tier 2 open data from g0v.se + regeringen.se.
pub async fn fetch_tier2(client: &Client, mode: SyncRunMode) -> anyhow::Result<Tier2Payload> {
    let per_feed_limit = match mode {
        SyncRunMode::Sample => 25,
        SyncRunMode::Full => 120,
    };

    let codes = fetch_codes(client).await.unwrap_or_default();
    let mut payload = Tier2Payload::default();

    let feeds: &[(&str, DocumentDocType, bool)] = &[
        ("/remisser.json", DocumentDocType::Remiss, true),
        (
            "/rattsliga-dokument/lagradsremiss.json",
            DocumentDocType::Lagradsremiss,
            true,
        ),
        (
            "/rattsliga-dokument/kommittedirektiv.json",
            DocumentDocType::Dir,
            false,
        ),
        (
            "/rattsliga-dokument/statens-offentliga-utredningar.json",
            DocumentDocType::Sou,
            false,
        ),
    ];

    for &(path, doc_type, ingest_all) in feeds {
        let url = format!("{G0V_BASE}{path}");
        match fetch_json_array(client, &url).await {
            Ok(items) => {
                // Sort newest published first
                let mut sorted: Vec<Value> = items;
                sorted.sort_by(|a, b| {
                    let da = json_str(a, "published").unwrap_or("");
                    let db = json_str(b, "published").unwrap_or("");
                    db.cmp(da)
                });

                for item in sorted.into_iter().take(per_feed_limit) {
                    if let Some(doc) = parse_g0v_item(&item, doc_type, &codes) {
                        // Record department + summary override by canonical code so Riksdagen SOU/Dir
                        // documents (which often lack `organ` on Riksdagen) inherit the exact department!
                        if let (Some(code), Some(dept)) =
                            (&doc.canonical_code, &doc.department_code)
                        {
                            payload
                                .dept_overrides_by_canonical
                                .entry(code.clone())
                                .or_insert_with(|| (dept.clone(), doc.summary_excerpt.clone()));
                        }
                        // Always ingest `remiss` and `lagradsremiss` (unique to Tier 2);
                        // also ingest recent `dir`/`sou` from g0v if not already represented by Riksdagen.
                        if ingest_all || doc.canonical_code.is_some() {
                            payload.documents.push(doc);
                        }
                    }
                }
            }
            Err(e) => {
                warn!(url, error = %e, "g0v feed unavailable; continuing defensively");
            }
        }
    }

    // Fetch pre-linked chains from g0v.se/api/chains.json
    match fetch_g0v_chains(client).await {
        Ok(groups) => payload.chain_groups = groups,
        Err(e) => {
            warn!(error = %e, "g0v chains.json unavailable; falling back to Riksdagen + regex linker")
        }
    }

    // Fetch latest state secretary appointment announcement defensively
    match fetch_state_secretaries(client).await {
        Ok(staff) => payload.state_secretaries = staff,
        Err(e) => warn!(error = %e, "state secretary sync skipped; continuing defensively"),
    }

    debug!(
        docs = payload.documents.len(),
        chains = payload.chain_groups.len(),
        state_secretaries = payload.state_secretaries.len(),
        "fetched Tier 2 g0v/regeringen payload"
    );
    Ok(payload)
}

async fn fetch_codes(client: &Client) -> anyhow::Result<HashMap<String, String>> {
    let url = format!("{G0V_BASE}/api/codes.json");
    let map: HashMap<String, String> = client
        .get(&url)
        .send()
        .await
        .context("requesting g0v codes.json")?
        .error_for_status()?
        .json()
        .await?;
    Ok(map)
}

async fn fetch_json_array(client: &Client, url: &str) -> anyhow::Result<Vec<Value>> {
    let arr: Vec<Value> = client
        .get(url)
        .send()
        .await
        .with_context(|| format!("requesting {url}"))?
        .error_for_status()?
        .json()
        .await?;
    Ok(arr)
}

fn parse_g0v_item(
    item: &Value,
    doc_type: DocumentDocType,
    codes: &HashMap<String, String>,
) -> Option<IngestedDocument> {
    let rel_url = json_str(item, "url")?;
    let title = json_str(item, "title")?.to_string();
    let published_date = json_str(item, "published").and_then(parse_date_prefix)?;

    let department_code = item
        .get("senders")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|s| {
                let raw = s.as_str()?;
                normalize_department_code(raw).or_else(|| {
                    codes
                        .get(raw)
                        .and_then(|label| normalize_department_code(label))
                })
            })
        })
        .map(ToOwned::to_owned);

    let summary_excerpt = json_str(item, "summary")
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|s| !s.is_empty());

    let canonical_code = json_str(item, "id")
        .and_then(|raw_id| {
            extract_citations(raw_id)
                .into_iter()
                .next()
                .map(|c| c.canonical)
        })
        .or_else(|| {
            if matches!(doc_type, DocumentDocType::Dir | DocumentDocType::Sou) {
                extract_citations(rel_url)
                    .into_iter()
                    .next()
                    .map(|c| c.canonical)
            } else {
                None
            }
        });

    let external_id = format!("g0v:{}", rel_url.trim_end_matches('/'));
    let source_url = if rel_url.starts_with("http") {
        rel_url.to_string()
    } else {
        format!("{REGERINGEN_BASE}{rel_url}")
    };

    Some(IngestedDocument {
        external_id,
        doc_type,
        canonical_code,
        parliament_session: None,
        designation: json_str(item, "id").map(ToOwned::to_owned),
        title,
        department_code,
        addressed_intressent_id: None,
        committee_code: None,
        published_date,
        submitted_date: Some(published_date),
        answered_date: None,
        decided_date: None,
        status_text: None,
        outcome: None,
        source_system: DocumentSourceSystem::G0v,
        source_url,
        summary_excerpt,
        party_votes_json: None,
        motions_json: None,
    })
}

async fn fetch_g0v_chains(client: &Client) -> anyhow::Result<Vec<Vec<String>>> {
    let url = format!("{G0V_BASE}/api/chains.json");
    let body: Value = client
        .get(&url)
        .send()
        .await
        .context("requesting g0v chains.json")?
        .error_for_status()?
        .json()
        .await?;

    let mut groups = Vec::new();
    let Some(chains_map) = body.get("chains").and_then(|v| v.as_object()) else {
        return Ok(groups);
    };

    for (_chain_id, chain_obj) in chains_map {
        let mut urls = Vec::new();
        if let Some(phases) = chain_obj.get("phases").and_then(|v| v.as_array()) {
            for phase in phases {
                if let Some(actors) = phase.get("actors").and_then(|v| v.as_array()) {
                    for actor in actors {
                        if let Some(stages) = actor.get("stages").and_then(|v| v.as_array()) {
                            for stage in stages {
                                if let Some(docs) =
                                    stage.get("documents").and_then(|v| v.as_array())
                                {
                                    for d in docs {
                                        if let Some(u) = json_str(d, "url") {
                                            urls.push(u.to_string());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if urls.len() > 1 {
            groups.push(urls);
        }
    }

    Ok(groups)
}

/// Discover the latest "Nya statssekreterare i Regeringskansliet" announcement via `g0v.se/pressmeddelanden.json`
/// and parse state secretary appointments into structured `(Person, Tenure)` records.
async fn fetch_state_secretaries(
    client: &Client,
) -> anyhow::Result<Vec<(IngestedPerson, IngestedTenure)>> {
    let pms = fetch_json_array(client, &format!("{G0V_BASE}/pressmeddelanden.json")).await?;
    let latest = pms
        .into_iter()
        .filter(|p| {
            json_str(p, "title").is_some_and(|t| t.to_lowercase().contains("nya statssekreterare"))
        })
        .max_by(|a, b| {
            let da = json_str(a, "published").unwrap_or("");
            let db = json_str(b, "published").unwrap_or("");
            da.cmp(db)
        });

    let Some(item) = latest else {
        return Ok(Vec::new());
    };
    let Some(rel_url) = json_str(&item, "url") else {
        return Ok(Vec::new());
    };
    let pub_date = json_str(&item, "published")
        .and_then(parse_date_prefix)
        .unwrap_or_else(|| Utc::now().date_naive());

    let full_url = if rel_url.starts_with("http") {
        rel_url.to_string()
    } else {
        format!("{REGERINGEN_BASE}{rel_url}")
    };

    let html = client
        .get(&full_url)
        .send()
        .await
        .with_context(|| format!("requesting {full_url}"))?
        .error_for_status()?
        .text()
        .await?;

    Ok(parse_state_secretary_html(&html, pub_date, &full_url))
}

/// Pure HTML parser for `regeringen.se` state secretary appointment announcements.
pub fn parse_state_secretary_html(
    html: &str,
    valid_from: NaiveDate,
    source_url: &str,
) -> Vec<(IngestedPerson, IngestedTenure)> {
    static RE_BLOCK: OnceLock<Regex> = OnceLock::new();
    static RE_TAGS: OnceLock<Regex> = OnceLock::new();
    static RE_SINGLE: OnceLock<Regex> = OnceLock::new();
    static RE_COORD: OnceLock<Regex> = OnceLock::new();
    static RE_PERSON_PARTY: OnceLock<Regex> = OnceLock::new();

    let re_block = RE_BLOCK.get_or_init(|| {
        Regex::new(r"(?is)<(?:h2|h3|p|li)[^>]*>(.*?)</(?:h2|h3|p|li)>").expect("valid block regex")
    });
    let re_tags = RE_TAGS.get_or_init(|| Regex::new(r"<[^>]+>").expect("valid tag regex"));
    // e.g. "Regeringen har utsett Jesper Ahlgren till statssekreterare hos finansminister Elisabeth Svantesson."
    // or   "Regeringen har utsett Karin Olofsdotter till kabinettssekreterare hos utrikesminister Ebba Busch."
    // or   "Regeringen har utsett Johan Stuart till statsministerns statssekreterare."
    let re_single = RE_SINGLE.get_or_init(|| {
        Regex::new(
            r"(?i)Regeringen har utsett\s+([A-ZÅÄÖ][^\.,]+?)\s+till\s+(?:(statsministerns\s+statssekreterare)|(statssekreterare|kabinettssekreterare)\s+hos\s+([^.]+))",
        )
        .expect("valid single ss regex")
    });
    // e.g. "Regeringen har till samordningskanslierna i Statsrådsberedningen utsett Per Swenson Claréus (M), Jonny Cato (C), ..."
    let re_coord = RE_COORD.get_or_init(|| {
        Regex::new(r"(?i)samordningskanslierna[^.]*utsett\s+(.+?)\s+till\s+statssekreterare")
            .expect("valid coord regex")
    });
    let re_person_party = RE_PERSON_PARTY.get_or_init(|| {
        Regex::new(r"([A-ZÅÄÖ][a-zåäöéÉA-ZÅÄÖ\-\s]+?)\s*\(([A-Z]{1,3})\)")
            .expect("valid person party regex")
    });

    let mut current_dept: Option<&'static str> = None;
    let mut results = Vec::new();

    for cap in re_block.captures_iter(html) {
        let stripped = decode_html_entities(&re_tags.replace_all(&cap[1], " "));
        let line = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            continue;
        }

        // Heading switches the active department section
        if line.len() < 70
            && !line.to_lowercase().starts_with("regeringen har")
            && let Some(dept) = normalize_department_code(&line)
        {
            current_dept = Some(dept);
            continue;
        }

        let Some(dept_code) = current_dept else {
            continue;
        };

        if let Some(m) = re_single.captures(&line) {
            let name = m[1].trim();
            let (role_title, reports_to) = if m.get(2).is_some() {
                (
                    "Statsministerns statssekreterare".to_string(),
                    Some("Ulf Kristersson".to_string()),
                )
            } else {
                let raw_role = m.get(3).map_or("Statssekreterare", |v| v.as_str());
                let title = if raw_role.eq_ignore_ascii_case("kabinettssekreterare") {
                    "Kabinettssekreterare".to_string()
                } else {
                    "Statssekreterare".to_string()
                };
                let hos = m.get(4).map_or("", |v| v.as_str()).trim();
                (title, extract_minister_name_from_hos(hos))
            };
            push_state_secretary(
                &mut results,
                name,
                None,
                dept_code,
                role_title,
                reports_to,
                valid_from,
                source_url,
            );
        } else if let Some(m) = re_coord.captures(&line) {
            let list_text = &m[1];
            for pm in re_person_party.captures_iter(list_text) {
                let raw_name = pm[1].trim().trim_start_matches("och ").trim();
                let party = pm[2].trim().to_string();
                push_state_secretary(
                    &mut results,
                    raw_name,
                    Some(party),
                    dept_code,
                    "Statssekreterare (Samordningskansliet)".to_string(),
                    None,
                    valid_from,
                    source_url,
                );
            }
        }
    }

    results
}

#[allow(clippy::too_many_arguments)]
fn push_state_secretary(
    results: &mut Vec<(IngestedPerson, IngestedTenure)>,
    full_name: &str,
    party: Option<String>,
    department_code: &str,
    role_title: String,
    reports_to_name: Option<String>,
    valid_from: NaiveDate,
    source_url: &str,
) {
    let clean_name = full_name.trim();
    if clean_name.is_empty() {
        return;
    }
    let parts: Vec<&str> = clean_name.split_whitespace().collect();
    let first_name = parts.first().copied().unwrap_or(clean_name).to_string();
    let last_name = if parts.len() > 1 {
        parts[1..].join(" ")
    } else {
        String::new()
    };
    let external_id = format!("ss:{}", slugify(clean_name));

    let person = IngestedPerson {
        external_id: external_id.clone(),
        intressent_id: None,
        full_name: clean_name.to_string(),
        first_name,
        last_name,
        party,
        portrait_url: None,
        source_url: Some(source_url.to_string()),
    };
    let tenure = IngestedTenure {
        person_external_id: external_id,
        department_code: department_code.to_string(),
        reports_to_name,
        role_title,
        role_kind: TenureRoleKind::StateSecretary,
        valid_from,
        valid_to: None,
        is_current: true,
        source_system: "regeringen".to_string(),
        source_url: Some(source_url.to_string()),
    };
    results.push((person, tenure));
}

fn extract_minister_name_from_hos(hos: &str) -> Option<String> {
    // e.g. "finansminister Elisabeth Svantesson" or "ministern för civilt försvar Tobias Karlström"
    let words: Vec<&str> = hos.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    // Collect trailing capitalized name tokens (handles 2 or 3 part names like "Elisabeth Thand Ringqvist")
    let mut name_words = Vec::new();
    for &w in words.iter().rev() {
        let first_char = w.chars().next()?;
        if first_char.is_uppercase() {
            name_words.push(w);
        } else {
            break;
        }
    }
    name_words.reverse();
    if name_words.len() >= 2 {
        Some(name_words.join(" "))
    } else {
        None
    }
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&aring;", "å")
        .replace("&Aring;", "Å")
        .replace("&auml;", "ä")
        .replace("&Auml;", "Ä")
        .replace("&ouml;", "ö")
        .replace("&Ouml;", "Ö")
        .replace("&eacute;", "é")
        .replace("&Eacute;", "É")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&#xE5;", "å")
        .replace("&#xE4;", "ä")
        .replace("&#xF6;", "ö")
        .replace("&#xC5;", "Å")
        .replace("&#xC4;", "Ä")
        .replace("&#xD6;", "Ö")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_state_secretary_html_with_swedish_entities() {
        let html = r#"
            <h2>Finansdepartementet</h2>
            <p>Regeringen har utsett Jesper Ahlgren till statssekreterare hos finansminister Elisabeth Svantesson.</p>
            <h2>Statsr&aring;dsberedningen</h2>
            <p>Regeringen har utsett Johan Stuart till statsministerns statssekreterare.</p>
            <p>Regeringen har till samordningskanslierna i Statsr&aring;dsberedningen utsett Per Swenson Clar&eacute;us (M), Jonny Cato (C) och Adam Alfredsson (L) till statssekreterare.</p>
            <h2>Utrikesdepartementet</h2>
            <p>Regeringen har utsett Karin Olofsdotter till kabinettssekreterare hos utrikesminister Ebba Busch.</p>
        "#;
        let d = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        let parsed = parse_state_secretary_html(html, d, "https://www.regeringen.se/test");
        assert_eq!(parsed.len(), 6);
        assert_eq!(parsed[0].0.full_name, "Jesper Ahlgren");
        assert_eq!(parsed[0].1.department_code, "Fi");
        assert_eq!(
            parsed[0].1.reports_to_name.as_deref(),
            Some("Elisabeth Svantesson")
        );
        assert_eq!(parsed[2].0.full_name, "Per Swenson Claréus");
        assert_eq!(parsed[2].0.party.as_deref(), Some("M"));
        assert_eq!(parsed[5].0.full_name, "Karin Olofsdotter");
        assert_eq!(parsed[5].1.role_title, "Kabinettssekreterare");
    }
}
