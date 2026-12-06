//! RPC procedures for overview, constitutional org chart, minister scorecards, legislative cases, and status.

use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

use chrono::{Duration, NaiveDate, Utc};
use northstack::{Ctx, RpcError, RpcResult};
use regex::Regex;
use uuid::Uuid;

use super::db;
use super::kpi::{self, ChainKpiRow, DocKpiRow, MIN_CYCLE_TIME_SAMPLES};
use super::types::*;
use crate::AppState;
use crate::features::sync::batch;
use crate::features::sync::db as sync_db;
use crate::features::sync::enrichment::{
    CURRENT_PROMPT_VERSION, Explainer, ReviewRemark, derive_affected_groups_from_text,
};

const CONSTITUTIONAL_NOTICE: &str = "Enligt regeringsformen (12 kap. 2 §) råder förbud mot ministerstyre i Sverige. \
    Statsråd leder departementen inom Regeringskansliet (heldragen linje), men statliga förvaltningsmyndigheter \
    är självständiga och styrs kollektivt av hela regeringen via regleringsbrev och förordningar (streckad linje).";

pub async fn overview(ctx: Ctx<AppState>, _input: ()) -> RpcResult<OverviewOutput> {
    let pool = &ctx.state.db;
    let as_of = Utc::now().date_naive();

    let (
        departments,
        tenures,
        agencies,
        chains,
        docs,
        latest_successful_sync,
        featured_rows,
        event_rows,
    ) = tokio::try_join!(
        db::list_active_departments(pool),
        db::list_current_tenures(pool),
        db::list_all_agencies(pool),
        db::list_all_chains_for_kpi(pool),
        db::list_all_docs_for_kpi(pool),
        db::get_latest_successful_sync(pool),
        db::list_featured_cases(pool, 5000),
        db::list_recent_events(pool, 24),
    )?;

    let mut ministers_by_dept: HashMap<Uuid, Vec<MinisterBadge>> = HashMap::new();
    let mut staff_count_by_dept: HashMap<Uuid, i64> = HashMap::new();
    let mut parties_set: BTreeSet<String> = BTreeSet::new();
    let mut active_ministers_total: i64 = 0;
    let mut active_staff_total: i64 = 0;

    for t in tenures {
        match t.role_kind {
            TenureRoleKind::PrimeMinister | TenureRoleKind::Minister => {
                active_ministers_total += 1;
                if let Some(p) = &t.party {
                    parties_set.insert(p.clone());
                }
                ministers_by_dept
                    .entry(t.department_id)
                    .or_default()
                    .push(MinisterBadge {
                        id: t.person_id,
                        slug: t.slug,
                        full_name: t.full_name,
                        role_title: t.role_title,
                        role_kind: t.role_kind,
                        party: t.party,
                        portrait_url: t.portrait_url,
                        valid_from: t.valid_from,
                        valid_to: t.valid_to,
                    });
            }
            TenureRoleKind::StateSecretary => {
                active_staff_total += 1;
                *staff_count_by_dept.entry(t.department_id).or_default() += 1;
            }
        }
    }

    let mut agency_count_by_dept: HashMap<Uuid, i64> = HashMap::new();
    for ag in &agencies {
        *agency_count_by_dept.entry(ag.department_id).or_default() += 1;
    }

    let mut chains_by_dept: HashMap<Uuid, Vec<ChainKpiRow>> = HashMap::new();
    let mut all_chain_rows: Vec<ChainKpiRow> = Vec::with_capacity(chains.len());
    for c in &chains {
        let row = ChainKpiRow {
            current_stage: c.current_stage,
            started_date: c.started_date,
            decided_date: c.decided_date,
            friction_rating: c.friction_rating.map(FrictionLevel::from),
        };
        if let Some(dept_id) = c.department_id {
            chains_by_dept.entry(dept_id).or_default().push(row.clone());
        }
        all_chain_rows.push(row);
    }

    let mut docs_by_dept: HashMap<Uuid, Vec<DocKpiRow>> = HashMap::new();
    let mut latest_event_by_dept: HashMap<Uuid, LatestEventSummary> = HashMap::new();
    let mut all_doc_rows: Vec<DocKpiRow> = Vec::with_capacity(docs.len());

    for d in &docs {
        let row = DocKpiRow {
            doc_type: d.doc_type,
            published_date: d.published_date,
            submitted_date: d.submitted_date,
            answered_date: d.answered_date,
        };
        if let Some(dept_id) = d.department_id {
            docs_by_dept.entry(dept_id).or_default().push(row.clone());
            // `docs` is ordered newest-first, so the first hit per department is its latest event
            latest_event_by_dept
                .entry(dept_id)
                .or_insert_with(|| LatestEventSummary {
                    title: d.title.clone(),
                    doc_type: d.doc_type,
                    canonical_code: d.canonical_code.clone(),
                    published_date: d.published_date,
                    chain_slug: d.chain_slug.clone(),
                    source_url: d.source_url.clone(),
                });
        }
        all_doc_rows.push(row);
    }

    let dept_rows: Vec<DepartmentOverviewRow> = departments
        .iter()
        .map(|dept| {
            let dept_chains = chains_by_dept
                .get(&dept.id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            let dept_docs = docs_by_dept.get(&dept.id).map(Vec::as_slice).unwrap_or(&[]);
            let kpis = kpi::compute_department_kpis(dept_chains, dept_docs, as_of);
            let mut ministers = ministers_by_dept.remove(&dept.id).unwrap_or_default();
            sort_lead_first(&dept.name, &mut ministers);

            DepartmentOverviewRow {
                id: dept.id,
                code: dept.code.clone(),
                slug: dept.slug.clone(),
                name: dept.name.clone(),
                is_prime_ministers_office: dept.is_prime_ministers_office,
                ministers,
                agency_count: agency_count_by_dept.get(&dept.id).copied().unwrap_or(0),
                state_secretary_count: staff_count_by_dept.get(&dept.id).copied().unwrap_or(0),
                kpis,
                latest_event: latest_event_by_dept.remove(&dept.id),
            }
        })
        .collect();

    let summary = OverviewSummary {
        active_departments: departments.len() as i64,
        active_ministers: active_ministers_total,
        active_state_secretaries: active_staff_total,
        total_agencies: agencies.len() as i64,
        total_chains: chains.len() as i64,
        total_documents: docs.len() as i64,
        overall_pipeline: kpi::compute_pipeline_counts(&all_chain_rows),
        overall_cycle_time: kpi::compute_cycle_time(&all_chain_rows, MIN_CYCLE_TIME_SAMPLES),
        overall_answer_sla: kpi::compute_answer_sla(&all_doc_rows),
        overall_friction: kpi::compute_friction_counts(&all_chain_rows),
    };

    let leads_by_code: HashMap<String, MinisterBadge> = dept_rows
        .iter()
        .filter_map(|d| d.ministers.first().map(|m| (d.code.clone(), m.clone())))
        .collect();

    let all_cases: Vec<FeaturedCaseItem> = featured_rows
        .into_iter()
        .map(|r| to_featured_case(r, &leads_by_code))
        .collect();
    let week = week_digest(&docs, &all_cases, as_of);
    let topics = topic_counts(&all_cases);
    let mut upcoming: Vec<FeaturedCaseItem> = all_cases
        .iter()
        .filter(|c| c.in_force_date.is_some_and(|d| d >= as_of))
        .cloned()
        .collect();
    upcoming.sort_by_key(|c| (c.in_force_date, std::cmp::Reverse(c.latest_date)));
    upcoming.truncate(12);
    let featured_cases: Vec<FeaturedCaseItem> = all_cases.into_iter().take(24).collect();

    let latest_events: Vec<EventItem> = event_rows
        .into_iter()
        .map(|r| EventItem {
            lead_minister: r
                .department_code
                .as_ref()
                .and_then(|c| leads_by_code.get(c).cloned()),
            document_id: r.id,
            title: r.title,
            doc_type: r.doc_type,
            canonical_code: r.canonical_code,
            published_date: r.published_date,
            chain_slug: r.chain_slug,
            source_url: r.source_url,
            department_code: r.department_code,
            department_name: r.department_name,
            headline: r.headline,
        })
        .collect();

    Ok(OverviewOutput {
        summary,
        latest_successful_sync,
        departments: dept_rows,
        featured_cases,
        latest_events,
        parties: parties_set.into_iter().collect(),
        week,
        upcoming,
        topics,
    })
}

pub async fn cases(ctx: Ctx<AppState>, _input: ()) -> RpcResult<CasesOutput> {
    let pool = &ctx.state.db;
    let (departments, tenures, rows) = tokio::try_join!(
        db::list_active_departments(pool),
        db::list_current_tenures(pool),
        db::list_featured_cases(pool, 2000),
    )?;

    let mut ministers_by_dept: HashMap<Uuid, Vec<MinisterBadge>> = HashMap::new();
    for t in tenures {
        if matches!(
            t.role_kind,
            TenureRoleKind::PrimeMinister | TenureRoleKind::Minister
        ) {
            ministers_by_dept
                .entry(t.department_id)
                .or_default()
                .push(MinisterBadge {
                    id: t.person_id,
                    slug: t.slug,
                    full_name: t.full_name,
                    role_title: t.role_title,
                    role_kind: t.role_kind,
                    party: t.party,
                    portrait_url: t.portrait_url,
                    valid_from: t.valid_from,
                    valid_to: t.valid_to,
                });
        }
    }
    let mut leads_by_code: HashMap<String, MinisterBadge> = HashMap::new();
    for dept in &departments {
        if let Some(mut mins) = ministers_by_dept.remove(&dept.id) {
            sort_lead_first(&dept.name, &mut mins);
            if let Some(lead) = mins.into_iter().next() {
                leads_by_code.insert(dept.code.clone(), lead);
            }
        }
    }

    Ok(CasesOutput {
        cases: rows
            .into_iter()
            .map(|r| to_featured_case(r, &leads_by_code))
            .collect(),
        departments: departments
            .into_iter()
            .map(|d| DepartmentRef {
                code: d.code,
                slug: d.slug,
                name: d.name,
            })
            .collect(),
    })
}

fn to_featured_case(
    r: db::FeaturedCaseRow,
    leads_by_code: &HashMap<String, MinisterBadge>,
) -> FeaturedCaseItem {
    let cycle_time_days = r.decided_date.and_then(|dec| {
        let days = (dec - r.started_date).num_days();
        if days > 0 { Some(days) } else { None }
    });
    let ai_impacts: Vec<String> = r
        .ai_impacts_json
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let topic = r
        .topic
        .or_else(|| infer_topic(&r.title, r.department_code.as_deref()));
    let in_force_date = r
        .in_force_date
        .or_else(|| r.ai_summary.as_deref().and_then(extract_in_force_date));
    let affected_groups = resolve_affected_groups(
        r.affected_groups_json.as_ref(),
        r.ai_explainer_json.as_ref(),
    );
    FeaturedCaseItem {
        lead_minister: r
            .department_code
            .as_ref()
            .and_then(|c| leads_by_code.get(c).cloned()),
        id: r.id,
        slug: r.slug,
        title: r.title,
        current_stage: r.current_stage,
        department_code: r.department_code,
        department_name: r.department_name,
        department_slug: r.department_slug,
        started_date: r.started_date,
        latest_date: r.latest_date,
        decided_date: r.decided_date,
        cycle_time_days,
        document_count: r.document_count,
        friction_rating: r.friction_rating.map(FrictionLevel::from),
        primary_code: r.primary_code,
        ai_headline: r.ai_headline,
        ai_summary: r.ai_summary,
        ai_impacts,
        topic,
        in_force_date,
        budget_impact_sek: r.budget_impact_sek,
        budget_impact_summary: r.budget_impact_summary,
        affected_groups,
        committee_code: r.committee_code,
    }
}

/// Infer a citizen-friendly topic from the document title first, falling back to the
/// responsible department when no specific subject keyword matches.
pub(crate) fn infer_topic(
    title: &str,
    department_code: Option<&str>,
) -> Option<DocumentEnrichmentTopic> {
    use DocumentEnrichmentTopic as T;
    let lower = title.to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|t| lower.contains(t));

    if has(&[
        "migration",
        "asyl",
        "utlänningslag",
        "uppehållstillstånd",
        "medborgarskap",
        "återvändande",
        "utvisning",
    ]) {
        return Some(T::Migration);
    }
    if has(&[
        "familjer och barn",
        "barnbidrag",
        "föräldrapenning",
        "föräldraförsäkring",
        "vid ålderdom",
        "pension",
        "sjukpenning",
        "sjukförsäkring",
        "bostadsbidrag",
        "underhållsstöd",
    ]) {
        return Some(T::Familj);
    }
    if has(&[
        "skatt",
        "mervärdesskatt",
        "moms",
        "tullkodex",
        "tullag",
        "budget",
        "redovisning och revision",
        "bokföringsnämnd",
        "ap-fond",
        "finansmarknad",
        "försäkringsföretag",
    ]) {
        return Some(T::Ekonomi);
    }
    if has(&[
        "skola",
        "skollag",
        "förskol",
        "gymnasi",
        "högskol",
        "universitet",
        "utbildning",
        "lärare",
        "elev",
    ]) {
        return Some(T::Skola);
    }
    if has(&[
        "totalförsvar",
        "försvarsmakt",
        "värnplikt",
        "civilt försvar",
        "skyddslag",
        "vapentransport",
        "krisberedskap",
    ]) {
        return Some(T::Forsvar);
    }
    if has(&[
        "bygglov",
        "bostadsrätt",
        "bostad",
        "hyresrätt",
        "körkort",
        "järnväg",
        "flygplats",
        "sjötransport",
        "cykeltrafik",
        "felparkering",
    ]) {
        return Some(T::Boende);
    }
    if has(&[
        "kärnkraft",
        "klimat",
        "växtskydd",
        "elmarknad",
        "energi",
        "utsläpp",
    ]) {
        return Some(T::Miljo);
    }
    if has(&[
        "brott",
        "straff",
        "polis",
        "kriminalvård",
        "fängelse",
        "domstol",
        "häkt",
    ]) {
        return Some(T::Brott);
    }
    if has(&[
        "arbetsmarknad",
        "arbetsmiljö",
        "a-kassa",
        "arbetslöshets",
        "anställning",
    ]) {
        return Some(T::Arbete);
    }
    if has(&[
        "hälso- och sjukvård",
        "sjukvård",
        "tandvård",
        "äldreomsorg",
        "läkemedel",
        "apotek",
        "humanmaterial",
    ]) {
        return Some(T::Vard);
    }
    if has(&[
        "bistånd",
        "internationell samverkan",
        "utrikes",
        "eu:s ",
        "unionsrätt",
    ]) {
        return Some(T::Omvarld);
    }
    if has(&[
        "grundlag",
        "public service",
        "kultur",
        "idrott",
        "trossamfund",
    ]) {
        return Some(T::Demokrati);
    }

    department_code.and_then(topic_for_department)
}

/// Extract a Swedish in-force date from plain-language summary text when the structured
/// `in_force_date` column has not yet been populated (e.g. "börjar gälla den 1 april 2027").
pub(crate) fn extract_in_force_date(text: &str) -> Option<NaiveDate> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(
            r"(?i)(?:börja[r]?\s+gälla|gälla\s+från(?:\s+och\s+med)?|träd(?:er|a)\s+i\s+kraft|ikraftträdande)\s+(?:den\s+)?(\d{1,2})\s+(januari|februari|mars|april|maj|juni|juli|augusti|september|oktober|november|december)\s+(20\d{2})\b",
        )
        .expect("valid swedish in-force date regex")
    });
    let cap = re.captures(text)?;
    let day: u32 = cap[1].parse().ok()?;
    let month: u32 = match cap[2].to_lowercase().as_str() {
        "januari" => 1,
        "februari" => 2,
        "mars" => 3,
        "april" => 4,
        "maj" => 5,
        "juni" => 6,
        "juli" => 7,
        "augusti" => 8,
        "september" => 9,
        "oktober" => 10,
        "november" => 11,
        "december" => 12,
        _ => return None,
    };
    let year: i32 = cap[3].parse().ok()?;
    NaiveDate::from_ymd_opt(year, month, day)
}

/// Fallback topic for proposals that are not summarized yet, from the responsible department.
pub(crate) fn topic_for_department(code: &str) -> Option<DocumentEnrichmentTopic> {
    use DocumentEnrichmentTopic as T;
    Some(match code {
        "A" | "N" => T::Arbete,
        "Fi" => T::Ekonomi,
        "Fö" => T::Forsvar,
        "Ju" => T::Brott,
        "KN" | "M" => T::Miljo,
        "Ku" | "SB" => T::Demokrati,
        "LI" | "I" => T::Boende,
        "S" => T::Vard,
        "U" => T::Skola,
        "UD" => T::Omvarld,
        _ => return None,
    })
}

const NEW_PROPOSAL_TYPES: [DocumentDocType; 5] = [
    DocumentDocType::Dir,
    DocumentDocType::Sou,
    DocumentDocType::Ds,
    DocumentDocType::Lagradsremiss,
    DocumentDocType::Prop,
];

/// Counts for the last 7 days; widened to 30 when fewer than three things happened.
fn week_digest(
    docs: &[db::DocOverviewRecord],
    cases: &[FeaturedCaseItem],
    as_of: NaiveDate,
) -> WeekDigest {
    let count = |days: i64| {
        let from = as_of - Duration::days(days);
        let in_window =
            |d: &&db::DocOverviewRecord| d.published_date > from && d.published_date <= as_of;
        let new = docs
            .iter()
            .filter(in_window)
            .filter(|d| NEW_PROPOSAL_TYPES.contains(&d.doc_type))
            .count() as i64;
        let decided = docs
            .iter()
            .filter(in_window)
            .filter(|d| matches!(d.doc_type, DocumentDocType::Bet | DocumentDocType::Sfs))
            .count() as i64;
        (from, new, decided)
    };
    let (mut days, (mut from, mut new, mut decided)) = (7, count(7));
    if new + decided < 3 {
        days = 30;
        (from, new, decided) = count(30);
    }
    let horizon = as_of + Duration::days(90);
    let in_force_soon = cases
        .iter()
        .filter(|c| c.in_force_date.is_some_and(|d| d >= as_of && d <= horizon))
        .count() as i64;
    WeekDigest {
        from: from + Duration::days(1),
        to: as_of,
        days,
        new_proposals: new,
        decided,
        in_force_soon,
    }
}

fn topic_counts(cases: &[FeaturedCaseItem]) -> Vec<TopicCount> {
    let mut by_topic: HashMap<DocumentEnrichmentTopic, (i64, i64)> = HashMap::new();
    for c in cases {
        if let Some(t) = c.topic {
            let entry = by_topic.entry(t).or_default();
            entry.1 += 1;
            if !matches!(
                c.current_stage,
                LegislativeChainCurrentStage::Bet | LegislativeChainCurrentStage::Sfs
            ) {
                entry.0 += 1;
            }
        }
    }
    let mut out: Vec<TopicCount> = by_topic
        .into_iter()
        .map(|(topic, (active, total))| TopicCount {
            topic,
            active,
            total,
        })
        .collect();
    out.sort_by_key(|t| (std::cmp::Reverse(t.total), t.topic as u8));
    out
}

/// Orders a department's ministers so its head (departementschef) comes first: the prime
/// minister, then the minister whose title matches the department name ("Finansdepartementet"
/// → "Finansminister"), then title-prefix matches. The sort is stable for everyone else.
pub(crate) fn sort_lead_first(department_name: &str, ministers: &mut [MinisterBadge]) {
    let lower = department_name.to_lowercase();
    let stem = lower
        .strip_suffix("departementet")
        .unwrap_or(&lower)
        .to_string();
    let first_token: String = stem.split([' ', '-']).next().unwrap_or("").to_string();
    ministers.sort_by_key(|m| {
        let title = m.role_title.to_lowercase();
        if m.role_kind == TenureRoleKind::PrimeMinister {
            0
        } else if !stem.is_empty() && title == format!("{stem}minister") {
            1
        } else if !first_token.is_empty() && title.starts_with(&first_token) {
            2
        } else {
            3
        }
    });
}

pub async fn org_chart(ctx: Ctx<AppState>, _input: ()) -> RpcResult<OrgChartOutput> {
    let pool = &ctx.state.db;
    let as_of = Utc::now().date_naive();

    let (departments, tenures, agencies, chains, docs, latest_sync) = tokio::try_join!(
        db::list_active_departments(pool),
        db::list_current_tenures(pool),
        db::list_all_agencies(pool),
        db::list_all_chains_for_kpi(pool),
        db::list_all_docs_for_kpi(pool),
        db::get_latest_successful_sync(pool),
    )?;

    let name_by_person_id: HashMap<Uuid, String> = tenures
        .iter()
        .map(|t| (t.person_id, t.full_name.clone()))
        .collect();

    let mut ministers_by_dept: HashMap<Uuid, Vec<MinisterBadge>> = HashMap::new();
    let mut staff_by_dept: HashMap<Uuid, Vec<PoliticalStaffMember>> = HashMap::new();
    let mut parties_set: BTreeSet<String> = BTreeSet::new();
    let mut prime_minister: Option<MinisterBadge> = None;

    for t in tenures {
        match t.role_kind {
            TenureRoleKind::PrimeMinister | TenureRoleKind::Minister => {
                if let Some(p) = &t.party {
                    parties_set.insert(p.clone());
                }
                let badge = MinisterBadge {
                    id: t.person_id,
                    slug: t.slug,
                    full_name: t.full_name,
                    role_title: t.role_title,
                    role_kind: t.role_kind,
                    party: t.party,
                    portrait_url: t.portrait_url,
                    valid_from: t.valid_from,
                    valid_to: t.valid_to,
                };
                if t.role_kind == TenureRoleKind::PrimeMinister {
                    prime_minister = Some(badge.clone());
                }
                ministers_by_dept
                    .entry(t.department_id)
                    .or_default()
                    .push(badge);
            }
            TenureRoleKind::StateSecretary => {
                let reports_to_name = t
                    .reports_to_person_id
                    .and_then(|rid| name_by_person_id.get(&rid).cloned());
                staff_by_dept
                    .entry(t.department_id)
                    .or_default()
                    .push(PoliticalStaffMember {
                        id: t.person_id,
                        full_name: t.full_name,
                        role_title: t.role_title,
                        party: t.party,
                        reports_to_name,
                        valid_from: t.valid_from,
                        source_url: t.source_url,
                    });
            }
        }
    }

    let mut agencies_by_dept: HashMap<Uuid, Vec<OrgAgencyItem>> = HashMap::new();
    for ag in agencies {
        agencies_by_dept
            .entry(ag.department_id)
            .or_default()
            .push(OrgAgencyItem {
                id: ag.id,
                slug: ag.slug,
                name: ag.name,
                short_name: ag.short_name,
                org_number: ag.org_number,
                category: ag.category,
                source_name: ag.source_name,
                source_url: ag.source_url,
            });
    }

    let mut chains_by_dept: HashMap<Uuid, Vec<ChainKpiRow>> = HashMap::new();
    for c in chains {
        if let Some(dept_id) = c.department_id {
            chains_by_dept
                .entry(dept_id)
                .or_default()
                .push(ChainKpiRow {
                    current_stage: c.current_stage,
                    started_date: c.started_date,
                    decided_date: c.decided_date,
                    friction_rating: c.friction_rating.map(FrictionLevel::from),
                });
        }
    }

    let mut docs_by_dept: HashMap<Uuid, Vec<DocKpiRow>> = HashMap::new();
    for d in docs {
        if let Some(dept_id) = d.department_id {
            docs_by_dept.entry(dept_id).or_default().push(DocKpiRow {
                doc_type: d.doc_type,
                published_date: d.published_date,
                submitted_date: d.submitted_date,
                answered_date: d.answered_date,
            });
        }
    }

    let mut prime_ministers_office: Option<OrgDepartmentNode> = None;
    let mut ministry_nodes: Vec<OrgDepartmentNode> = Vec::new();

    for dept in departments {
        let dept_chains = chains_by_dept
            .get(&dept.id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let dept_docs = docs_by_dept.get(&dept.id).map(Vec::as_slice).unwrap_or(&[]);
        let kpis = kpi::compute_department_kpis(dept_chains, dept_docs, as_of);
        let mut ministers = ministers_by_dept.remove(&dept.id).unwrap_or_default();
        sort_lead_first(&dept.name, &mut ministers);

        let node = OrgDepartmentNode {
            id: dept.id,
            code: dept.code,
            slug: dept.slug,
            name: dept.name,
            is_prime_ministers_office: dept.is_prime_ministers_office,
            source_url: dept.source_url,
            ministers,
            political_staff: staff_by_dept.remove(&dept.id).unwrap_or_default(),
            agencies: agencies_by_dept.remove(&dept.id).unwrap_or_default(),
            kpis,
        };

        if node.is_prime_ministers_office {
            prime_ministers_office = Some(node);
        } else {
            ministry_nodes.push(node);
        }
    }

    Ok(OrgChartOutput {
        prime_minister,
        prime_ministers_office,
        departments: ministry_nodes,
        parties: parties_set.into_iter().collect(),
        constitutional_notice: CONSTITUTIONAL_NOTICE.to_string(),
        latest_sync_at: latest_sync.and_then(|s| s.finished_at),
    })
}

pub async fn minister_detail(
    ctx: Ctx<AppState>,
    input: MinisterDetailInput,
) -> RpcResult<MinisterDetailOutput> {
    let pool = &ctx.state.db;
    let as_of = Utc::now().date_naive();

    let person = db::get_person_by_slug(pool, input.slug.trim())
        .await?
        .ok_or_else(|| RpcError::not_found(format!("Statsrådet '{}' hittades inte", input.slug)))?;

    let tenures = db::list_person_tenures(pool, person.id).await?;
    let primary_dept_id = tenures.first().map(|t| t.department_id);

    let tenure_history: Vec<TenureHistoryItem> = tenures
        .iter()
        .map(|t| TenureHistoryItem {
            id: t.id,
            department_code: t.department_code.clone(),
            department_name: t.department_name.clone(),
            role_title: t.role_title.clone(),
            role_kind: t.role_kind,
            valid_from: t.valid_from,
            valid_to: t.valid_to,
            is_current: t.is_current,
        })
        .collect();
    let current_tenure = tenure_history.iter().find(|t| t.is_current).cloned();

    let person_questions = db::list_person_questions_for_sla(pool, person.id).await?;
    let personal_doc_rows: Vec<DocKpiRow> = person_questions
        .into_iter()
        .map(|q| DocKpiRow {
            doc_type: q.doc_type,
            published_date: q.published_date,
            submitted_date: q.submitted_date,
            answered_date: q.answered_date,
        })
        .collect();
    let personal_answer_sla = kpi::compute_answer_sla(&personal_doc_rows);

    let (
        department,
        department_ministers,
        political_staff,
        agency_count,
        department_kpis,
        active_chains,
        changelog,
    ) = if let Some(dept_id) = primary_dept_id {
        let (dept, dept_tenures, ag_count, dept_chains, dept_docs, pipeline_rows, changelog_rows) =
            tokio::try_join!(
                db::get_department_by_id(pool, dept_id),
                db::list_current_tenures_for_department(pool, dept_id),
                db::count_agencies_for_department(pool, dept_id),
                db::list_department_chains_for_kpi(pool, dept_id),
                db::list_department_docs_for_kpi(pool, dept_id),
                db::list_department_pipeline_chains(pool, dept_id, 40),
                db::list_department_changelog(pool, dept_id, 30),
            )?;

        let name_map: HashMap<Uuid, String> = dept_tenures
            .iter()
            .map(|t| (t.person_id, t.full_name.clone()))
            .collect();
        let mut mins = Vec::new();
        let mut staff = Vec::new();
        for t in dept_tenures {
            match t.role_kind {
                TenureRoleKind::PrimeMinister | TenureRoleKind::Minister => {
                    mins.push(MinisterBadge {
                        id: t.person_id,
                        slug: t.slug,
                        full_name: t.full_name,
                        role_title: t.role_title,
                        role_kind: t.role_kind,
                        party: t.party,
                        portrait_url: t.portrait_url,
                        valid_from: t.valid_from,
                        valid_to: t.valid_to,
                    });
                }
                TenureRoleKind::StateSecretary => {
                    // Show staff assigned to this minister first, plus ministry-wide coordination staff
                    let reports_to_name = t
                        .reports_to_person_id
                        .and_then(|rid| name_map.get(&rid).cloned());
                    staff.push(PoliticalStaffMember {
                        id: t.person_id,
                        full_name: t.full_name,
                        role_title: t.role_title,
                        party: t.party,
                        reports_to_name,
                        valid_from: t.valid_from,
                        source_url: t.source_url,
                    });
                }
            }
        }

        let chain_kpi_rows: Vec<ChainKpiRow> = dept_chains
            .into_iter()
            .map(|c| ChainKpiRow {
                current_stage: c.current_stage,
                started_date: c.started_date,
                decided_date: c.decided_date,
                friction_rating: c.friction_rating.map(FrictionLevel::from),
            })
            .collect();
        let doc_kpi_rows: Vec<DocKpiRow> = dept_docs
            .into_iter()
            .map(|d| DocKpiRow {
                doc_type: d.doc_type,
                published_date: d.published_date,
                submitted_date: d.submitted_date,
                answered_date: d.answered_date,
            })
            .collect();
        let kpis = kpi::compute_department_kpis(&chain_kpi_rows, &doc_kpi_rows, as_of);

        let active_chains = pipeline_rows
            .into_iter()
            .map(|c| PipelineChainItem {
                id: c.id,
                slug: c.slug,
                title: c.title,
                current_stage: c.current_stage,
                started_date: c.started_date,
                latest_date: c.latest_date,
                decided_date: c.decided_date,
                document_count: c.document_count,
                friction_rating: c.friction_rating.map(FrictionLevel::from),
                primary_code: c.primary_code,
                ai_headline: c.ai_headline,
            })
            .collect();

        let changelog = changelog_rows
            .into_iter()
            .map(|r| {
                let enrichment = build_enrichment_summary(
                    r.enrich_prompt_version,
                    r.enrich_model,
                    r.enrich_headline,
                    r.enrich_summary,
                    r.enrich_impacts_json,
                    r.enrich_friction_rating,
                    r.enrich_friction_rationale,
                    r.enrich_explainer_json,
                    r.enrich_topic,
                    r.enrich_in_force_date,
                    r.enrich_budget_impact_sek,
                    r.enrich_budget_impact_summary,
                    r.enrich_affected_groups_json,
                    r.enrich_review_remarks_json,
                );
                ChangelogEntry {
                    document_id: r.document_id,
                    doc_type: r.doc_type,
                    canonical_code: r.canonical_code,
                    title: r.title,
                    published_date: r.published_date,
                    status_text: r.status_text,
                    source_system: r.source_system,
                    source_url: r.source_url,
                    chain_slug: r.chain_slug,
                    enrichment,
                    outcome: r.outcome.map(FrictionLevel::from),
                }
            })
            .collect();

        if let Some(d) = &dept {
            sort_lead_first(&d.name, &mut mins);
        }
        (dept, mins, staff, ag_count, kpis, active_chains, changelog)
    } else {
        (
            None,
            Vec::new(),
            Vec::new(),
            0,
            kpi::compute_department_kpis(&[], &[], as_of),
            Vec::new(),
            Vec::new(),
        )
    };

    let question_rows = db::list_questions_for_person(pool, person.id, 30).await?;
    let questions: Vec<ParliamentQuestionItem> = question_rows
        .into_iter()
        .map(|r| to_question_item(r, as_of))
        .collect();

    Ok(MinisterDetailOutput {
        person,
        current_tenure,
        tenure_history,
        department,
        department_ministers,
        political_staff,
        agency_count,
        department_kpis,
        personal_answer_sla,
        active_chains,
        changelog,
        questions,
    })
}

pub async fn department_detail(
    ctx: Ctx<AppState>,
    input: DepartmentDetailInput,
) -> RpcResult<DepartmentDetailOutput> {
    let pool = &ctx.state.db;
    let as_of = Utc::now().date_naive();

    let department = db::get_department_by_slug(pool, input.slug.trim())
        .await?
        .ok_or_else(|| {
            RpcError::not_found(format!("Departementet '{}' hittades inte", input.slug))
        })?;

    let (
        dept_tenures,
        agency_rows,
        dept_chains,
        dept_docs,
        pipeline_rows,
        changelog_rows,
        question_rows,
    ) = tokio::try_join!(
        db::list_current_tenures_for_department(pool, department.id),
        db::list_agencies_for_department(pool, department.id),
        db::list_department_chains_for_kpi(pool, department.id),
        db::list_department_docs_for_kpi(pool, department.id),
        db::list_department_pipeline_chains(pool, department.id, 60),
        db::list_department_changelog(pool, department.id, 30),
        db::list_questions_for_department(pool, department.id, 30),
    )?;

    let name_map: HashMap<Uuid, String> = dept_tenures
        .iter()
        .map(|t| (t.person_id, t.full_name.clone()))
        .collect();
    let mut ministers = Vec::new();
    let mut political_staff = Vec::new();
    for t in dept_tenures {
        match t.role_kind {
            TenureRoleKind::PrimeMinister | TenureRoleKind::Minister => {
                ministers.push(MinisterBadge {
                    id: t.person_id,
                    slug: t.slug,
                    full_name: t.full_name,
                    role_title: t.role_title,
                    role_kind: t.role_kind,
                    party: t.party,
                    portrait_url: t.portrait_url,
                    valid_from: t.valid_from,
                    valid_to: t.valid_to,
                });
            }
            TenureRoleKind::StateSecretary => {
                let reports_to_name = t
                    .reports_to_person_id
                    .and_then(|rid| name_map.get(&rid).cloned());
                political_staff.push(PoliticalStaffMember {
                    id: t.person_id,
                    full_name: t.full_name,
                    role_title: t.role_title,
                    party: t.party,
                    reports_to_name,
                    valid_from: t.valid_from,
                    source_url: t.source_url,
                });
            }
        }
    }
    sort_lead_first(&department.name, &mut ministers);

    let agencies = agency_rows
        .into_iter()
        .map(|a| OrgAgencyItem {
            id: a.id,
            slug: a.slug,
            name: a.name,
            short_name: a.short_name,
            org_number: a.org_number,
            category: a.category,
            source_name: a.source_name,
            source_url: a.source_url,
        })
        .collect();

    let chain_kpi_rows: Vec<ChainKpiRow> = dept_chains
        .into_iter()
        .map(|c| ChainKpiRow {
            current_stage: c.current_stage,
            started_date: c.started_date,
            decided_date: c.decided_date,
            friction_rating: c.friction_rating.map(FrictionLevel::from),
        })
        .collect();
    let doc_kpi_rows: Vec<DocKpiRow> = dept_docs
        .into_iter()
        .map(|d| DocKpiRow {
            doc_type: d.doc_type,
            published_date: d.published_date,
            submitted_date: d.submitted_date,
            answered_date: d.answered_date,
        })
        .collect();
    let kpis = kpi::compute_department_kpis(&chain_kpi_rows, &doc_kpi_rows, as_of);

    let active_chains = pipeline_rows
        .into_iter()
        .map(|c| PipelineChainItem {
            id: c.id,
            slug: c.slug,
            title: c.title,
            current_stage: c.current_stage,
            started_date: c.started_date,
            latest_date: c.latest_date,
            decided_date: c.decided_date,
            document_count: c.document_count,
            friction_rating: c.friction_rating.map(FrictionLevel::from),
            primary_code: c.primary_code,
            ai_headline: c.ai_headline,
        })
        .collect();

    let changelog = changelog_rows
        .into_iter()
        .map(|r| {
            let enrichment = build_enrichment_summary(
                r.enrich_prompt_version,
                r.enrich_model,
                r.enrich_headline,
                r.enrich_summary,
                r.enrich_impacts_json,
                r.enrich_friction_rating,
                r.enrich_friction_rationale,
                r.enrich_explainer_json,
                r.enrich_topic,
                r.enrich_in_force_date,
                r.enrich_budget_impact_sek,
                r.enrich_budget_impact_summary,
                r.enrich_affected_groups_json,
                r.enrich_review_remarks_json,
            );
            ChangelogEntry {
                document_id: r.document_id,
                doc_type: r.doc_type,
                canonical_code: r.canonical_code,
                title: r.title,
                published_date: r.published_date,
                status_text: r.status_text,
                source_system: r.source_system,
                source_url: r.source_url,
                chain_slug: r.chain_slug,
                enrichment,
                outcome: r.outcome.map(FrictionLevel::from),
            }
        })
        .collect();

    let recent_questions = question_rows
        .into_iter()
        .map(|r| to_question_item(r, as_of))
        .collect();

    Ok(DepartmentDetailOutput {
        department,
        ministers,
        political_staff,
        agencies,
        kpis,
        active_chains,
        recent_questions,
        changelog,
    })
}

fn to_question_item(r: db::QuestionRow, as_of: NaiveDate) -> ParliamentQuestionItem {
    let base_date = r.submitted_date.unwrap_or(r.published_date);
    let end_date = r.answered_date.unwrap_or(as_of);
    let wait_days = Some((end_date - base_date).num_days().max(0));
    ParliamentQuestionItem {
        document_id: r.document_id,
        doc_type: r.doc_type,
        canonical_code: r.canonical_code,
        title: r.title,
        published_date: r.published_date,
        submitted_date: r.submitted_date,
        answered_date: r.answered_date,
        wait_days,
        source_url: r.source_url,
        addressed_minister_name: r.addressed_minister_name,
        addressed_minister_slug: r.addressed_minister_slug,
    }
}

fn contains_whole_word(haystack_lower: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return false;
    }
    let bytes = haystack_lower.as_bytes();
    let mut start = 0;
    while let Some(pos) = haystack_lower[start..].find(needle_lower) {
        let abs = start + pos;
        let before_ok = abs == 0
            || !haystack_lower[..abs]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        let after = abs + needle_lower.len();
        let after_ok = after >= bytes.len()
            || !haystack_lower[after..]
                .chars()
                .next()
                .is_some_and(char::is_alphanumeric);
        if before_ok && after_ok {
            return true;
        }
        start = abs + needle_lower.len();
    }
    false
}

fn extract_keywords(text: &str) -> Vec<String> {
    const STOPWORDS: &[&str] = &[
        "regeringen",
        "regeringens",
        "riksdagen",
        "riksdagens",
        "förslag",
        "förslaget",
        "lagförslag",
        "sverige",
        "sveriges",
        "svensk",
        "svenska",
        "regler",
        "reglerna",
        "ändring",
        "ändringar",
        "ändrade",
        "lagen",
        "lagar",
        "genomförande",
        "remiss",
        "promemorian",
        "utredning",
        "betänkande",
        "proposition",
        "skrivelse",
        "rapport",
        "statens",
        "vissa",
        "frågor",
        "gäller",
        "kunna",
        "skulle",
        "mellan",
        "under",
        "efter",
        "genom",
        "enligt",
        "myndighet",
        "myndigheter",
        "departementet",
        "utgiftsområde",
    ];
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for raw in text.split(|c: char| !c.is_alphanumeric()) {
        let w = raw.to_lowercase();
        if w.chars().count() < 5 || w.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if STOPWORDS.contains(&w.as_str()) {
            continue;
        }
        if seen.insert(w.clone()) {
            out.push(w);
        }
    }
    out
}

pub async fn case_detail(
    ctx: Ctx<AppState>,
    input: CaseDetailInput,
) -> RpcResult<CaseDetailOutput> {
    let pool = &ctx.state.db;
    let header = db::get_case_by_slug(pool, input.slug.trim())
        .await?
        .ok_or_else(|| RpcError::not_found(format!("Ärendet '{}' hittades inte", input.slug)))?;

    let timeline_rows = db::list_case_timeline(pool, header.id).await?;

    let (department, department_ministers) = if let Some(dept_id) = header.department_id {
        let (dept, tenures) = tokio::try_join!(
            db::get_department_by_id(pool, dept_id),
            db::list_current_tenures_for_department(pool, dept_id),
        )?;
        let mut mins: Vec<MinisterBadge> = tenures
            .into_iter()
            .filter(|t| {
                matches!(
                    t.role_kind,
                    TenureRoleKind::PrimeMinister | TenureRoleKind::Minister
                )
            })
            .map(|t| MinisterBadge {
                id: t.person_id,
                slug: t.slug,
                full_name: t.full_name,
                role_title: t.role_title,
                role_kind: t.role_kind,
                party: t.party,
                portrait_url: t.portrait_url,
                valid_from: t.valid_from,
                valid_to: t.valid_to,
            })
            .collect();
        if let Some(d) = &dept {
            sort_lead_first(&d.name, &mut mins);
        }
        (dept, mins)
    } else {
        (None, Vec::new())
    };

    let mut votes: Vec<VotePoint> = Vec::new();
    let mut motions: Vec<FollowUpMotion> = Vec::new();
    for r in &timeline_rows {
        if let Some(v) = &r.party_votes_json
            && let Ok(parsed) = serde_json::from_value::<Vec<VotePoint>>(v.clone())
        {
            votes.extend(parsed);
        }
        if let Some(m) = &r.motions_json
            && let Ok(parsed) = serde_json::from_value::<Vec<FollowUpMotion>>(m.clone())
        {
            motions.extend(parsed);
        }
    }

    let timeline: Vec<CaseTimelineDocument> = timeline_rows
        .into_iter()
        .map(|r| {
            let enrichment = build_enrichment_summary(
                r.enrich_prompt_version,
                r.enrich_model,
                r.enrich_headline,
                r.enrich_summary,
                r.enrich_impacts_json,
                r.enrich_friction_rating,
                r.enrich_friction_rationale,
                r.enrich_explainer_json,
                r.enrich_topic,
                r.enrich_in_force_date,
                r.enrich_budget_impact_sek,
                r.enrich_budget_impact_summary,
                r.enrich_affected_groups_json,
                r.enrich_review_remarks_json,
            );
            CaseTimelineDocument {
                document_id: r.document_id,
                external_id: r.external_id,
                doc_type: r.doc_type,
                stage: r.stage,
                link_source: r.link_source,
                matched_citation: r.matched_citation,
                canonical_code: r.canonical_code,
                title: r.title,
                published_date: r.published_date,
                decided_date: r.decided_date,
                committee_code: r.committee_code,
                status_text: r.status_text,
                outcome: r.outcome.map(FrictionLevel::from),
                source_system: r.source_system,
                source_url: r.source_url,
                summary_excerpt: r.summary_excerpt,
                enrichment,
            }
        })
        .collect();

    // Pick the most recent / highest-stage AI enrichment as the chain's lead summary
    // The proposal itself explains the substance best: prefer the proposition, then Lagrådet,
    // the inquiry and so on; among equals prefer a v2 explainer, then the newest document.
    let doc_rank = |t: DocumentDocType| match t {
        DocumentDocType::Prop => 0,
        DocumentDocType::Lagradsremiss => 1,
        DocumentDocType::Sou | DocumentDocType::Ds => 2,
        DocumentDocType::Remiss => 3,
        DocumentDocType::Dir => 4,
        _ => 5,
    };
    let lead_enrichment = timeline
        .iter()
        .enumerate()
        .filter_map(|(i, item)| item.enrichment.as_ref().map(|e| (i, item.doc_type, e)))
        .min_by_key(|(i, doc_type, e)| {
            (
                e.explainer.is_none(),
                doc_rank(*doc_type),
                std::cmp::Reverse(*i),
            )
        })
        .map(|(_, _, e)| e.clone());

    let cycle_time_days = header.decided_date.and_then(|dec| {
        let days = (dec - header.started_date).num_days();
        if days > 0 { Some(days) } else { None }
    });

    let topic = lead_enrichment
        .as_ref()
        .and_then(|e| e.topic)
        .or_else(|| infer_topic(&header.title, department.as_ref().map(|d| d.code.as_str())));
    // The law or the Riksdag decision states the date most reliably, then the bill.
    let force_rank = |t: DocumentDocType| match t {
        DocumentDocType::Sfs => 0,
        DocumentDocType::Bet => 1,
        DocumentDocType::Prop => 2,
        DocumentDocType::Lagradsremiss => 3,
        _ => 4,
    };
    let in_force_date = timeline
        .iter()
        .filter_map(|t| {
            t.enrichment
                .as_ref()
                .and_then(|e| {
                    e.in_force_date
                        .or_else(|| extract_in_force_date(&e.summary))
                })
                .map(|d| (force_rank(t.doc_type), d))
        })
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, d)| d);

    let budget_rank = |t: DocumentDocType| match t {
        DocumentDocType::Prop => 0,
        DocumentDocType::Bet => 1,
        DocumentDocType::Lagradsremiss => 2,
        DocumentDocType::Sou | DocumentDocType::Ds => 3,
        _ => 4,
    };
    let best_budget = timeline
        .iter()
        .filter_map(|t| {
            t.enrichment.as_ref().and_then(|e| {
                if e.budget_impact_sek.is_some() || e.budget_impact_summary.is_some() {
                    Some((
                        budget_rank(t.doc_type),
                        e.budget_impact_sek,
                        e.budget_impact_summary.clone(),
                    ))
                } else {
                    None
                }
            })
        })
        .min_by_key(|(rank, _, _)| *rank);
    let (budget_impact_sek, budget_impact_summary) = match best_budget {
        Some((_, sek, summary)) => (sek, summary),
        None => (None, None),
    };

    let affected_groups = lead_enrichment
        .as_ref()
        .map(|e| e.affected_groups.clone())
        .unwrap_or_default();

    let mut seen_bodies: BTreeSet<String> = BTreeSet::new();
    let mut review_remarks: Vec<ReviewRemarkItem> = Vec::new();
    for doc in &timeline {
        if let Some(enr) = &doc.enrichment {
            for r in &enr.review_remarks {
                let key = r.body.trim().to_lowercase();
                if !key.is_empty() && seen_bodies.insert(key) {
                    review_remarks.push(r.clone());
                }
            }
        }
    }
    // Always surface Lagrådet first when present.
    review_remarks.sort_by_key(|r| {
        if r.body.to_lowercase().contains("lagråd") {
            0
        } else {
            1
        }
    });

    let as_of = Utc::now().date_naive();
    let committee_code = timeline.iter().rev().find_map(|t| t.committee_code.clone());

    // Match agencies mentioned in title, summary, explainer, or timeline documents.
    let mut agency_haystack = String::new();
    agency_haystack.push_str(&header.title);
    agency_haystack.push(' ');
    if let Some(e) = &lead_enrichment {
        agency_haystack.push_str(&e.headline);
        agency_haystack.push(' ');
        agency_haystack.push_str(&e.summary);
        agency_haystack.push(' ');
        if let Some(ex) = &e.explainer {
            agency_haystack.push_str(&ex.affected);
            agency_haystack.push(' ');
            agency_haystack.push_str(&ex.proposal);
            agency_haystack.push(' ');
        }
    }
    for t in &timeline {
        agency_haystack.push_str(&t.title);
        agency_haystack.push(' ');
    }
    let agency_haystack_lower = agency_haystack.to_lowercase();

    let (all_agencies, dept_questions, all_featured, all_depts, all_tenures) = tokio::try_join!(
        db::list_agencies_with_department(pool),
        async {
            if let Some(dept_id) = header.department_id {
                db::list_questions_for_department(pool, dept_id, 100).await
            } else {
                Ok(Vec::new())
            }
        },
        db::list_featured_cases(pool, 300),
        db::list_active_departments(pool),
        db::list_current_tenures(pool),
    )?;

    let mut mentioned_agencies: Vec<MentionedAgencyRef> = Vec::new();
    let mut seen_agency_ids = BTreeSet::new();
    for ag in all_agencies {
        if mentioned_agencies.len() >= 6 {
            break;
        }
        let name_lower = ag.name.to_lowercase();
        let matched = (name_lower.chars().count() >= 6
            && agency_haystack_lower.contains(&name_lower))
            || ag.short_name.as_deref().is_some_and(|sn| {
                let sn_lower = sn.to_lowercase();
                sn_lower.chars().count() >= 3
                    && contains_whole_word(&agency_haystack_lower, &sn_lower)
            });
        if matched && seen_agency_ids.insert(ag.id) {
            mentioned_agencies.push(MentionedAgencyRef {
                id: ag.id,
                slug: ag.slug,
                name: ag.name,
                short_name: ag.short_name,
                department_slug: ag.department_slug,
                department_name: ag.department_name,
                source_url: ag.source_url,
            });
        }
    }

    // Match parliamentary questions/interpellations in the same department by keyword overlap.
    let mut kw_source = header.title.clone();
    if let Some(e) = &lead_enrichment {
        kw_source.push(' ');
        kw_source.push_str(&e.headline);
    }
    let keywords = extract_keywords(&kw_source);
    let mut scored_questions: Vec<(usize, db::QuestionRow)> = dept_questions
        .into_iter()
        .filter_map(|q| {
            let q_lower = q.title.to_lowercase();
            let hits = keywords
                .iter()
                .filter(|k| q_lower.contains(k.as_str()))
                .count();
            if hits > 0 { Some((hits, q)) } else { None }
        })
        .collect();
    scored_questions.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| b.1.published_date.cmp(&a.1.published_date))
    });
    let related_questions: Vec<ParliamentQuestionItem> = scored_questions
        .into_iter()
        .take(5)
        .map(|(_, r)| to_question_item(r, as_of))
        .collect();

    // Related cases in the same topic (or department), excluding this case.
    let mut mins_by_dept: HashMap<Uuid, Vec<MinisterBadge>> = HashMap::new();
    for t in all_tenures {
        if matches!(
            t.role_kind,
            TenureRoleKind::PrimeMinister | TenureRoleKind::Minister
        ) {
            mins_by_dept
                .entry(t.department_id)
                .or_default()
                .push(MinisterBadge {
                    id: t.person_id,
                    slug: t.slug,
                    full_name: t.full_name,
                    role_title: t.role_title,
                    role_kind: t.role_kind,
                    party: t.party,
                    portrait_url: t.portrait_url,
                    valid_from: t.valid_from,
                    valid_to: t.valid_to,
                });
        }
    }
    let mut leads_by_code: HashMap<String, MinisterBadge> = HashMap::new();
    for d in &all_depts {
        if let Some(mut ms) = mins_by_dept.remove(&d.id) {
            sort_lead_first(&d.name, &mut ms);
            if let Some(first) = ms.into_iter().next() {
                leads_by_code.insert(d.code.clone(), first);
            }
        }
    }
    let dept_code = department.as_ref().map(|d| d.code.as_str());
    let related_cases: Vec<FeaturedCaseItem> = all_featured
        .into_iter()
        .filter(|r| r.id != header.id)
        .map(|r| to_featured_case(r, &leads_by_code))
        .filter(|c| {
            (topic.is_some() && c.topic == topic)
                || (dept_code.is_some() && c.department_code.as_deref() == dept_code)
        })
        .take(4)
        .collect();

    Ok(CaseDetailOutput {
        id: header.id,
        slug: header.slug,
        chain_key: header.chain_key,
        title: header.title,
        current_stage: header.current_stage,
        started_date: header.started_date,
        latest_date: header.latest_date,
        decided_date: header.decided_date,
        cycle_time_days,
        friction_rating: header.friction_rating.map(FrictionLevel::from),
        department,
        department_ministers,
        lead_enrichment,
        timeline,
        topic,
        in_force_date,
        budget_impact_sek,
        budget_impact_summary,
        affected_groups,
        review_remarks,
        committee_code,
        mentioned_agencies,
        related_questions,
        related_cases,
        votes,
        motions,
    })
}

pub async fn status(ctx: Ctx<AppState>, _input: ()) -> RpcResult<StatusOutput> {
    let pool = &ctx.state.db;
    let (recent_runs, ai_batches, counts) = tokio::try_join!(
        sync_db::list_sync_runs(pool, 20),
        sync_db::list_recent_ai_batches(pool, 20),
        db::fetch_status_counts(pool),
    )?;
    let latest_run = recent_runs.first().cloned();
    let opper_configured = batch::is_configured();
    let ai_mode = if opper_configured {
        "batch"
    } else {
        "disabled"
    }
    .to_string();
    let ai_provider_label = "Opper.ai Batch API (/v3/batches · ~50 % rabatt)";
    let ai_provider_url = "https://api.opper.ai";

    let source_status = |key: &str, fallback: &str| -> String {
        latest_run
            .as_ref()
            .and_then(|r| r.source_summary.get(key))
            .and_then(|v| v.get("status"))
            .and_then(|v| v.as_str())
            .unwrap_or(fallback)
            .to_string()
    };

    let data_sources = vec![
        DataSourceCard {
            id: "riksdagen".to_string(),
            tier: "Tier 1 · Primär".to_string(),
            name: "Riksdagens öppna data".to_string(),
            url: "https://data.riksdagen.se".to_string(),
            status: source_status("riksdagen", "pending"),
            description: "Statsråd, historiska mandatperioder, propositioner, betänkanden, interpellationer, skriftliga frågor, direktiv, SOU och SFS.".to_string(),
            record_count: counts.riksdagen_docs,
        },
        DataSourceCard {
            id: "g0v_regeringen".to_string(),
            tier: "Tier 2 · Defensiv".to_string(),
            name: "g0v.se & Regeringen.se".to_string(),
            url: "https://g0v.se".to_string(),
            status: source_status("g0v_regeringen", "pending"),
            description: "Remisser, lagrådsremisser, förstadiekedjor samt statssekreterare i Regeringskansliet.".to_string(),
            record_count: counts.g0v_docs,
        },
        DataSourceCard {
            id: "agencies".to_string(),
            tier: "Tier 3 · Baslinje".to_string(),
            name: "Myndighetsregistret (SCB / Regeringen.se)".to_string(),
            url: "https://www.regeringen.se/myndigheter-med-flera/".to_string(),
            status: source_status("agencies", "ok"),
            description: "Versionshanterad och källhänvisad koppling mellan centrala statliga myndigheter och departement bakom utbytbart adaptergränssnitt.".to_string(),
            record_count: counts.agencies,
        },
        DataSourceCard {
            id: "opper_ai".to_string(),
            tier: "AI-berikning".to_string(),
            name: ai_provider_label.to_string(),
            url: ai_provider_url.to_string(),
            status: source_status(
                "opper_ai",
                if opper_configured { "ready" } else { "skipped" },
            ),
            description: "Neutral svensk sammanfattning (rubrik, 2 meningar, 1–3 effekter) och saklig friktionsklassificering versionerad per prompt_version.".to_string(),
            record_count: counts.enrichments,
        },
    ];

    let methodology = vec![
        MethodologyNote {
            title: "Konstitutionell avgränsning (inget ministerstyre)".to_string(),
            body: CONSTITUTIONAL_NOTICE.to_string(),
        },
        MethodologyNote {
            title: "Bevarad historik vid ministerbyten".to_string(),
            body: "Alla dokument binds till departement och publiceringsdatum (inte hårt till en enskild person). Tjänstgöringsperioder tidsstämplas med valid_from och valid_to så att departementshistoriken är intakt vid regeringsombildningar.".to_string(),
        },
        MethodologyNote {
            title: "Ledtid (Cycle Time) och ärliga tomma tillstånd".to_string(),
            body: format!(
                "Cycle Time beräknas som medianen i kalenderdagar från första länkade dokumentet i kedjan till riksdagsbeslut (betänkande/SFS). För att undvika missvisande tal krävs minst {} avslutade flerstegskedjor; annars visas \"Otillräckligt underlag\".",
                MIN_CYCLE_TIME_SAMPLES
            ),
        },
        MethodologyNote {
            title: "Svars-SLA på skriftliga frågor och interpellationer".to_string(),
            body: "Beräknas på faktiska inlämnings- och svarsdatum (dokaktivitet INL/BESV) från Riksdagens API. Obesvarade frågor redovisas separat och påverkar inte snittiden för besvarade frågor.".to_string(),
        },
        MethodologyNote {
            title: "Friktionsklassificering & 100 % idempotens".to_string(),
            body: "Friktion (approved / remarks / rejected / neutral) hämtas deterministiskt ur utskottsförslag samt kompletteras med Opper.ai där underlag finns. Varje dokument berikas högst en gång per prompt_version; omsynkning skapar 0 dubbletter och 0 onödiga AI-anrop.".to_string(),
        },
    ];

    Ok(StatusOutput {
        latest_run,
        recent_runs,
        ai_batches,
        ai_mode,
        counts: SystemCounts {
            departments: counts.departments,
            active_ministers: counts.active_ministers,
            active_state_secretaries: counts.active_state_secretaries,
            agencies: counts.agencies,
            documents: counts.documents,
            chains: counts.chains,
            enrichments: counts.enrichments,
            enrichable_documents: counts.enrichable_documents,
        },
        data_sources,
        opper_configured,
        prompt_version: CURRENT_PROMPT_VERSION.to_string(),
        cron_schedule: "0 0 */6 * * * (synk var 6:e timme) · 0 */15 * * * * (batch-pollning)"
            .to_string(),
        methodology,
    })
}

fn resolve_affected_groups(
    affected_groups_json: Option<&serde_json::Value>,
    explainer_json: Option<&serde_json::Value>,
) -> Vec<AffectedGroup> {
    if let Some(groups) = affected_groups_json
        .and_then(|v| serde_json::from_value::<Vec<AffectedGroup>>(v.clone()).ok())
        .filter(|v| !v.is_empty())
    {
        return groups;
    }
    explainer_json
        .and_then(|v| serde_json::from_value::<Explainer>(v.clone()).ok())
        .map(|e| derive_affected_groups_from_text(&e.affected))
        .unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn build_enrichment_summary(
    prompt_version: Option<String>,
    model: Option<String>,
    headline: Option<String>,
    summary: Option<String>,
    impacts_json: Option<serde_json::Value>,
    friction_rating: Option<DocumentEnrichmentFrictionRating>,
    friction_rationale: Option<String>,
    explainer_json: Option<serde_json::Value>,
    topic: Option<DocumentEnrichmentTopic>,
    in_force_date: Option<NaiveDate>,
    budget_impact_sek: Option<i64>,
    budget_impact_summary: Option<String>,
    affected_groups_json: Option<serde_json::Value>,
    review_remarks_json: Option<serde_json::Value>,
) -> Option<EnrichmentSummary> {
    let headline = headline?;
    let summary = summary?;
    let impacts: Vec<String> = impacts_json
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let affected_groups =
        resolve_affected_groups(affected_groups_json.as_ref(), explainer_json.as_ref());
    let review_remarks: Vec<ReviewRemarkItem> = review_remarks_json
        .and_then(|v| serde_json::from_value::<Vec<ReviewRemark>>(v).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|r| ReviewRemarkItem {
            body: r.body,
            stance: FrictionLevel::from(r.stance),
            summary: r.summary,
        })
        .collect();

    Some(EnrichmentSummary {
        prompt_version: prompt_version.unwrap_or_else(|| CURRENT_PROMPT_VERSION.to_string()),
        model: model.unwrap_or_else(|| "opper".to_string()),
        headline,
        summary,
        impacts,
        friction_rating: friction_rating.map(FrictionLevel::from),
        friction_rationale,
        topic,
        in_force_date,
        budget_impact_sek,
        budget_impact_summary,
        affected_groups,
        review_remarks,
        explainer: explainer_json
            .and_then(|v| serde_json::from_value::<Explainer>(v).ok())
            .map(|e| PlainExplainer {
                problem: e.problem,
                proposal: e.proposal,
                expected_effect: e.expected_effect,
                example: e.example,
                affected: e.affected,
            }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn badge(title: &str, kind: TenureRoleKind) -> MinisterBadge {
        MinisterBadge {
            id: Uuid::new_v4(),
            slug: title.to_lowercase(),
            full_name: title.to_string(),
            role_title: title.to_string(),
            role_kind: kind,
            party: None,
            portrait_url: None,
            valid_from: NaiveDate::from_ymd_opt(2024, 1, 1).unwrap(),
            valid_to: None,
        }
    }

    #[test]
    fn department_head_is_sorted_first() {
        let mut fi = vec![
            badge("Finansmarknadsminister", TenureRoleKind::Minister),
            badge("Finansminister", TenureRoleKind::Minister),
        ];
        sort_lead_first("Finansdepartementet", &mut fi);
        assert_eq!(fi[0].role_title, "Finansminister");

        let mut li = vec![
            badge("Jord- och skogsbruksminister", TenureRoleKind::Minister),
            badge("Landsbygdsminister", TenureRoleKind::Minister),
        ];
        sort_lead_first("Landsbygds- och infrastrukturdepartementet", &mut li);
        assert_eq!(li[0].role_title, "Landsbygdsminister");

        let mut sb = vec![
            badge("EU-minister", TenureRoleKind::Minister),
            badge("Statsminister", TenureRoleKind::PrimeMinister),
        ];
        sort_lead_first("Statsrådsberedningen", &mut sb);
        assert_eq!(sb[0].role_title, "Statsminister");
    }

    #[test]
    fn extracts_swedish_in_force_dates_from_summary() {
        assert_eq!(
            extract_in_force_date("Lagändringen föreslås börja gälla den 1 april 2027."),
            NaiveDate::from_ymd_opt(2027, 4, 1)
        );
        assert_eq!(
            extract_in_force_date("Ändringarna ska börja gälla 1 januari 2027."),
            NaiveDate::from_ymd_opt(2027, 1, 1)
        );
        assert_eq!(
            extract_in_force_date("Lagen föreslås gälla från 1 januari 2027."),
            NaiveDate::from_ymd_opt(2027, 1, 1)
        );
        assert_eq!(
            extract_in_force_date("Lagen träder i kraft den 15 juli 2027."),
            NaiveDate::from_ymd_opt(2027, 7, 15)
        );
        assert_eq!(extract_in_force_date("Ingen datumangivelse här."), None);
    }

    #[test]
    fn infers_topic_from_title_before_department_fallback() {
        assert_eq!(
            infer_topic("Utgiftsområde 8 Migration", Some("S")),
            Some(DocumentEnrichmentTopic::Migration)
        );
        assert_eq!(
            infer_topic("En myndighet för redovisning och revision", Some("KN")),
            Some(DocumentEnrichmentTopic::Ekonomi)
        );
        assert_eq!(
            infer_topic(
                "Utgiftsområde 12 Ekonomisk trygghet för familjer och barn",
                Some("S")
            ),
            Some(DocumentEnrichmentTopic::Familj)
        );
        assert_eq!(
            infer_topic("Något helt generiskt utan nyckelord", Some("Fi")),
            Some(DocumentEnrichmentTopic::Ekonomi)
        );
    }
}
