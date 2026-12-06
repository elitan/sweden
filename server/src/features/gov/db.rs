//! All read-only SQL queries for the government KPI, org chart, scorecard, case, and status views.

use chrono::NaiveDate;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::db::{
    Agency, ChainDocumentLinkSource, ChainDocumentStage, Department, DocumentDocType,
    DocumentEnrichmentFrictionRating, DocumentEnrichmentTopic, DocumentOutcome,
    DocumentSourceSystem, LegislativeChainCurrentStage, LegislativeChainFrictionRating, Person,
    SyncRun, TenureRoleKind,
};
use crate::features::sync::enrichment::CURRENT_PROMPT_VERSION;

pub async fn list_active_departments(db: &SqlitePool) -> sqlx::Result<Vec<Department>> {
    sqlx::query_as!(
        Department,
        "SELECT id, code, slug, name, is_prime_ministers_office, is_active, source_url, created_at, updated_at
         FROM departments
         WHERE is_active = true
         ORDER BY is_prime_ministers_office DESC, name ASC, id ASC"
    )
    .fetch_all(db)
    .await
}

pub async fn get_department_by_id(db: &SqlitePool, id: Uuid) -> sqlx::Result<Option<Department>> {
    sqlx::query_as!(
        Department,
        "SELECT id, code, slug, name, is_prime_ministers_office, is_active, source_url, created_at, updated_at
         FROM departments
         WHERE id = $1",
        id
    )
    .fetch_optional(db)
    .await
}

pub struct ActiveTenureWithPerson {
    pub person_id: Uuid,
    pub slug: String,
    pub full_name: String,
    pub party: Option<String>,
    pub portrait_url: Option<String>,
    pub department_id: Uuid,
    pub reports_to_person_id: Option<Uuid>,
    pub role_title: String,
    pub role_kind: TenureRoleKind,
    pub valid_from: NaiveDate,
    pub valid_to: Option<NaiveDate>,
    pub source_url: Option<String>,
}

pub async fn list_current_tenures(db: &SqlitePool) -> sqlx::Result<Vec<ActiveTenureWithPerson>> {
    sqlx::query_as!(
        ActiveTenureWithPerson,
        "SELECT t.person_id, p.slug, p.full_name, p.party, p.portrait_url,
                t.department_id, t.reports_to_person_id, t.role_title, t.role_kind,
                t.valid_from, t.valid_to, t.source_url
         FROM tenures t
         JOIN people p ON p.id = t.person_id
         WHERE t.is_current = true
         ORDER BY
           CASE t.role_kind
             WHEN 'prime_minister' THEN 0
             WHEN 'minister' THEN 1
             ELSE 2
           END ASC,
           p.last_name ASC,
           p.first_name ASC,
           t.id ASC"
    )
    .fetch_all(db)
    .await
}

pub async fn list_current_tenures_for_department(
    db: &SqlitePool,
    department_id: Uuid,
) -> sqlx::Result<Vec<ActiveTenureWithPerson>> {
    sqlx::query_as!(
        ActiveTenureWithPerson,
        "SELECT t.person_id, p.slug, p.full_name, p.party, p.portrait_url,
                t.department_id, t.reports_to_person_id, t.role_title, t.role_kind,
                t.valid_from, t.valid_to, t.source_url
         FROM tenures t
         JOIN people p ON p.id = t.person_id
         WHERE t.department_id = $1 AND t.is_current = true
         ORDER BY
           CASE t.role_kind
             WHEN 'prime_minister' THEN 0
             WHEN 'minister' THEN 1
             ELSE 2
           END ASC,
           p.last_name ASC,
           p.first_name ASC,
           t.id ASC",
        department_id,
    )
    .fetch_all(db)
    .await
}

pub async fn list_all_agencies(db: &SqlitePool) -> sqlx::Result<Vec<Agency>> {
    sqlx::query_as!(
        Agency,
        "SELECT id, department_id, slug, name, short_name, org_number, category, source_name, source_url, created_at, updated_at
         FROM agencies
         ORDER BY name ASC, id ASC"
    )
    .fetch_all(db)
    .await
}

pub async fn count_agencies_for_department(
    db: &SqlitePool,
    department_id: Uuid,
) -> sqlx::Result<i64> {
    sqlx::query_scalar!(
        r#"SELECT count(*) AS "count!: i64" FROM agencies WHERE department_id = $1"#,
        department_id,
    )
    .fetch_one(db)
    .await
}

pub struct ChainOverviewRecord {
    pub department_id: Option<Uuid>,
    pub current_stage: LegislativeChainCurrentStage,
    pub started_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub friction_rating: Option<LegislativeChainFrictionRating>,
}

pub async fn list_all_chains_for_kpi(db: &SqlitePool) -> sqlx::Result<Vec<ChainOverviewRecord>> {
    sqlx::query_as!(
        ChainOverviewRecord,
        "SELECT department_id, current_stage, started_date, decided_date, friction_rating
         FROM legislative_chains"
    )
    .fetch_all(db)
    .await
}

pub async fn list_department_chains_for_kpi(
    db: &SqlitePool,
    department_id: Uuid,
) -> sqlx::Result<Vec<ChainOverviewRecord>> {
    sqlx::query_as!(
        ChainOverviewRecord,
        "SELECT department_id, current_stage, started_date, decided_date, friction_rating
         FROM legislative_chains
         WHERE department_id = $1",
        department_id,
    )
    .fetch_all(db)
    .await
}

pub struct DocOverviewRecord {
    pub department_id: Option<Uuid>,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub published_date: NaiveDate,
    pub submitted_date: Option<NaiveDate>,
    pub answered_date: Option<NaiveDate>,
    pub source_url: String,
    pub chain_slug: Option<String>,
}

pub async fn list_all_docs_for_kpi(db: &SqlitePool) -> sqlx::Result<Vec<DocOverviewRecord>> {
    sqlx::query_as!(
        DocOverviewRecord,
        r#"SELECT d.department_id, d.doc_type, d.canonical_code, d.title,
                  d.published_date, d.submitted_date, d.answered_date, d.source_url,
                  (SELECT c.slug FROM chain_documents cd
                   JOIN legislative_chains c ON c.id = cd.chain_id
                   WHERE cd.document_id = d.id
                   LIMIT 1) AS "chain_slug: String"
           FROM documents d
           ORDER BY d.published_date DESC, d.id DESC"#
    )
    .fetch_all(db)
    .await
}

pub async fn list_department_docs_for_kpi(
    db: &SqlitePool,
    department_id: Uuid,
) -> sqlx::Result<Vec<DocOverviewRecord>> {
    sqlx::query_as!(
        DocOverviewRecord,
        r#"SELECT d.department_id, d.doc_type, d.canonical_code, d.title,
                  d.published_date, d.submitted_date, d.answered_date, d.source_url,
                  (SELECT c.slug FROM chain_documents cd
                   JOIN legislative_chains c ON c.id = cd.chain_id
                   WHERE cd.document_id = d.id
                   LIMIT 1) AS "chain_slug: String"
           FROM documents d
           WHERE d.department_id = $1
           ORDER BY d.published_date DESC, d.id DESC"#,
        department_id,
    )
    .fetch_all(db)
    .await
}

pub struct PersonQuestionRecord {
    pub doc_type: DocumentDocType,
    pub published_date: NaiveDate,
    pub submitted_date: Option<NaiveDate>,
    pub answered_date: Option<NaiveDate>,
}

pub async fn list_person_questions_for_sla(
    db: &SqlitePool,
    person_id: Uuid,
) -> sqlx::Result<Vec<PersonQuestionRecord>> {
    sqlx::query_as!(
        PersonQuestionRecord,
        "SELECT doc_type, published_date, submitted_date, answered_date
         FROM documents
         WHERE addressed_person_id = $1
           AND doc_type IN ('fr', 'ip')",
        person_id,
    )
    .fetch_all(db)
    .await
}

pub async fn get_latest_successful_sync(db: &SqlitePool) -> sqlx::Result<Option<SyncRun>> {
    sqlx::query_as!(
        SyncRun,
        "SELECT id, mode, trigger, status, started_at, finished_at,
                departments_upserted, people_upserted, tenures_upserted,
                agencies_upserted, documents_inserted, documents_updated,
                chains_upserted, enrichments_created, enrichment_errors,
                source_summary, error_message
         FROM sync_runs
         WHERE status IN ('succeeded', 'partial')
         ORDER BY started_at DESC, id DESC
         LIMIT 1"
    )
    .fetch_optional(db)
    .await
}

pub async fn get_person_by_slug(db: &SqlitePool, slug: &str) -> sqlx::Result<Option<Person>> {
    sqlx::query_as!(
        Person,
        "SELECT id, external_id, intressent_id, slug, full_name, first_name, last_name,
                party, portrait_url, source_url, created_at, updated_at
         FROM people
         WHERE slug = $1",
        slug,
    )
    .fetch_optional(db)
    .await
}

pub struct PersonTenureRecord {
    pub id: Uuid,
    pub department_id: Uuid,
    pub department_code: String,
    pub department_name: String,
    pub role_title: String,
    pub role_kind: TenureRoleKind,
    pub valid_from: NaiveDate,
    pub valid_to: Option<NaiveDate>,
    pub is_current: bool,
}

pub async fn list_person_tenures(
    db: &SqlitePool,
    person_id: Uuid,
) -> sqlx::Result<Vec<PersonTenureRecord>> {
    sqlx::query_as!(
        PersonTenureRecord,
        "SELECT t.id, t.department_id, d.code AS department_code, d.name AS department_name,
                t.role_title, t.role_kind, t.valid_from, t.valid_to, t.is_current
         FROM tenures t
         JOIN departments d ON d.id = t.department_id
         WHERE t.person_id = $1
         ORDER BY t.is_current DESC, t.valid_from DESC, t.id DESC",
        person_id,
    )
    .fetch_all(db)
    .await
}

pub struct DepartmentChainListRecord {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub current_stage: LegislativeChainCurrentStage,
    pub started_date: NaiveDate,
    pub latest_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub friction_rating: Option<LegislativeChainFrictionRating>,
    pub document_count: i64,
    pub primary_code: Option<String>,
    pub ai_headline: Option<String>,
}

pub async fn list_department_pipeline_chains(
    db: &SqlitePool,
    department_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<DepartmentChainListRecord>> {
    let pv = CURRENT_PROMPT_VERSION;
    sqlx::query_as!(
        DepartmentChainListRecord,
        r#"SELECT c.id, c.slug, c.title, c.current_stage, c.started_date, c.latest_date,
                  c.decided_date, c.friction_rating,
                  (SELECT count(*) FROM chain_documents cd WHERE cd.chain_id = c.id) AS "document_count!: i64",
                  (SELECT d.canonical_code FROM chain_documents cd
                   JOIN documents d ON d.id = cd.document_id
                   WHERE cd.chain_id = c.id AND d.canonical_code IS NOT NULL
                   ORDER BY d.published_date DESC, d.id DESC
                   LIMIT 1) AS "primary_code: String",
                  (SELECT e.headline FROM chain_documents cd
                   JOIN document_enrichments e ON e.document_id = cd.document_id
                   WHERE cd.chain_id = c.id
                   ORDER BY (e.prompt_version = $2) DESC,
                     CASE (SELECT dd.doc_type FROM documents dd WHERE dd.id = e.document_id)
                       WHEN 'prop' THEN 0 WHEN 'lagradsremiss' THEN 1 WHEN 'sou' THEN 2 WHEN 'ds' THEN 2
                       WHEN 'remiss' THEN 3 WHEN 'dir' THEN 4 ELSE 5 END ASC,
                     e.created_at DESC
                   LIMIT 1) AS "ai_headline: String"
           FROM legislative_chains c
           WHERE c.department_id = $1
           ORDER BY c.latest_date DESC, c.id DESC
           LIMIT $3"#,
        department_id,
        pv,
        limit,
    )
    .fetch_all(db)
    .await
}

pub struct ChangelogRow {
    pub document_id: Uuid,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub published_date: NaiveDate,
    pub status_text: Option<String>,
    pub source_system: DocumentSourceSystem,
    pub source_url: String,
    pub outcome: Option<DocumentOutcome>,
    pub chain_slug: Option<String>,
    pub enrich_prompt_version: Option<String>,
    pub enrich_model: Option<String>,
    pub enrich_headline: Option<String>,
    pub enrich_summary: Option<String>,
    pub enrich_impacts_json: Option<serde_json::Value>,
    pub enrich_friction_rating: Option<DocumentEnrichmentFrictionRating>,
    pub enrich_friction_rationale: Option<String>,
    pub enrich_explainer_json: Option<serde_json::Value>,
    pub enrich_topic: Option<DocumentEnrichmentTopic>,
    pub enrich_in_force_date: Option<NaiveDate>,
    pub enrich_budget_impact_sek: Option<i64>,
    pub enrich_budget_impact_summary: Option<String>,
    pub enrich_affected_groups_json: Option<serde_json::Value>,
    pub enrich_review_remarks_json: Option<serde_json::Value>,
}

pub async fn list_department_changelog(
    db: &SqlitePool,
    department_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<ChangelogRow>> {
    let pv = CURRENT_PROMPT_VERSION;
    sqlx::query_as!(
        ChangelogRow,
        r#"SELECT d.id AS document_id, d.doc_type, d.canonical_code, d.title,
                  d.published_date, d.status_text, d.source_system, d.source_url, d.outcome,
                  (SELECT c.slug FROM chain_documents cd
                   JOIN legislative_chains c ON c.id = cd.chain_id
                   WHERE cd.document_id = d.id
                   LIMIT 1) AS "chain_slug: String",
                  e.prompt_version AS "enrich_prompt_version: String",
                  e.model AS "enrich_model: String",
                  e.headline AS "enrich_headline: String",
                  e.summary AS "enrich_summary: String",
                  e.impacts_json AS "enrich_impacts_json: serde_json::Value",
                  e.friction_rating AS "enrich_friction_rating: DocumentEnrichmentFrictionRating",
                  e.friction_rationale AS "enrich_friction_rationale: String",
                  e.explainer_json AS "enrich_explainer_json: serde_json::Value",
                  e.topic AS "enrich_topic: DocumentEnrichmentTopic",
                  e.in_force_date AS "enrich_in_force_date: NaiveDate",
                  e.budget_impact_sek AS "enrich_budget_impact_sek: i64",
                  e.budget_impact_summary AS "enrich_budget_impact_summary: String",
                  e.affected_groups_json AS "enrich_affected_groups_json: serde_json::Value",
                  e.review_remarks_json AS "enrich_review_remarks_json: serde_json::Value"
           FROM documents d
           LEFT JOIN document_enrichments e
             ON e.id = (SELECT e2.id FROM document_enrichments e2
                        WHERE e2.document_id = d.id
                        ORDER BY (e2.prompt_version = $2) DESC, e2.created_at DESC
                        LIMIT 1)
           WHERE d.department_id = $1
           ORDER BY d.published_date DESC, d.id DESC
           LIMIT $3"#,
        department_id,
        pv,
        limit,
    )
    .fetch_all(db)
    .await
}

pub struct CaseHeaderRow {
    pub id: Uuid,
    pub chain_key: String,
    pub slug: String,
    pub title: String,
    pub department_id: Option<Uuid>,
    pub current_stage: LegislativeChainCurrentStage,
    pub started_date: NaiveDate,
    pub latest_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub friction_rating: Option<LegislativeChainFrictionRating>,
}

pub async fn get_case_by_slug(db: &SqlitePool, slug: &str) -> sqlx::Result<Option<CaseHeaderRow>> {
    sqlx::query_as!(
        CaseHeaderRow,
        "SELECT id, chain_key, slug, title, department_id, current_stage,
                started_date, latest_date, decided_date, friction_rating
         FROM legislative_chains
         WHERE slug = $1",
        slug,
    )
    .fetch_optional(db)
    .await
}

pub struct CaseTimelineRow {
    pub document_id: Uuid,
    pub external_id: String,
    pub doc_type: DocumentDocType,
    pub stage: ChainDocumentStage,
    pub link_source: ChainDocumentLinkSource,
    pub matched_citation: Option<String>,
    pub canonical_code: Option<String>,
    pub title: String,
    pub published_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub committee_code: Option<String>,
    pub status_text: Option<String>,
    pub outcome: Option<DocumentOutcome>,
    pub source_system: DocumentSourceSystem,
    pub source_url: String,
    pub summary_excerpt: Option<String>,
    pub party_votes_json: Option<serde_json::Value>,
    pub motions_json: Option<serde_json::Value>,
    pub enrich_prompt_version: Option<String>,
    pub enrich_model: Option<String>,
    pub enrich_headline: Option<String>,
    pub enrich_summary: Option<String>,
    pub enrich_impacts_json: Option<serde_json::Value>,
    pub enrich_friction_rating: Option<DocumentEnrichmentFrictionRating>,
    pub enrich_friction_rationale: Option<String>,
    pub enrich_explainer_json: Option<serde_json::Value>,
    pub enrich_topic: Option<DocumentEnrichmentTopic>,
    pub enrich_in_force_date: Option<NaiveDate>,
    pub enrich_budget_impact_sek: Option<i64>,
    pub enrich_budget_impact_summary: Option<String>,
    pub enrich_affected_groups_json: Option<serde_json::Value>,
    pub enrich_review_remarks_json: Option<serde_json::Value>,
}

pub async fn list_case_timeline(
    db: &SqlitePool,
    chain_id: Uuid,
) -> sqlx::Result<Vec<CaseTimelineRow>> {
    let pv = CURRENT_PROMPT_VERSION;
    sqlx::query_as!(
        CaseTimelineRow,
        r#"SELECT d.id AS document_id, d.external_id, d.doc_type,
                  cd.stage, cd.link_source, cd.matched_citation,
                  d.canonical_code, d.title, d.published_date, d.decided_date,
                  d.committee_code, d.status_text, d.outcome, d.source_system,
                  d.source_url, d.summary_excerpt,
                  d.party_votes_json AS "party_votes_json: serde_json::Value",
                  d.motions_json AS "motions_json: serde_json::Value",
                  e.prompt_version AS "enrich_prompt_version: String",
                  e.model AS "enrich_model: String",
                  e.headline AS "enrich_headline: String",
                  e.summary AS "enrich_summary: String",
                  e.impacts_json AS "enrich_impacts_json: serde_json::Value",
                  e.friction_rating AS "enrich_friction_rating: DocumentEnrichmentFrictionRating",
                  e.friction_rationale AS "enrich_friction_rationale: String",
                  e.explainer_json AS "enrich_explainer_json: serde_json::Value",
                  e.topic AS "enrich_topic: DocumentEnrichmentTopic",
                  e.in_force_date AS "enrich_in_force_date: NaiveDate",
                  e.budget_impact_sek AS "enrich_budget_impact_sek: i64",
                  e.budget_impact_summary AS "enrich_budget_impact_summary: String",
                  e.affected_groups_json AS "enrich_affected_groups_json: serde_json::Value",
                  e.review_remarks_json AS "enrich_review_remarks_json: serde_json::Value"
           FROM chain_documents cd
           JOIN documents d ON d.id = cd.document_id
           LEFT JOIN document_enrichments e
             ON e.id = (SELECT e2.id FROM document_enrichments e2
                        WHERE e2.document_id = d.id
                        ORDER BY (e2.prompt_version = $2) DESC, e2.created_at DESC
                        LIMIT 1)
           WHERE cd.chain_id = $1
           ORDER BY
             CASE cd.stage
               WHEN 'dir' THEN 0
               WHEN 'sou' THEN 1
               WHEN 'remiss' THEN 2
               WHEN 'lagradsremiss' THEN 3
               WHEN 'prop' THEN 4
               WHEN 'bet' THEN 5
               WHEN 'sfs' THEN 6
               ELSE 7
             END ASC,
             d.published_date ASC,
             d.id ASC"#,
        chain_id,
        pv,
    )
    .fetch_all(db)
    .await
}

pub struct FeaturedCaseRow {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub current_stage: LegislativeChainCurrentStage,
    pub department_code: Option<String>,
    pub department_name: Option<String>,
    pub department_slug: Option<String>,
    pub started_date: NaiveDate,
    pub latest_date: NaiveDate,
    pub decided_date: Option<NaiveDate>,
    pub friction_rating: Option<LegislativeChainFrictionRating>,
    pub document_count: i64,
    pub primary_code: Option<String>,
    pub ai_headline: Option<String>,
    pub ai_summary: Option<String>,
    pub ai_impacts_json: Option<serde_json::Value>,
    pub ai_explainer_json: Option<serde_json::Value>,
    pub topic: Option<DocumentEnrichmentTopic>,
    pub in_force_date: Option<NaiveDate>,
    pub budget_impact_sek: Option<i64>,
    pub budget_impact_summary: Option<String>,
    pub affected_groups_json: Option<serde_json::Value>,
    pub committee_code: Option<String>,
}

/// Legislative chains with their best summary: current prompt version first, then the most
/// authoritative document (prop > lagrådsremiss > SOU/Ds > remiss > dir), then the newest.
/// The in-force date comes from the most authoritative summary that states one.
/// Summarized chains come first, then newest activity.
pub async fn list_featured_cases(
    db: &SqlitePool,
    limit: i64,
) -> sqlx::Result<Vec<FeaturedCaseRow>> {
    let pv = CURRENT_PROMPT_VERSION;
    sqlx::query_as!(
        FeaturedCaseRow,
        r#"WITH ranked AS (
               SELECT cd.chain_id, e.headline, e.summary, e.impacts_json, e.explainer_json,
                      e.topic, e.in_force_date, e.budget_impact_sek, e.budget_impact_summary,
                      e.affected_groups_json,
                      ROW_NUMBER() OVER (
                        PARTITION BY cd.chain_id
                        ORDER BY (e.prompt_version = $1) DESC,
                          CASE d.doc_type
                            WHEN 'prop' THEN 0 WHEN 'lagradsremiss' THEN 1 WHEN 'sou' THEN 2 WHEN 'ds' THEN 2
                            WHEN 'remiss' THEN 3 WHEN 'dir' THEN 4 ELSE 5 END ASC,
                          e.created_at DESC
                      ) AS rn,
                      ROW_NUMBER() OVER (
                        PARTITION BY cd.chain_id
                        ORDER BY (e.in_force_date IS NOT NULL) DESC,
                          CASE d.doc_type
                            WHEN 'sfs' THEN 0 WHEN 'bet' THEN 1 WHEN 'prop' THEN 2 WHEN 'lagradsremiss' THEN 3
                            ELSE 4 END ASC,
                          e.created_at DESC
                      ) AS force_rn,
                      ROW_NUMBER() OVER (
                        PARTITION BY cd.chain_id
                        ORDER BY (e.budget_impact_sek IS NOT NULL OR e.budget_impact_summary IS NOT NULL) DESC,
                          CASE d.doc_type
                            WHEN 'prop' THEN 0 WHEN 'bet' THEN 1 WHEN 'lagradsremiss' THEN 2 WHEN 'sou' THEN 3
                            ELSE 4 END ASC,
                          e.created_at DESC
                      ) AS budget_rn
               FROM chain_documents cd
               JOIN document_enrichments e ON e.document_id = cd.document_id
               JOIN documents d ON d.id = cd.document_id
           )
           SELECT c.id, c.slug, c.title, c.current_stage,
                  dept.code AS "department_code: String",
                  dept.name AS "department_name: String",
                  dept.slug AS "department_slug: String",
                  c.started_date, c.latest_date, c.decided_date, c.friction_rating,
                  (SELECT count(*) FROM chain_documents cd WHERE cd.chain_id = c.id) AS "document_count!: i64",
                  (SELECT d.canonical_code FROM chain_documents cd
                   JOIN documents d ON d.id = cd.document_id
                   WHERE cd.chain_id = c.id AND d.canonical_code IS NOT NULL
                   ORDER BY d.published_date DESC, d.id DESC
                   LIMIT 1) AS "primary_code: String",
                  lead.headline AS "ai_headline: String",
                  lead.summary AS "ai_summary: String",
                  lead.impacts_json AS "ai_impacts_json: serde_json::Value",
                  lead.explainer_json AS "ai_explainer_json: serde_json::Value",
                  lead.topic AS "topic: DocumentEnrichmentTopic",
                  force.in_force_date AS "in_force_date: NaiveDate",
                  budget.budget_impact_sek AS "budget_impact_sek: i64",
                  budget.budget_impact_summary AS "budget_impact_summary: String",
                  lead.affected_groups_json AS "affected_groups_json: serde_json::Value",
                  (SELECT d.committee_code FROM chain_documents cd
                   JOIN documents d ON d.id = cd.document_id
                   WHERE cd.chain_id = c.id AND d.committee_code IS NOT NULL
                   ORDER BY d.published_date DESC, d.id DESC
                   LIMIT 1) AS "committee_code: String"
           FROM legislative_chains c
           LEFT JOIN departments dept ON dept.id = c.department_id
           LEFT JOIN ranked lead ON lead.chain_id = c.id AND lead.rn = 1
           LEFT JOIN ranked force ON force.chain_id = c.id AND force.force_rn = 1
           LEFT JOIN ranked budget ON budget.chain_id = c.id AND budget.budget_rn = 1
           ORDER BY (lead.chain_id IS NOT NULL) DESC, c.latest_date DESC, c.id DESC
           LIMIT $2"#,
        pv,
        limit,
    )
    .fetch_all(db)
    .await
}

pub struct RecentEventRow {
    pub id: Uuid,
    pub title: String,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub published_date: NaiveDate,
    pub source_url: String,
    pub department_code: Option<String>,
    pub department_name: Option<String>,
    pub chain_slug: Option<String>,
    pub headline: Option<String>,
}

/// Newest legislative documents (questions excluded) for the "Senaste händelserna" feed.
pub async fn list_recent_events(db: &SqlitePool, limit: i64) -> sqlx::Result<Vec<RecentEventRow>> {
    let pv = CURRENT_PROMPT_VERSION;
    sqlx::query_as!(
        RecentEventRow,
        r#"SELECT d.id, d.title, d.doc_type, d.canonical_code, d.published_date, d.source_url,
                  dept.code AS "department_code: String",
                  dept.name AS "department_name: String",
                  (SELECT c.slug FROM chain_documents cd
                   JOIN legislative_chains c ON c.id = cd.chain_id
                   WHERE cd.document_id = d.id
                   LIMIT 1) AS "chain_slug: String",
                  (SELECT e.headline FROM document_enrichments e
                   WHERE e.document_id = d.id
                   ORDER BY (e.prompt_version = $1) DESC, e.created_at DESC
                   LIMIT 1) AS "headline: String"
           FROM documents d
           LEFT JOIN departments dept ON dept.id = d.department_id
           WHERE d.doc_type NOT IN ('fr', 'ip')
           ORDER BY d.published_date DESC, d.id DESC
           LIMIT $2"#,
        pv,
        limit,
    )
    .fetch_all(db)
    .await
}

pub struct StatusCountsRow {
    pub departments: i64,
    pub active_ministers: i64,
    pub active_state_secretaries: i64,
    pub agencies: i64,
    pub documents: i64,
    pub chains: i64,
    pub enrichments: i64,
    pub enrichable_documents: i64,
    pub riksdagen_docs: i64,
    pub g0v_docs: i64,
}

pub async fn fetch_status_counts(db: &SqlitePool) -> sqlx::Result<StatusCountsRow> {
    let pv = CURRENT_PROMPT_VERSION;
    sqlx::query_as!(
        StatusCountsRow,
        r#"SELECT
             (SELECT count(*) FROM departments WHERE is_active = true) AS "departments!: i64",
             (SELECT count(*) FROM tenures WHERE is_current = true AND role_kind IN ('prime_minister', 'minister')) AS "active_ministers!: i64",
             (SELECT count(*) FROM tenures WHERE is_current = true AND role_kind = 'state_secretary') AS "active_state_secretaries!: i64",
             (SELECT count(*) FROM agencies) AS "agencies!: i64",
             (SELECT count(*) FROM documents) AS "documents!: i64",
             (SELECT count(*) FROM legislative_chains) AS "chains!: i64",
             (SELECT count(*) FROM document_enrichments WHERE prompt_version = $1) AS "enrichments!: i64",
             (SELECT count(*) FROM documents WHERE doc_type IN ('prop', 'bet', 'lagradsremiss', 'remiss', 'sou', 'dir', 'sfs')) AS "enrichable_documents!: i64",
             (SELECT count(*) FROM documents WHERE source_system = 'riksdagen') AS "riksdagen_docs!: i64",
             (SELECT count(*) FROM documents WHERE source_system IN ('g0v', 'regeringen')) AS "g0v_docs!: i64""#,
        pv,
    )
    .fetch_one(db)
    .await
}

pub struct QuestionRow {
    pub document_id: Uuid,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub published_date: NaiveDate,
    pub submitted_date: Option<NaiveDate>,
    pub answered_date: Option<NaiveDate>,
    pub source_url: String,
    pub addressed_minister_name: Option<String>,
    pub addressed_minister_slug: Option<String>,
}

pub async fn list_questions_for_person(
    db: &SqlitePool,
    person_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<QuestionRow>> {
    sqlx::query_as!(
        QuestionRow,
        r#"SELECT d.id AS document_id, d.doc_type, d.canonical_code, d.title,
                  d.published_date, d.submitted_date, d.answered_date, d.source_url,
                  p.full_name AS "addressed_minister_name: String",
                  p.slug AS "addressed_minister_slug: String"
           FROM documents d
           LEFT JOIN people p ON p.id = d.addressed_person_id
           WHERE d.addressed_person_id = $1 AND d.doc_type IN ('fr', 'ip')
           ORDER BY (d.answered_date IS NULL) DESC, COALESCE(d.submitted_date, d.published_date) DESC, d.id DESC
           LIMIT $2"#,
        person_id,
        limit,
    )
    .fetch_all(db)
    .await
}

pub async fn list_questions_for_department(
    db: &SqlitePool,
    department_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<QuestionRow>> {
    sqlx::query_as!(
        QuestionRow,
        r#"SELECT d.id AS document_id, d.doc_type, d.canonical_code, d.title,
                  d.published_date, d.submitted_date, d.answered_date, d.source_url,
                  p.full_name AS "addressed_minister_name: String",
                  p.slug AS "addressed_minister_slug: String"
           FROM documents d
           LEFT JOIN people p ON p.id = d.addressed_person_id
           WHERE d.department_id = $1 AND d.doc_type IN ('fr', 'ip')
           ORDER BY COALESCE(d.submitted_date, d.published_date) DESC, d.id DESC
           LIMIT $2"#,
        department_id,
        limit,
    )
    .fetch_all(db)
    .await
}

pub async fn get_department_by_slug(
    db: &SqlitePool,
    slug: &str,
) -> sqlx::Result<Option<Department>> {
    sqlx::query_as!(
        Department,
        "SELECT * FROM departments WHERE slug = $1",
        slug,
    )
    .fetch_optional(db)
    .await
}

pub async fn list_agencies_for_department(
    db: &SqlitePool,
    department_id: Uuid,
) -> sqlx::Result<Vec<Agency>> {
    sqlx::query_as!(
        Agency,
        "SELECT * FROM agencies WHERE department_id = $1 ORDER BY name ASC",
        department_id,
    )
    .fetch_all(db)
    .await
}

pub struct AgencyWithDeptRow {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub short_name: Option<String>,
    pub source_url: String,
    pub department_slug: Option<String>,
    pub department_name: Option<String>,
}

pub async fn list_agencies_with_department(
    db: &SqlitePool,
) -> sqlx::Result<Vec<AgencyWithDeptRow>> {
    sqlx::query_as!(
        AgencyWithDeptRow,
        r#"SELECT a.id, a.slug, a.name, a.short_name, a.source_url,
                  d.slug AS "department_slug: String",
                  d.name AS "department_name: String"
           FROM agencies a
           LEFT JOIN departments d ON d.id = a.department_id
           ORDER BY length(a.name) DESC"#
    )
    .fetch_all(db)
    .await
}
