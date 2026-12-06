//! Modular external data source adapters (Tier 1 Riksdagen, Tier 2 g0v.se/regeringen.se, Tier 3 Agencies).

pub mod agencies;
pub mod g0v;
pub mod riksdagen;

use chrono::NaiveDate;

use crate::db::{DocumentDocType, DocumentOutcome, DocumentSourceSystem, TenureRoleKind};
use crate::features::sync::chain_linker::ExplicitDocEdge;

#[derive(Debug, Clone)]
pub struct IngestedPerson {
    pub external_id: String,
    pub intressent_id: Option<String>,
    pub full_name: String,
    pub first_name: String,
    pub last_name: String,
    pub party: Option<String>,
    pub portrait_url: Option<String>,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct IngestedTenure {
    pub person_external_id: String,
    pub department_code: String,
    pub reports_to_name: Option<String>,
    pub role_title: String,
    pub role_kind: TenureRoleKind,
    pub valid_from: NaiveDate,
    pub valid_to: Option<NaiveDate>,
    pub is_current: bool,
    pub source_system: String,
    pub source_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct IngestedDocument {
    pub external_id: String,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub parliament_session: Option<String>,
    pub designation: Option<String>,
    pub title: String,
    pub department_code: Option<String>,
    pub addressed_intressent_id: Option<String>,
    pub committee_code: Option<String>,
    pub published_date: NaiveDate,
    pub submitted_date: Option<NaiveDate>,
    pub answered_date: Option<NaiveDate>,
    pub decided_date: Option<NaiveDate>,
    pub status_text: Option<String>,
    pub outcome: Option<DocumentOutcome>,
    pub source_system: DocumentSourceSystem,
    pub source_url: String,
    pub summary_excerpt: Option<String>,
    pub party_votes_json: Option<serde_json::Value>,
    pub motions_json: Option<serde_json::Value>,
}

#[derive(Debug, Default)]
pub struct Tier1Payload {
    pub people: Vec<IngestedPerson>,
    pub tenures: Vec<IngestedTenure>,
    pub documents: Vec<IngestedDocument>,
    pub edges: Vec<ExplicitDocEdge>,
}

#[derive(Debug, Default)]
pub struct Tier2Payload {
    pub documents: Vec<IngestedDocument>,
    pub chain_groups: Vec<Vec<String>>,
    pub state_secretaries: Vec<(IngestedPerson, IngestedTenure)>,
    pub dept_overrides_by_canonical: std::collections::HashMap<String, (String, Option<String>)>,
}

/// Parse `YYYY-MM-DD` from strings like `"2026-12-04 11:30:00"` or `"2026-12-04"`.
pub fn parse_date_prefix(raw: &str) -> Option<NaiveDate> {
    let trimmed = raw.trim();
    if trimmed.len() < 10 {
        return None;
    }
    NaiveDate::parse_from_str(&trimmed[..10], "%Y-%m-%d").ok()
}

/// Normalize Riksdagen JSON fields that may be either an array, a single object, or null.
pub fn json_one_or_many(val: Option<&serde_json::Value>) -> Vec<&serde_json::Value> {
    match val {
        Some(serde_json::Value::Array(arr)) => arr.iter().collect(),
        Some(obj @ serde_json::Value::Object(_)) => vec![obj],
        _ => Vec::new(),
    }
}

pub fn json_str<'a>(obj: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    obj.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
}
