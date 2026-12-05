//! Tier 3 adapter: independent Swedish central government agencies mapped to ministries.
//!
//! Designed behind the [`AgencyAdapter`] trait so the versioned, source-attributed baseline
//! (`server/data/agencies.json`) can be swapped for a live open-data feed in v2 without
//! touching the database schema or sync pipeline.

use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct AgencyRecord {
    pub department_code: String,
    pub slug: String,
    pub name: String,
    pub short_name: Option<String>,
    pub org_number: Option<String>,
    pub category: String,
    pub source_name: String,
    pub source_url: String,
}

pub trait AgencyAdapter: Send + Sync {
    fn source_label(&self) -> &'static str;
    fn load(&self) -> anyhow::Result<Vec<AgencyRecord>>;
}

/// Embedded versioned baseline built from SCB Myndighetsregistret and `regeringen.se/myndigheter-med-flera/`.
pub struct SeedAgencyAdapter;

#[derive(Deserialize)]
struct AgenciesFile {
    metadata: AgenciesMetadata,
    agencies: Vec<AgencyEntry>,
}

#[derive(Deserialize)]
struct AgenciesMetadata {
    source_name: String,
    source_url: String,
}

#[derive(Deserialize)]
struct AgencyEntry {
    department_code: String,
    slug: String,
    name: String,
    short_name: Option<String>,
    org_number: Option<String>,
    category: String,
}

impl AgencyAdapter for SeedAgencyAdapter {
    fn source_label(&self) -> &'static str {
        "agencies_seed_v1"
    }

    fn load(&self) -> anyhow::Result<Vec<AgencyRecord>> {
        let raw = include_str!("../../../../data/agencies.json");
        let parsed: AgenciesFile = serde_json::from_str(raw)?;
        let out = parsed
            .agencies
            .into_iter()
            .map(|a| AgencyRecord {
                department_code: a.department_code,
                slug: a.slug,
                name: a.name,
                short_name: a.short_name,
                org_number: a.org_number,
                category: a.category,
                source_name: parsed.metadata.source_name.clone(),
                source_url: parsed.metadata.source_url.clone(),
            })
            .collect();
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn seed_agencies_parse_cleanly_with_unique_slugs() {
        let records = SeedAgencyAdapter.load().expect("seed agencies valid JSON");
        assert!(records.len() >= 80, "expected >= 80 core Swedish agencies");
        let mut slugs = HashSet::new();
        for rec in &records {
            assert!(
                slugs.insert(rec.slug.clone()),
                "duplicate agency slug: {}",
                rec.slug
            );
            assert!(!rec.source_url.is_empty());
        }
    }
}
