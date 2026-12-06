//! Deterministic Swedish legislative document citation parser and chain linker.
//!
//! Links documents across the Swedish legislative pipeline:
//! `Dir.` -> `SOU` / `Ds` -> `Remiss` -> `Lagrådsremiss` -> `Prop.` -> `Bet.` -> `SFS`.
//!
//! Combines three evidence layers:
//! 1. Structured Riksdagen `dokreferens` edges (`behandlar`, `behandlas_i`)
//! 2. Pre-linked `g0v.se/api/chains.json` groups (matched by URL or canonical code)
//! 3. Regex citation extraction from Swedish document titles, summaries, and excerpts.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::OnceLock;

use chrono::NaiveDate;
use regex::Regex;
use uuid::Uuid;

use crate::db::{
    ChainDocumentLinkSource, ChainDocumentStage, DocumentDocType, DocumentOutcome,
    LegislativeChainCurrentStage, LegislativeChainFrictionRating,
};
use crate::features::sync::slug::slugify;

/// A normalized Swedish official document designation.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Citation {
    pub kind: CitationKind,
    pub canonical: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CitationKind {
    Dir,
    Sou,
    Ds,
    Prop,
    Bet,
    Sfs,
}

impl CitationKind {
    pub fn stage(self) -> ChainDocumentStage {
        match self {
            CitationKind::Dir => ChainDocumentStage::Dir,
            CitationKind::Sou | CitationKind::Ds => ChainDocumentStage::Sou,
            CitationKind::Prop => ChainDocumentStage::Prop,
            CitationKind::Bet => ChainDocumentStage::Bet,
            CitationKind::Sfs => ChainDocumentStage::Sfs,
        }
    }
}

/// Extract and normalize Swedish document designations (`Dir.`, `SOU`, `Ds`, `Prop.`, `Bet.`, `SFS`)
/// from arbitrary Swedish text (titles, summaries, excerpts, or regeringen.se URLs).
pub fn extract_citations(text: &str) -> Vec<Citation> {
    static RE_DIR: OnceLock<Regex> = OnceLock::new();
    static RE_SOU: OnceLock<Regex> = OnceLock::new();
    static RE_DS: OnceLock<Regex> = OnceLock::new();
    static RE_PROP: OnceLock<Regex> = OnceLock::new();
    static RE_BET: OnceLock<Regex> = OnceLock::new();
    static RE_SFS: OnceLock<Regex> = OnceLock::new();
    static RE_URL_DIR: OnceLock<Regex> = OnceLock::new();
    static RE_URL_SOU: OnceLock<Regex> = OnceLock::new();
    static RE_URL_DS: OnceLock<Regex> = OnceLock::new();
    static RE_URL_PROP: OnceLock<Regex> = OnceLock::new();

    let re_dir = RE_DIR.get_or_init(|| {
        Regex::new(r"(?i)\b(?:kommittédirektiv|tilläggsdirektiv|dir\.?)\s+(20\d{2}|19\d{2})\s*[:/]\s*(\d{1,4})\b")
            .expect("valid dir regex")
    });
    let re_sou = RE_SOU.get_or_init(|| {
        Regex::new(r"(?i)\bsou\s+(20\d{2}|19\d{2})\s*[:/]\s*(\d{1,4})\b").expect("valid sou regex")
    });
    let re_ds = RE_DS.get_or_init(|| {
        Regex::new(r"(?i)\bds\s+(20\d{2}|19\d{2})\s*[:/\s]\s*(\d{1,4})\b").expect("valid ds regex")
    });
    let re_prop = RE_PROP.get_or_init(|| {
        Regex::new(
            r"(?i)\b(?:proposition|prop\.?)\s+(20\d{2}/\d{2}|19\d{2}/\d{2})\s*:\s*(\d{1,4})\b",
        )
        .expect("valid prop regex")
    });
    let re_bet = RE_BET.get_or_init(|| {
        Regex::new(r"(?i)\b(?:betänkande|bet\.?)?\s*(20\d{2}/\d{2}|19\d{2}/\d{2})\s*:\s*([A-ZÅÄÖ]{1,3}U\d{1,3})\b")
            .expect("valid bet regex")
    });
    let re_sfs = RE_SFS.get_or_init(|| {
        Regex::new(r"(?i)\bsfs\s+(20\d{2}|19\d{2})\s*:\s*(\d{1,5})\b").expect("valid sfs regex")
    });
    // regeringen.se URL patterns such as `/dir.-202562`, `/sou-2025113/`, `/ds-202524/`, `/prop-202526169/`
    let re_url_dir = RE_URL_DIR.get_or_init(|| {
        Regex::new(r"(?i)/dir\.?-(20\d{2})(\d{1,4})(?:/|\s|$)").expect("valid url dir regex")
    });
    let re_url_sou = RE_URL_SOU.get_or_init(|| {
        Regex::new(r"(?i)/sou-(20\d{2})(\d{1,4})(?:/|\s|$)").expect("valid url sou regex")
    });
    let re_url_ds = RE_URL_DS.get_or_init(|| {
        Regex::new(r"(?i)/ds-(20\d{2})(\d{1,4})(?:/|\s|$)").expect("valid url ds regex")
    });
    let re_url_prop = RE_URL_PROP.get_or_init(|| {
        Regex::new(r"(?i)/prop\.?-(20\d{2})(\d{2})(\d{1,4})(?:/|\s|$)")
            .expect("valid url prop regex")
    });

    let mut found = BTreeSet::new();

    for cap in re_dir.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Dir,
            canonical: format!("Dir. {}:{}", &cap[1], num),
        });
    }
    for cap in re_url_dir.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Dir,
            canonical: format!("Dir. {}:{}", &cap[1], num),
        });
    }

    for cap in re_sou.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Sou,
            canonical: format!("SOU {}:{}", &cap[1], num),
        });
    }
    for cap in re_url_sou.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Sou,
            canonical: format!("SOU {}:{}", &cap[1], num),
        });
    }

    for cap in re_ds.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Ds,
            canonical: format!("Ds {}:{}", &cap[1], num),
        });
    }
    for cap in re_url_ds.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Ds,
            canonical: format!("Ds {}:{}", &cap[1], num),
        });
    }

    for cap in re_prop.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Prop,
            canonical: format!("Prop. {}:{}", &cap[1], num),
        });
    }
    for cap in re_url_prop.captures_iter(text) {
        let num = cap[3].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Prop,
            canonical: format!("Prop. {}/{}:{}", &cap[1], &cap[2], num),
        });
    }

    for cap in re_bet.captures_iter(text) {
        let code = normalize_committee_designation(&cap[2]);
        found.insert(Citation {
            kind: CitationKind::Bet,
            canonical: format!("Bet. {}:{}", &cap[1], code),
        });
    }

    for cap in re_sfs.captures_iter(text) {
        let num = cap[2].trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        found.insert(Citation {
            kind: CitationKind::Sfs,
            canonical: format!("SFS {}:{}", &cap[1], num),
        });
    }

    found.into_iter().collect()
}

/// Normalize committee report designation casing (e.g. `juu48` -> `JuU48`, `SFU14` -> `SfU14`, `FÖU5` -> `FöU5`).
pub fn normalize_committee_designation(raw: &str) -> String {
    let trimmed = raw.trim();
    let split_idx = trimmed
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    let (prefix, digits) = trimmed.split_at(split_idx);
    let canon_prefix = match prefix.to_lowercase().as_str() {
        "au" => "AU",
        "cu" => "CU",
        "fiu" => "FiU",
        "föu" | "fou" => "FöU",
        "juu" => "JuU",
        "kru" => "KrU",
        "ku" => "KU",
        "mju" => "MJU",
        "nu" => "NU",
        "sfu" => "SfU",
        "sku" => "SkU",
        "sou" => "SoU",
        "tu" => "TU",
        "ubu" => "UbU",
        "uu" => "UU",
        _ => prefix,
    };
    let clean_digits = digits.trim_start_matches('0');
    let clean_digits = if clean_digits.is_empty() && !digits.is_empty() {
        "0"
    } else {
        clean_digits
    };
    format!("{canon_prefix}{clean_digits}")
}

/// Format a document's own canonical Swedish designation from its type, session (`rm`), and number (`beteckning`).
pub fn format_canonical_code(
    doc_type: DocumentDocType,
    rm: Option<&str>,
    beteckning: Option<&str>,
) -> Option<String> {
    let rm = rm.map(str::trim).filter(|s| !s.is_empty())?;
    let bet = beteckning.map(str::trim).filter(|s| !s.is_empty())?;

    // If beteckning already contains `:` (e.g. SFS `2026:1865`), handle cleanly
    if let Some((year, num)) = bet.split_once(':') {
        let num = num.trim_start_matches('0');
        let num = if num.is_empty() { "0" } else { num };
        return match doc_type {
            DocumentDocType::Sfs => Some(format!("SFS {year}:{num}")),
            DocumentDocType::Dir => Some(format!("Dir. {year}:{num}")),
            DocumentDocType::Sou => Some(format!("SOU {year}:{num}")),
            DocumentDocType::Ds => Some(format!("Ds {year}:{num}")),
            DocumentDocType::Prop => Some(format!("Prop. {year}:{num}")),
            DocumentDocType::Bet => Some(format!(
                "Bet. {year}:{}",
                normalize_committee_designation(num)
            )),
            _ => Some(format!("{year}:{num}")),
        };
    }

    let clean_num = bet.trim_start_matches('0');
    let clean_num = if clean_num.is_empty() { "0" } else { clean_num };
    match doc_type {
        DocumentDocType::Dir => Some(format!("Dir. {rm}:{clean_num}")),
        DocumentDocType::Sou => Some(format!("SOU {rm}:{clean_num}")),
        DocumentDocType::Ds => Some(format!("Ds {rm}:{clean_num}")),
        DocumentDocType::Prop => Some(format!("Prop. {rm}:{clean_num}")),
        DocumentDocType::Bet => Some(format!(
            "Bet. {rm}:{}",
            normalize_committee_designation(bet)
        )),
        DocumentDocType::Sfs => Some(format!("SFS {rm}:{clean_num}")),
        DocumentDocType::Ip => Some(format!("IP {rm}:{clean_num}")),
        DocumentDocType::Fr => Some(format!("Fr {rm}:{clean_num}")),
        DocumentDocType::Remiss | DocumentDocType::Lagradsremiss => None,
    }
}

/// Map a legislative `DocumentDocType` to its pipeline stage. Non-legislative types (`ip`, `fr`) return `None`.
pub fn doc_type_to_stage(doc_type: DocumentDocType) -> Option<ChainDocumentStage> {
    match doc_type {
        DocumentDocType::Dir => Some(ChainDocumentStage::Dir),
        DocumentDocType::Sou | DocumentDocType::Ds => Some(ChainDocumentStage::Sou),
        DocumentDocType::Remiss => Some(ChainDocumentStage::Remiss),
        DocumentDocType::Lagradsremiss => Some(ChainDocumentStage::Lagradsremiss),
        DocumentDocType::Prop => Some(ChainDocumentStage::Prop),
        DocumentDocType::Bet => Some(ChainDocumentStage::Bet),
        DocumentDocType::Sfs => Some(ChainDocumentStage::Sfs),
        DocumentDocType::Ip | DocumentDocType::Fr => None,
    }
}

pub fn stage_rank(stage: ChainDocumentStage) -> u8 {
    match stage {
        ChainDocumentStage::Dir => 0,
        ChainDocumentStage::Sou => 1,
        ChainDocumentStage::Remiss => 2,
        ChainDocumentStage::Lagradsremiss => 3,
        ChainDocumentStage::Prop => 4,
        ChainDocumentStage::Bet => 5,
        ChainDocumentStage::Sfs => 6,
    }
}

pub fn to_chain_current_stage(stage: ChainDocumentStage) -> LegislativeChainCurrentStage {
    match stage {
        ChainDocumentStage::Dir => LegislativeChainCurrentStage::Dir,
        ChainDocumentStage::Sou => LegislativeChainCurrentStage::Sou,
        ChainDocumentStage::Remiss => LegislativeChainCurrentStage::Remiss,
        ChainDocumentStage::Lagradsremiss => LegislativeChainCurrentStage::Lagradsremiss,
        ChainDocumentStage::Prop => LegislativeChainCurrentStage::Prop,
        ChainDocumentStage::Bet => LegislativeChainCurrentStage::Bet,
        ChainDocumentStage::Sfs => LegislativeChainCurrentStage::Sfs,
    }
}

pub fn outcome_to_chain_friction(outcome: DocumentOutcome) -> LegislativeChainFrictionRating {
    match outcome {
        DocumentOutcome::Approved => LegislativeChainFrictionRating::Approved,
        DocumentOutcome::Remarks => LegislativeChainFrictionRating::Remarks,
        DocumentOutcome::Rejected => LegislativeChainFrictionRating::Rejected,
        DocumentOutcome::Neutral => LegislativeChainFrictionRating::Neutral,
    }
}

fn friction_severity(f: LegislativeChainFrictionRating) -> u8 {
    match f {
        LegislativeChainFrictionRating::Neutral => 1,
        LegislativeChainFrictionRating::Approved => 2,
        LegislativeChainFrictionRating::Remarks => 3,
        LegislativeChainFrictionRating::Rejected => 4,
    }
}

/// Minimal document projection passed into the pure chain linker.
#[derive(Debug, Clone)]
pub struct LinkableDocument {
    pub id: Uuid,
    pub external_id: String,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub department_id: Option<Uuid>,
    pub published_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub outcome: Option<DocumentOutcome>,
    pub source_url: String,
    pub summary_excerpt: Option<String>,
}

/// Explicit pairwise document edge discovered during ingestion (e.g. Riksdagen `dokreferens` or g0v chain).
#[derive(Debug, Clone)]
pub struct ExplicitDocEdge {
    pub from_external_id: String,
    pub to_external_id: String,
    pub link_source: ChainDocumentLinkSource,
    pub matched_citation: Option<String>,
}

/// Output of the chain linker ready for deterministic DB upsert.
#[derive(Debug, Clone)]
pub struct LinkedChain {
    pub chain_key: String,
    pub slug: String,
    pub title: String,
    pub department_id: Option<Uuid>,
    pub current_stage: LegislativeChainCurrentStage,
    pub started_date: NaiveDate,
    pub latest_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub friction_rating: Option<LegislativeChainFrictionRating>,
    pub members: Vec<LinkedChainMember>,
}

#[derive(Debug, Clone)]
pub struct LinkedChainMember {
    pub document_id: Uuid,
    pub stage: ChainDocumentStage,
    pub link_source: ChainDocumentLinkSource,
    pub matched_citation: Option<String>,
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            if ra < rb {
                self.parent[rb] = ra;
            } else {
                self.parent[ra] = rb;
            }
        }
    }
}

/// Build deterministic legislative chains from all legislative documents and discovered edges.
pub fn build_chains(
    documents: &[LinkableDocument],
    explicit_edges: &[ExplicitDocEdge],
    g0v_chain_groups: &[Vec<String>],
) -> Vec<LinkedChain> {
    // Filter to legislative pipeline documents only (exclude parliamentary questions fr/ip)
    let leg_docs: Vec<&LinkableDocument> = documents
        .iter()
        .filter(|d| doc_type_to_stage(d.doc_type).is_some())
        .collect();

    if leg_docs.is_empty() {
        return Vec::new();
    }

    let mut uf = UnionFind::new(leg_docs.len());
    let mut by_external_id: HashMap<&str, usize> = HashMap::new();
    let mut by_canonical: HashMap<String, Vec<usize>> = HashMap::new();
    let mut by_url_tail: HashMap<String, usize> = HashMap::new();

    for (idx, doc) in leg_docs.iter().enumerate() {
        by_external_id.insert(doc.external_id.as_str(), idx);
        if let Some(code) = &doc.canonical_code {
            by_canonical.entry(code.clone()).or_default().push(idx);
        }
        // Index by normalized path tail for g0v URL matching
        if let Some(tail) = normalize_url_path(&doc.source_url) {
            by_url_tail.insert(tail, idx);
        }
    }

    // Track best link provenance per document index
    let mut provenance: HashMap<usize, (ChainDocumentLinkSource, Option<String>)> = HashMap::new();

    // 1. Merge documents that share the exact same canonical code (e.g. Riksdagen SOU + g0v SOU)
    for (code, indices) in &by_canonical {
        if indices.len() > 1 {
            let first = indices[0];
            for &other in &indices[1..] {
                uf.union(first, other);
                provenance
                    .entry(other)
                    .or_insert((ChainDocumentLinkSource::RegexCitation, Some(code.clone())));
            }
        }
    }

    // 2. Apply explicit Riksdagen `dokreferens` edges
    for edge in explicit_edges {
        if let (Some(&a), Some(&b)) = (
            by_external_id.get(edge.from_external_id.as_str()),
            by_external_id.get(edge.to_external_id.as_str()),
        ) {
            uf.union(a, b);
            provenance
                .entry(a)
                .or_insert((edge.link_source, edge.matched_citation.clone()));
            provenance
                .entry(b)
                .or_insert((edge.link_source, edge.matched_citation.clone()));
        }
    }

    // 3. Apply g0v.se chain groups (each group is a list of URL paths or canonical codes)
    for group in g0v_chain_groups {
        let mut matched_indices: Vec<usize> = Vec::new();
        for token in group {
            if let Some(tail) = normalize_url_path(token)
                && let Some(&idx) = by_url_tail.get(&tail)
            {
                matched_indices.push(idx);
                continue;
            }
            for cit in extract_citations(token) {
                if let Some(idxs) = by_canonical.get(&cit.canonical) {
                    matched_indices.extend(idxs.iter().copied());
                }
            }
        }
        matched_indices.sort_unstable();
        matched_indices.dedup();
        if matched_indices.len() > 1 {
            let first = matched_indices[0];
            for &other in &matched_indices[1..] {
                uf.union(first, other);
                provenance
                    .entry(other)
                    .or_insert((ChainDocumentLinkSource::G0vChain, None));
            }
        }
    }

    // 4. Regex citation linking: scan title + excerpt + url of every document for citations to other known documents
    for (idx, doc) in leg_docs.iter().enumerate() {
        let mut haystack = String::with_capacity(
            doc.title.len()
                + doc.source_url.len()
                + doc.summary_excerpt.as_deref().map_or(0, str::len)
                + 4,
        );
        haystack.push_str(&doc.title);
        haystack.push(' ');
        haystack.push_str(&doc.source_url);
        if let Some(excerpt) = &doc.summary_excerpt {
            haystack.push(' ');
            haystack.push_str(excerpt);
        }

        let citations = extract_citations(&haystack);
        // Guard against omnibus / budget bills citing 15+ unrelated documents
        if citations.len() > 10 {
            continue;
        }
        for cit in citations {
            // Skip self-citation
            if doc.canonical_code.as_deref() == Some(cit.canonical.as_str()) {
                continue;
            }
            // Only link forward/backward to complementary stages (avoid merging two distinct props)
            if let Some(targets) = by_canonical.get(&cit.canonical) {
                for &target_idx in targets {
                    if target_idx == idx {
                        continue;
                    }
                    let target = leg_docs[target_idx];
                    // Don't merge two distinct propositions or two distinct committee reports via text mentions
                    if doc.doc_type == target.doc_type
                        && matches!(doc.doc_type, DocumentDocType::Prop | DocumentDocType::Bet)
                    {
                        continue;
                    }
                    // Also avoid linking SFS statutes casually referenced in background legal text unless target is SFS in same/next year
                    if target.doc_type == DocumentDocType::Sfs
                        && (target.published_date - doc.published_date)
                            .num_days()
                            .abs()
                            > 400
                    {
                        continue;
                    }
                    uf.union(idx, target_idx);
                    provenance.entry(idx).or_insert((
                        ChainDocumentLinkSource::RegexCitation,
                        Some(cit.canonical.clone()),
                    ));
                    provenance.entry(target_idx).or_insert((
                        ChainDocumentLinkSource::RegexCitation,
                        Some(cit.canonical.clone()),
                    ));
                }
            }
        }
    }

    // 5. Merge Prop + Bet pairs that share the exact same normalized title within 180 days
    // (covers planned committee reports before Riksdagen publishes explicit `dokreferens` edges).
    let mut props_by_title: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, doc) in leg_docs.iter().enumerate() {
        if doc.doc_type == DocumentDocType::Prop {
            let norm = doc.title.trim().to_lowercase();
            if norm.len() >= 18 {
                props_by_title.entry(norm).or_default().push(idx);
            }
        }
    }
    for (idx, doc) in leg_docs.iter().enumerate() {
        if doc.doc_type == DocumentDocType::Bet {
            let norm = doc.title.trim().to_lowercase();
            if let Some(prop_indices) = props_by_title.get(&norm) {
                for &prop_idx in prop_indices {
                    let prop = leg_docs[prop_idx];
                    if (doc.published_date - prop.published_date).num_days().abs() <= 180 {
                        uf.union(idx, prop_idx);
                        provenance.entry(idx).or_insert((
                            ChainDocumentLinkSource::RegexCitation,
                            prop.canonical_code.clone(),
                        ));
                        provenance.entry(prop_idx).or_insert((
                            ChainDocumentLinkSource::RegexCitation,
                            doc.canonical_code.clone(),
                        ));
                    }
                }
            }
        }
    }

    // Group connected components deterministically
    let mut components: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for idx in 0..leg_docs.len() {
        let root = uf.find(idx);
        components.entry(root).or_default().push(idx);
    }

    let mut used_slugs: BTreeSet<String> = BTreeSet::new();
    let mut chains = Vec::with_capacity(components.len());

    for (_, mut idxs) in components {
        // Sort deterministically by stage rank then published date then external_id
        idxs.sort_by(|&a, &b| {
            let da = leg_docs[a];
            let db = leg_docs[b];
            let sa = doc_type_to_stage(da.doc_type).map_or(0, stage_rank);
            let sb = doc_type_to_stage(db.doc_type).map_or(0, stage_rank);
            sa.cmp(&sb)
                .then_with(|| da.published_date.cmp(&db.published_date))
                .then_with(|| da.external_id.cmp(&db.external_id))
        });

        // Pick anchor document for stable chain_key, title, and department:
        // Prefer Prop > Lagradsremiss > Bet > Sou/Ds > Remiss > Dir > Sfs
        let anchor_idx = *idxs
            .iter()
            .max_by_key(|&&i| {
                let d = leg_docs[i];
                let prio: u8 = match d.doc_type {
                    DocumentDocType::Prop => 7,
                    DocumentDocType::Lagradsremiss => 6,
                    DocumentDocType::Bet => 5,
                    DocumentDocType::Sou | DocumentDocType::Ds => 4,
                    DocumentDocType::Remiss => 3,
                    DocumentDocType::Dir => 2,
                    DocumentDocType::Sfs => 1,
                    DocumentDocType::Ip | DocumentDocType::Fr => 0,
                };
                (prio, d.published_date, d.external_id.as_str())
            })
            .expect("non-empty component");
        let anchor = leg_docs[anchor_idx];

        let chain_key = match &anchor.canonical_code {
            Some(code) => format!("code:{}", slugify(code)),
            None => format!("doc:{}", slugify(&anchor.external_id)),
        };

        let base_slug = match &anchor.canonical_code {
            Some(code) => slugify(&format!("{code} {}", anchor.title)),
            None => slugify(&anchor.title),
        };
        let slug = if used_slugs.insert(base_slug.clone()) {
            base_slug
        } else {
            let disambiguated = slugify(&format!("{base_slug}-{}", anchor.external_id));
            used_slugs.insert(disambiguated.clone());
            disambiguated
        };

        // Department resolution: prefer anchor's department, else highest-priority member with a department
        let department_id = anchor.department_id.or_else(|| {
            idxs.iter()
                .rev()
                .filter_map(|&i| leg_docs[i].department_id)
                .next()
        });

        let mut max_stage = ChainDocumentStage::Dir;
        let mut started_date = anchor.published_date;
        let mut latest_date = anchor.published_date;
        let mut decided_date: Option<NaiveDate> = None;
        let mut friction_rating: Option<LegislativeChainFrictionRating> = None;
        let mut members = Vec::with_capacity(idxs.len());

        for &i in &idxs {
            let d = leg_docs[i];
            let stage = doc_type_to_stage(d.doc_type).expect("legislative doc");
            if stage_rank(stage) >= stage_rank(max_stage) {
                max_stage = stage;
            }
            if d.published_date < started_date {
                started_date = d.published_date;
            }
            if d.published_date > latest_date {
                latest_date = d.published_date;
            }
            if let Some(dec) = d.decided_date {
                if dec > latest_date {
                    latest_date = dec;
                }
                decided_date = Some(match decided_date {
                    Some(prev) => prev.max(dec),
                    None => dec,
                });
            } else if stage == ChainDocumentStage::Sfs {
                decided_date = Some(match decided_date {
                    Some(prev) => prev.max(d.published_date),
                    None => d.published_date,
                });
            }
            if let Some(out) = d.outcome {
                let candidate = outcome_to_chain_friction(out);
                friction_rating = Some(match friction_rating {
                    Some(prev) if friction_severity(prev) >= friction_severity(candidate) => prev,
                    _ => candidate,
                });
            }

            let (link_source, matched_citation) = if i == anchor_idx && idxs.len() == 1 {
                (ChainDocumentLinkSource::Anchor, d.canonical_code.clone())
            } else {
                provenance
                    .get(&i)
                    .cloned()
                    .unwrap_or((ChainDocumentLinkSource::Anchor, d.canonical_code.clone()))
            };

            members.push(LinkedChainMember {
                document_id: d.id,
                stage,
                link_source,
                matched_citation,
            });
        }

        chains.push(LinkedChain {
            chain_key,
            slug,
            title: clean_chain_title(&anchor.title),
            department_id,
            current_stage: to_chain_current_stage(max_stage),
            started_date,
            latest_date,
            decided_date,
            friction_rating,
            members,
        });
    }

    chains.sort_by(|a, b| {
        b.latest_date
            .cmp(&a.latest_date)
            .then_with(|| a.chain_key.cmp(&b.chain_key))
    });
    chains
}

fn normalize_url_path(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = if let Some(idx) = trimmed.find("://") {
        let rest = &trimmed[idx + 3..];
        rest.find('/').map(|slash| &rest[slash..])?
    } else if trimmed.starts_with('/') {
        trimmed
    } else {
        return None;
    };
    let clean = path.trim_end_matches('/').to_lowercase();
    if clean.is_empty() { None } else { Some(clean) }
}

fn clean_chain_title(raw: &str) -> String {
    let cleaned = raw.trim();
    if cleaned.is_empty() {
        "Namnlöst ärende".to_string()
    } else {
        cleaned.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn extracts_swedish_designations_and_edge_cases() {
        let text = "Tilläggsdirektiv till Utredningen (dir. 2025:08), jfr Dir 2024:30, \
                    samt slutbetänkandet SOU 2025:119 och departementspromemorian Ds 2025:24. \
                    Se även regeringens proposition 2025/26:292, utskottsbetänkande bet. 2025/26:ubu30 \
                    och förordning SFS 2026:0880.";
        let cits = extract_citations(text);
        let canon: Vec<&str> = cits.iter().map(|c| c.canonical.as_str()).collect();
        assert!(canon.contains(&"Dir. 2025:8"), "got {canon:?}");
        assert!(canon.contains(&"Dir. 2024:30"), "got {canon:?}");
        assert!(canon.contains(&"SOU 2025:119"), "got {canon:?}");
        assert!(canon.contains(&"Ds 2025:24"), "got {canon:?}");
        assert!(canon.contains(&"Prop. 2025/26:292"), "got {canon:?}");
        assert!(canon.contains(&"Bet. 2025/26:UbU30"), "got {canon:?}");
        assert!(canon.contains(&"SFS 2026:880"), "got {canon:?}");
    }

    #[test]
    fn extracts_citations_from_regeringen_urls() {
        let urls = "/rattsliga-dokument/kommittedirektiv/2025/06/dir.-202562 \
                    /rattsliga-dokument/statens-offentliga-utredningar/2025/11/sou-2025113/ \
                    /rattsliga-dokument/proposition/2026/03/prop-202526169/";
        let cits = extract_citations(urls);
        let canon: Vec<&str> = cits.iter().map(|c| c.canonical.as_str()).collect();
        assert!(canon.contains(&"Dir. 2025:62"), "got {canon:?}");
        assert!(canon.contains(&"SOU 2025:113"), "got {canon:?}");
        assert!(canon.contains(&"Prop. 2025/26:169"), "got {canon:?}");
    }

    #[test]
    fn normalizes_committee_designations_with_swedish_letters() {
        assert_eq!(normalize_committee_designation("föu5"), "FöU5");
        assert_eq!(normalize_committee_designation("SFU014"), "SfU14");
        assert_eq!(normalize_committee_designation("JUU48"), "JuU48");
    }

    #[test]
    fn links_full_pipeline_from_dir_sou_remiss_prop_bet_and_excludes_questions() {
        let dept_ju = Uuid::now_v7();
        let dir_doc = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "HDB18".into(),
            doc_type: DocumentDocType::Dir,
            canonical_code: Some("Dir. 2025:8".into()),
            title: "Utredning om människohandel".into(),
            department_id: Some(dept_ju),
            published_date: d(2025, 2, 1),
            decided_date: None,
            outcome: None,
            source_url: "https://data.riksdagen.se/dokument/HDB18".into(),
            summary_excerpt: None,
        };
        let sou_doc = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "HDB3119".into(),
            doc_type: DocumentDocType::Sou,
            canonical_code: Some("SOU 2025:119".into()),
            title: "Ett nytt brott mot människohandel".into(),
            department_id: Some(dept_ju),
            published_date: d(2025, 11, 15),
            decided_date: None,
            outcome: None,
            source_url: "https://data.riksdagen.se/dokument/HDB3119".into(),
            summary_excerpt: Some("Utredningen tillsattes genom dir. 2025:8.".into()),
        };
        let remiss_doc = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "g0v:/remisser/2025/12/remiss-av-sou-2025119".into(),
            doc_type: DocumentDocType::Remiss,
            canonical_code: None,
            title: "Remiss av SOU 2025:119 Ett nytt brott mot människohandel".into(),
            department_id: Some(dept_ju),
            published_date: d(2025, 12, 10),
            decided_date: None,
            outcome: None,
            source_url: "https://www.regeringen.se/remisser/2025/12/remiss-av-sou-2025119/".into(),
            summary_excerpt: Some("Remissvar på SOU 2025:119.".into()),
        };
        let prop_doc = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "HD03313".into(),
            doc_type: DocumentDocType::Prop,
            canonical_code: Some("Prop. 2025/26:313".into()),
            title: "Ett nytt brott och andra åtgärder mot människohandel".into(),
            department_id: Some(dept_ju),
            published_date: d(2026, 9, 24),
            decided_date: None,
            outcome: None,
            source_url: "https://data.riksdagen.se/dokument/HD03313".into(),
            summary_excerpt: Some("Propositionen bygger på SOU 2025:119.".into()),
        };
        let bet_doc = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "HE01JuU9".into(),
            doc_type: DocumentDocType::Bet,
            canonical_code: Some("Bet. 2026/27:JuU9".into()),
            title: "Ett nytt brott och andra åtgärder mot människohandel".into(),
            department_id: Some(dept_ju),
            published_date: d(2026, 11, 20),
            decided_date: Some(d(2026, 11, 25)),
            outcome: Some(DocumentOutcome::Approved),
            source_url: "https://data.riksdagen.se/dokument/HE01JuU9".into(),
            summary_excerpt: None,
        };
        let question_doc = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "HE113".into(),
            doc_type: DocumentDocType::Fr,
            canonical_code: Some("Fr 2026/27:3".into()),
            title: "Djurskyddet för delfiner".into(),
            department_id: None,
            published_date: d(2026, 11, 27),
            decided_date: None,
            outcome: None,
            source_url: "https://data.riksdagen.se/dokument/HE113".into(),
            summary_excerpt: None,
        };

        let edges = vec![ExplicitDocEdge {
            from_external_id: "HE01JuU9".into(),
            to_external_id: "HD03313".into(),
            link_source: ChainDocumentLinkSource::RiksdagenRef,
            matched_citation: Some("Prop. 2025/26:313".into()),
        }];

        let chains = build_chains(
            &[
                dir_doc,
                sou_doc,
                remiss_doc,
                prop_doc,
                bet_doc,
                question_doc,
            ],
            &edges,
            &[],
        );

        assert_eq!(chains.len(), 1);
        let chain = &chains[0];
        assert_eq!(chain.chain_key, "code:prop-2025-26-313");
        assert_eq!(chain.members.len(), 5);
        assert_eq!(chain.current_stage, LegislativeChainCurrentStage::Bet);
        assert_eq!(chain.started_date, d(2025, 2, 1));
        assert_eq!(chain.decided_date, Some(d(2026, 11, 25)));
        assert_eq!(chain.department_id, Some(dept_ju));
        assert_eq!(
            chain.friction_rating,
            Some(LegislativeChainFrictionRating::Approved)
        );
    }

    #[test]
    fn does_not_merge_distinct_propositions_that_mention_each_other() {
        let p1 = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "HE031".into(),
            doc_type: DocumentDocType::Prop,
            canonical_code: Some("Prop. 2026/27:1".into()),
            title: "Budgetpropositionen för 2027".into(),
            department_id: None,
            published_date: d(2026, 9, 20),
            decided_date: None,
            outcome: None,
            source_url: "https://data.riksdagen.se/dokument/HE031".into(),
            summary_excerpt: Some("Jämför även Prop. 2026/27:29.".into()),
        };
        let p2 = LinkableDocument {
            id: Uuid::now_v7(),
            external_id: "HE0329".into(),
            doc_type: DocumentDocType::Prop,
            canonical_code: Some("Prop. 2026/27:29".into()),
            title: "Utökat skydd för vissa civila vapentransporter".into(),
            department_id: None,
            published_date: d(2026, 12, 3),
            decided_date: None,
            outcome: None,
            source_url: "https://data.riksdagen.se/dokument/HE0329".into(),
            summary_excerpt: None,
        };

        let chains = build_chains(&[p1, p2], &[], &[]);
        assert_eq!(chains.len(), 2);
    }
}
