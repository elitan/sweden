//! All SQL for the sync feature. Uses compile-time-checked `sqlx` macros and
//! `northstack::db::begin` for write transactions.

use chrono::NaiveDate;
use sqlx::{SqliteExecutor, SqlitePool};
use uuid::Uuid;

use crate::db::{
    AiBatch, AiBatchItem, AiBatchItemStatus, AiBatchStatus, ChainDocumentLinkSource,
    ChainDocumentStage, DocumentDocType, DocumentEnrichmentFrictionRating, DocumentEnrichmentTopic,
    DocumentOutcome, DocumentSourceSystem, LegislativeChainCurrentStage,
    LegislativeChainFrictionRating, SyncRun, SyncRunMode, SyncRunStatus, SyncRunTrigger,
    TenureRoleKind,
};
use crate::features::sync::chain_linker::LinkableDocument;

pub async fn start_sync_run<'e>(
    db: impl SqliteExecutor<'e>,
    mode: SyncRunMode,
    trigger: SyncRunTrigger,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let empty_summary = serde_json::json!({});
    sqlx::query!(
        "INSERT INTO sync_runs (id, mode, trigger, status, source_summary)
         VALUES ($1, $2, $3, 'running', $4)",
        id,
        mode,
        trigger,
        empty_summary,
    )
    .execute(db)
    .await?;
    Ok(id)
}

pub struct FinishSyncRunParams {
    pub id: Uuid,
    pub status: SyncRunStatus,
    pub departments_upserted: i64,
    pub people_upserted: i64,
    pub tenures_upserted: i64,
    pub agencies_upserted: i64,
    pub documents_inserted: i64,
    pub documents_updated: i64,
    pub chains_upserted: i64,
    pub enrichments_created: i64,
    pub enrichment_errors: i64,
    pub source_summary: serde_json::Value,
    pub error_message: Option<String>,
}

pub async fn finish_sync_run<'e>(
    db: impl SqliteExecutor<'e>,
    p: FinishSyncRunParams,
) -> sqlx::Result<SyncRun> {
    sqlx::query_as!(
        SyncRun,
        "UPDATE sync_runs
         SET status = $2,
             finished_at = strftime('%Y-%m-%dT%H:%M:%f+00:00'),
             departments_upserted = $3,
             people_upserted = $4,
             tenures_upserted = $5,
             agencies_upserted = $6,
             documents_inserted = $7,
             documents_updated = $8,
             chains_upserted = $9,
             enrichments_created = $10,
             enrichment_errors = $11,
             source_summary = $12,
             error_message = $13
         WHERE id = $1
         RETURNING id, mode, trigger, status, started_at, finished_at,
                   departments_upserted, people_upserted, tenures_upserted,
                   agencies_upserted, documents_inserted, documents_updated,
                   chains_upserted, enrichments_created, enrichment_errors,
                   source_summary, error_message",
        p.id,
        p.status,
        p.departments_upserted,
        p.people_upserted,
        p.tenures_upserted,
        p.agencies_upserted,
        p.documents_inserted,
        p.documents_updated,
        p.chains_upserted,
        p.enrichments_created,
        p.enrichment_errors,
        p.source_summary,
        p.error_message,
    )
    .fetch_one(db)
    .await
}

pub async fn list_sync_runs(db: &SqlitePool, limit: i64) -> sqlx::Result<Vec<SyncRun>> {
    sqlx::query_as!(
        SyncRun,
        "SELECT id, mode, trigger, status, started_at, finished_at,
                departments_upserted, people_upserted, tenures_upserted,
                agencies_upserted, documents_inserted, documents_updated,
                chains_upserted, enrichments_created, enrichment_errors,
                source_summary, error_message
         FROM sync_runs
         ORDER BY started_at DESC, id DESC
         LIMIT $1",
        limit,
    )
    .fetch_all(db)
    .await
}

pub async fn upsert_department<'e>(
    db: impl SqliteExecutor<'e>,
    code: &str,
    slug: &str,
    name: &str,
    is_prime_ministers_office: bool,
    is_active: bool,
    source_url: Option<&str>,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let row = sqlx::query!(
        "INSERT INTO departments (id, code, slug, name, is_prime_ministers_office, is_active, source_url)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT(code) DO UPDATE SET
             slug = excluded.slug,
             name = excluded.name,
             is_prime_ministers_office = excluded.is_prime_ministers_office,
             is_active = excluded.is_active,
             source_url = COALESCE(excluded.source_url, departments.source_url),
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         RETURNING id",
        id,
        code,
        slug,
        name,
        is_prime_ministers_office,
        is_active,
        source_url,
    )
    .fetch_one(db)
    .await?;
    Ok(row.id)
}

pub async fn find_person_by_external_id<'e>(
    db: impl SqliteExecutor<'e>,
    external_id: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!("SELECT id FROM people WHERE external_id = $1", external_id,)
        .fetch_optional(db)
        .await
}

pub async fn find_person_by_slug<'e>(
    db: impl SqliteExecutor<'e>,
    slug: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!("SELECT id FROM people WHERE slug = $1", slug)
        .fetch_optional(db)
        .await
}

pub async fn get_person_slug<'e>(db: impl SqliteExecutor<'e>, id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar!("SELECT slug FROM people WHERE id = $1", id)
        .fetch_one(db)
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_person<'e>(
    db: impl SqliteExecutor<'e>,
    external_id: &str,
    intressent_id: Option<&str>,
    slug: &str,
    full_name: &str,
    first_name: &str,
    last_name: &str,
    party: Option<&str>,
    portrait_url: Option<&str>,
    source_url: Option<&str>,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let row = sqlx::query!(
        "INSERT INTO people (id, external_id, intressent_id, slug, full_name, first_name, last_name, party, portrait_url, source_url)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT(external_id) DO UPDATE SET
             intressent_id = COALESCE(excluded.intressent_id, people.intressent_id),
             full_name = excluded.full_name,
             first_name = excluded.first_name,
             last_name = excluded.last_name,
             party = COALESCE(excluded.party, people.party),
             portrait_url = COALESCE(excluded.portrait_url, people.portrait_url),
             source_url = COALESCE(excluded.source_url, people.source_url),
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         RETURNING id",
        id,
        external_id,
        intressent_id,
        slug,
        full_name,
        first_name,
        last_name,
        party,
        portrait_url,
        source_url,
    )
    .fetch_one(db)
    .await?;
    Ok(row.id)
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_tenure<'e>(
    db: impl SqliteExecutor<'e>,
    person_id: Uuid,
    department_id: Uuid,
    reports_to_person_id: Option<Uuid>,
    role_title: &str,
    role_kind: TenureRoleKind,
    valid_from: NaiveDate,
    valid_to: Option<NaiveDate>,
    is_current: bool,
    source_system: &str,
    source_url: Option<&str>,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let row = sqlx::query!(
        "INSERT INTO tenures (id, person_id, department_id, reports_to_person_id, role_title, role_kind, valid_from, valid_to, is_current, source_system, source_url)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
         ON CONFLICT(person_id, department_id, role_title, valid_from) DO UPDATE SET
             reports_to_person_id = COALESCE(excluded.reports_to_person_id, tenures.reports_to_person_id),
             role_kind = excluded.role_kind,
             valid_to = excluded.valid_to,
             is_current = excluded.is_current,
             source_system = excluded.source_system,
             source_url = COALESCE(excluded.source_url, tenures.source_url),
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         RETURNING id",
        id,
        person_id,
        department_id,
        reports_to_person_id,
        role_title,
        role_kind,
        valid_from,
        valid_to,
        is_current,
        source_system,
        source_url,
    )
    .fetch_one(db)
    .await?;
    Ok(row.id)
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_agency<'e>(
    db: impl SqliteExecutor<'e>,
    department_id: Uuid,
    slug: &str,
    name: &str,
    short_name: Option<&str>,
    org_number: Option<&str>,
    category: &str,
    source_name: &str,
    source_url: &str,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let row = sqlx::query!(
        "INSERT INTO agencies (id, department_id, slug, name, short_name, org_number, category, source_name, source_url)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
         ON CONFLICT(slug) DO UPDATE SET
             department_id = excluded.department_id,
             name = excluded.name,
             short_name = excluded.short_name,
             org_number = excluded.org_number,
             category = excluded.category,
             source_name = excluded.source_name,
             source_url = excluded.source_url,
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         RETURNING id",
        id,
        department_id,
        slug,
        name,
        short_name,
        org_number,
        category,
        source_name,
        source_url,
    )
    .fetch_one(db)
    .await?;
    Ok(row.id)
}

pub async fn find_document_by_external_id<'e>(
    db: impl SqliteExecutor<'e>,
    external_id: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT id FROM documents WHERE external_id = $1",
        external_id,
    )
    .fetch_optional(db)
    .await
}

pub struct UpsertDocumentParams<'a> {
    pub external_id: &'a str,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<&'a str>,
    pub parliament_session: Option<&'a str>,
    pub designation: Option<&'a str>,
    pub title: &'a str,
    pub department_id: Option<Uuid>,
    pub addressed_person_id: Option<Uuid>,
    pub committee_code: Option<&'a str>,
    pub published_date: NaiveDate,
    pub submitted_date: Option<NaiveDate>,
    pub answered_date: Option<NaiveDate>,
    pub decided_date: Option<NaiveDate>,
    pub status_text: Option<&'a str>,
    pub outcome: Option<DocumentOutcome>,
    pub source_system: DocumentSourceSystem,
    pub source_url: &'a str,
    pub summary_excerpt: Option<&'a str>,
    pub party_votes_json: Option<&'a serde_json::Value>,
    pub motions_json: Option<&'a serde_json::Value>,
}

pub async fn upsert_document<'e>(
    db: impl SqliteExecutor<'e>,
    p: UpsertDocumentParams<'_>,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let row = sqlx::query!(
        "INSERT INTO documents (
             id, external_id, doc_type, canonical_code, parliament_session, designation,
             title, department_id, addressed_person_id, committee_code,
             published_date, submitted_date, answered_date, decided_date,
             status_text, outcome, source_system, source_url, summary_excerpt,
             party_votes_json, motions_json
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21)
         ON CONFLICT(external_id) DO UPDATE SET
             doc_type = excluded.doc_type,
             canonical_code = COALESCE(excluded.canonical_code, documents.canonical_code),
             parliament_session = COALESCE(excluded.parliament_session, documents.parliament_session),
             designation = COALESCE(excluded.designation, documents.designation),
             title = excluded.title,
             department_id = COALESCE(excluded.department_id, documents.department_id),
             addressed_person_id = COALESCE(excluded.addressed_person_id, documents.addressed_person_id),
             committee_code = COALESCE(excluded.committee_code, documents.committee_code),
             published_date = excluded.published_date,
             submitted_date = COALESCE(excluded.submitted_date, documents.submitted_date),
             answered_date = COALESCE(excluded.answered_date, documents.answered_date),
             decided_date = COALESCE(excluded.decided_date, documents.decided_date),
             status_text = COALESCE(excluded.status_text, documents.status_text),
             outcome = COALESCE(excluded.outcome, documents.outcome),
             source_url = excluded.source_url,
             summary_excerpt = COALESCE(excluded.summary_excerpt, documents.summary_excerpt),
             party_votes_json = COALESCE(excluded.party_votes_json, documents.party_votes_json),
             motions_json = COALESCE(excluded.motions_json, documents.motions_json),
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         RETURNING id",
        id,
        p.external_id,
        p.doc_type,
        p.canonical_code,
        p.parliament_session,
        p.designation,
        p.title,
        p.department_id,
        p.addressed_person_id,
        p.committee_code,
        p.published_date,
        p.submitted_date,
        p.answered_date,
        p.decided_date,
        p.status_text,
        p.outcome,
        p.source_system,
        p.source_url,
        p.summary_excerpt,
        p.party_votes_json,
        p.motions_json,
    )
    .fetch_one(db)
    .await?;
    Ok(row.id)
}

/// Resolve a person's department on a specific date via temporal tenures (Invariant 2).
/// Falls back to the person's closest prior/latest ministerial tenure if the document date
/// falls right across a cabinet transition boundary.
pub async fn resolve_person_department_on_date<'e>(
    db: impl SqliteExecutor<'e>,
    person_id: Uuid,
    date: NaiveDate,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar!(
        "SELECT department_id
         FROM tenures
         WHERE person_id = $1
           AND role_kind IN ('prime_minister', 'minister')
         ORDER BY
           CASE
             WHEN valid_from <= $2 AND (valid_to IS NULL OR valid_to >= $2) THEN 0
             ELSE 1
           END ASC,
           valid_from DESC,
           id DESC
         LIMIT 1",
        person_id,
        date,
    )
    .fetch_optional(db)
    .await
}

pub async fn update_document_department<'e>(
    db: impl SqliteExecutor<'e>,
    doc_id: Uuid,
    department_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE documents
         SET department_id = $2,
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         WHERE id = $1",
        doc_id,
        department_id,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub struct MissingDeptDoc {
    pub id: Uuid,
    pub addressed_person_id: Option<Uuid>,
    pub published_date: NaiveDate,
}

pub async fn list_documents_missing_department(
    db: &SqlitePool,
) -> sqlx::Result<Vec<MissingDeptDoc>> {
    sqlx::query_as!(
        MissingDeptDoc,
        "SELECT id, addressed_person_id, published_date
         FROM documents
         WHERE department_id IS NULL
           AND addressed_person_id IS NOT NULL"
    )
    .fetch_all(db)
    .await
}

pub async fn load_person_lookups(
    db: &SqlitePool,
) -> sqlx::Result<Vec<(Uuid, Option<String>, String)>> {
    let rows = sqlx::query!("SELECT id, intressent_id, full_name FROM people")
        .fetch_all(db)
        .await?;
    Ok(rows
        .into_iter()
        .map(|r| (r.id, r.intressent_id, r.full_name))
        .collect())
}

pub async fn list_linkable_documents(db: &SqlitePool) -> sqlx::Result<Vec<LinkableDocument>> {
    let rows = sqlx::query!(
        "SELECT id, external_id, doc_type, canonical_code, title, department_id,
                published_date, decided_date, outcome, source_url, summary_excerpt
         FROM documents
         WHERE doc_type NOT IN ('ip', 'fr')
         ORDER BY published_date DESC, id DESC"
    )
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| LinkableDocument {
            id: r.id,
            external_id: r.external_id,
            doc_type: r.doc_type,
            canonical_code: r.canonical_code,
            title: r.title,
            department_id: r.department_id,
            published_date: r.published_date,
            decided_date: r.decided_date,
            outcome: r.outcome,
            source_url: r.source_url,
            summary_excerpt: r.summary_excerpt,
        })
        .collect())
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_legislative_chain<'e>(
    db: impl SqliteExecutor<'e>,
    chain_key: &str,
    slug: &str,
    title: &str,
    department_id: Option<Uuid>,
    current_stage: LegislativeChainCurrentStage,
    started_date: NaiveDate,
    latest_date: NaiveDate,
    decided_date: Option<NaiveDate>,
    friction_rating: Option<LegislativeChainFrictionRating>,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let row = sqlx::query!(
        "INSERT INTO legislative_chains (
             id, chain_key, slug, title, department_id, current_stage,
             started_date, latest_date, decided_date, friction_rating
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT(chain_key) DO UPDATE SET
             title = excluded.title,
             department_id = COALESCE(excluded.department_id, legislative_chains.department_id),
             current_stage = excluded.current_stage,
             started_date = excluded.started_date,
             latest_date = excluded.latest_date,
             decided_date = COALESCE(excluded.decided_date, legislative_chains.decided_date),
             friction_rating = COALESCE(excluded.friction_rating, legislative_chains.friction_rating),
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         RETURNING id",
        id,
        chain_key,
        slug,
        title,
        department_id,
        current_stage,
        started_date,
        latest_date,
        decided_date,
        friction_rating,
    )
    .fetch_one(db)
    .await?;
    Ok(row.id)
}

pub async fn upsert_chain_document<'e>(
    db: impl SqliteExecutor<'e>,
    chain_id: Uuid,
    document_id: Uuid,
    stage: ChainDocumentStage,
    link_source: ChainDocumentLinkSource,
    matched_citation: Option<&str>,
) -> sqlx::Result<()> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO chain_documents (id, chain_id, document_id, stage, link_source, matched_citation)
         VALUES ($1, $2, $3, $4, $5, $6)
         ON CONFLICT(chain_id, document_id) DO UPDATE SET
             stage = excluded.stage,
             link_source = excluded.link_source,
             matched_citation = COALESCE(excluded.matched_citation, chain_documents.matched_citation)",
        id,
        chain_id,
        document_id,
        stage,
        link_source,
        matched_citation,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn list_all_chain_ids_and_keys<'e>(
    db: impl SqliteExecutor<'e>,
) -> sqlx::Result<Vec<(Uuid, String)>> {
    let rows = sqlx::query!("SELECT id, chain_key FROM legislative_chains")
        .fetch_all(db)
        .await?;
    Ok(rows.into_iter().map(|r| (r.id, r.chain_key)).collect())
}

pub async fn delete_chain_by_id<'e>(db: impl SqliteExecutor<'e>, id: Uuid) -> sqlx::Result<()> {
    sqlx::query!("DELETE FROM legislative_chains WHERE id = $1", id)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn delete_stale_chain_membership<'e>(
    db: impl SqliteExecutor<'e>,
    document_id: Uuid,
    keep_chain_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query!(
        "DELETE FROM chain_documents WHERE document_id = $1 AND chain_id != $2",
        document_id,
        keep_chain_id,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Candidate document lacking AI enrichment for the target `prompt_version`.
pub struct UnenrichedDocument {
    pub id: Uuid,
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub status_text: Option<String>,
    pub summary_excerpt: Option<String>,
    pub external_id: String,
    pub source_system: DocumentSourceSystem,
    pub source_url: String,
}

pub async fn list_unenriched_in_top_window(
    db: &SqlitePool,
    prompt_version: &str,
    window_limit: i64,
) -> sqlx::Result<Vec<UnenrichedDocument>> {
    sqlx::query_as!(
        UnenrichedDocument,
        "WITH top_docs AS (
           SELECT d.id, d.doc_type, d.canonical_code, d.title, d.status_text, d.summary_excerpt,
                  d.external_id, d.source_system, d.source_url
           FROM documents d
           WHERE d.doc_type IN ('prop', 'bet', 'lagradsremiss', 'remiss', 'sou', 'dir', 'sfs')
           ORDER BY
             CASE WHEN d.external_id LIKE '%031d%' THEN 1 ELSE 0 END ASC,
             CASE
               WHEN EXISTS (
                 SELECT 1 FROM chain_documents cd
                 WHERE cd.document_id = d.id
                   AND (SELECT count(*) FROM chain_documents cd2 WHERE cd2.chain_id = cd.chain_id) >= 2
               ) THEN 0
               ELSE 1
             END ASC,
             CASE d.doc_type
               WHEN 'bet' THEN 1
               WHEN 'prop' THEN 2
               WHEN 'lagradsremiss' THEN 3
               WHEN 'remiss' THEN 4
               WHEN 'sou' THEN 5
               WHEN 'dir' THEN 6
               ELSE 7
             END ASC,
             d.published_date DESC,
             d.id DESC
           LIMIT $2
         )
         SELECT t.id, t.doc_type, t.canonical_code, t.title, t.status_text, t.summary_excerpt,
                t.external_id, t.source_system, t.source_url
         FROM top_docs t
         LEFT JOIN document_enrichments e
           ON e.document_id = t.id AND e.prompt_version = $1
         WHERE e.id IS NULL
           AND NOT EXISTS (
             SELECT 1
             FROM ai_batch_items bi
             JOIN ai_batches b ON b.id = bi.batch_id
             WHERE bi.document_id = t.id
               AND b.prompt_version = $1
               AND b.status IN ('submitted', 'in_progress', 'finalizing')
           )",
        prompt_version,
        window_limit,
    )
    .fetch_all(db)
    .await
}

pub async fn list_unenriched_documents(
    db: &SqlitePool,
    prompt_version: &str,
    limit: i64,
) -> sqlx::Result<Vec<UnenrichedDocument>> {
    sqlx::query_as!(
        UnenrichedDocument,
        "SELECT d.id, d.doc_type, d.canonical_code, d.title, d.status_text, d.summary_excerpt,
                  d.external_id, d.source_system, d.source_url
         FROM documents d
         LEFT JOIN document_enrichments e
           ON e.document_id = d.id AND e.prompt_version = $1
         WHERE e.id IS NULL
           AND d.doc_type IN ('prop', 'bet', 'lagradsremiss', 'remiss', 'sou', 'dir', 'sfs')
           AND NOT EXISTS (
             SELECT 1
             FROM ai_batch_items bi
             JOIN ai_batches b ON b.id = bi.batch_id
             WHERE bi.document_id = d.id
               AND b.prompt_version = $1
               AND b.status IN ('submitted', 'in_progress', 'finalizing')
           )
         ORDER BY
           CASE d.doc_type
             WHEN 'prop' THEN 1
             WHEN 'bet' THEN 2
             WHEN 'lagradsremiss' THEN 3
             WHEN 'remiss' THEN 4
             WHEN 'sou' THEN 5
             WHEN 'dir' THEN 6
             ELSE 7
           END ASC,
           d.published_date DESC,
           d.id DESC
         LIMIT $2",
        prompt_version,
        limit,
    )
    .fetch_all(db)
    .await
}

pub async fn insert_ai_batch<'e>(
    db: impl SqliteExecutor<'e>,
    provider: &str,
    external_batch_id: &str,
    model: &str,
    prompt_version: &str,
    status: AiBatchStatus,
    request_count: i64,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let row = sqlx::query!(
        "INSERT INTO ai_batches (id, provider, external_batch_id, model, prompt_version, status, request_count)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         RETURNING id",
        id,
        provider,
        external_batch_id,
        model,
        prompt_version,
        status,
        request_count,
    )
    .fetch_one(db)
    .await?;
    Ok(row.id)
}

pub async fn insert_ai_batch_item<'e>(
    db: impl SqliteExecutor<'e>,
    batch_id: Uuid,
    document_id: Uuid,
    custom_id: &str,
) -> sqlx::Result<()> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO ai_batch_items (id, batch_id, document_id, custom_id)
         VALUES ($1, $2, $3, $4)
         ON CONFLICT(batch_id, document_id) DO NOTHING",
        id,
        batch_id,
        document_id,
        custom_id,
    )
    .execute(db)
    .await?;
    Ok(())
}

pub async fn list_active_ai_batches(db: &SqlitePool) -> sqlx::Result<Vec<AiBatch>> {
    sqlx::query_as!(
        AiBatch,
        "SELECT id, provider, external_batch_id, model, prompt_version, status,
                request_count, completed_count, failed_count, applied_count,
                actual_cost_usd, error_message, created_at, finished_at, updated_at
         FROM ai_batches
         WHERE status IN ('submitted', 'in_progress', 'finalizing')
         ORDER BY created_at ASC, id ASC"
    )
    .fetch_all(db)
    .await
}

pub async fn list_recent_ai_batches(db: &SqlitePool, limit: i64) -> sqlx::Result<Vec<AiBatch>> {
    sqlx::query_as!(
        AiBatch,
        "SELECT id, provider, external_batch_id, model, prompt_version, status,
                request_count, completed_count, failed_count, applied_count,
                actual_cost_usd, error_message, created_at, finished_at, updated_at
         FROM ai_batches
         ORDER BY created_at DESC, id DESC
         LIMIT $1",
        limit,
    )
    .fetch_all(db)
    .await
}

pub async fn list_ai_batch_items(
    db: &SqlitePool,
    batch_id: Uuid,
) -> sqlx::Result<Vec<AiBatchItem>> {
    sqlx::query_as!(
        AiBatchItem,
        "SELECT id, batch_id, document_id, custom_id, status, error_message, created_at
         FROM ai_batch_items
         WHERE batch_id = $1
         ORDER BY id ASC",
        batch_id,
    )
    .fetch_all(db)
    .await
}

pub async fn update_ai_batch_item_status<'e>(
    db: impl SqliteExecutor<'e>,
    item_id: Uuid,
    status: AiBatchItemStatus,
    error_message: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE ai_batch_items
         SET status = $2, error_message = $3
         WHERE id = $1",
        item_id,
        status,
        error_message,
    )
    .execute(db)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn update_ai_batch_status<'e>(
    db: impl SqliteExecutor<'e>,
    batch_id: Uuid,
    status: AiBatchStatus,
    completed_count: i64,
    failed_count: i64,
    applied_count: i64,
    actual_cost_usd: Option<f64>,
    error_message: Option<&str>,
    mark_finished: bool,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE ai_batches
         SET status = $2,
             completed_count = $3,
             failed_count = $4,
             applied_count = $5,
             actual_cost_usd = COALESCE($6, actual_cost_usd),
             error_message = COALESCE($7, error_message),
             finished_at = CASE WHEN $8 THEN COALESCE(finished_at, strftime('%Y-%m-%dT%H:%M:%f+00:00')) ELSE finished_at END,
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         WHERE id = $1",
        batch_id,
        status,
        completed_count,
        failed_count,
        applied_count,
        actual_cost_usd,
        error_message,
        mark_finished,
    )
    .execute(db)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_document_enrichment<'e>(
    db: impl SqliteExecutor<'e>,
    document_id: Uuid,
    prompt_version: &str,
    model: &str,
    headline: &str,
    summary: &str,
    impacts_json: &serde_json::Value,
    friction_rating: Option<DocumentEnrichmentFrictionRating>,
    friction_rationale: Option<&str>,
    explainer_json: Option<&serde_json::Value>,
    topic: Option<DocumentEnrichmentTopic>,
    in_force_date: Option<NaiveDate>,
    budget_impact_sek: Option<i64>,
    budget_impact_summary: Option<&str>,
    affected_groups_json: Option<&serde_json::Value>,
    review_remarks_json: Option<&serde_json::Value>,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query!(
        "INSERT INTO document_enrichments (
             id, document_id, prompt_version, model, headline, summary,
             impacts_json, friction_rating, friction_rationale, explainer_json,
             topic, in_force_date, budget_impact_sek, budget_impact_summary,
             affected_groups_json, review_remarks_json
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
         ON CONFLICT(document_id, prompt_version) DO UPDATE SET
             model = excluded.model,
             headline = excluded.headline,
             summary = excluded.summary,
             impacts_json = excluded.impacts_json,
             friction_rating = excluded.friction_rating,
             friction_rationale = excluded.friction_rationale,
             explainer_json = excluded.explainer_json,
             topic = excluded.topic,
             in_force_date = excluded.in_force_date,
             budget_impact_sek = excluded.budget_impact_sek,
             budget_impact_summary = excluded.budget_impact_summary,
             affected_groups_json = excluded.affected_groups_json,
             review_remarks_json = excluded.review_remarks_json",
        id,
        document_id,
        prompt_version,
        model,
        headline,
        summary,
        impacts_json,
        friction_rating,
        friction_rationale,
        explainer_json,
        topic,
        in_force_date,
        budget_impact_sek,
        budget_impact_summary,
        affected_groups_json,
        review_remarks_json,
    )
    .execute(db)
    .await?;
    Ok(id)
}

/// Propagate AI friction rating onto any legislative chain containing this document when the chain
/// doesn't yet have a stricter deterministic friction rating.
pub async fn update_chain_friction_from_enrichment<'e>(
    db: impl SqliteExecutor<'e>,
    document_id: Uuid,
    rating: LegislativeChainFrictionRating,
) -> sqlx::Result<()> {
    sqlx::query!(
        "UPDATE legislative_chains
         SET friction_rating = COALESCE(friction_rating, $2),
             updated_at = strftime('%Y-%m-%dT%H:%M:%f+00:00')
         WHERE id IN (SELECT chain_id FROM chain_documents WHERE document_id = $1)",
        document_id,
        rating,
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Table counts used by tests and status reporting.
pub struct TableCounts {
    pub departments: i64,
    pub people: i64,
    pub tenures: i64,
    pub agencies: i64,
    pub documents: i64,
    pub chains: i64,
    pub chain_documents: i64,
    pub enrichments: i64,
}

pub async fn table_counts(db: &SqlitePool) -> sqlx::Result<TableCounts> {
    let row = sqlx::query!(
        r#"SELECT
            (SELECT count(*) FROM departments) AS "departments!: i64",
            (SELECT count(*) FROM people) AS "people!: i64",
            (SELECT count(*) FROM tenures) AS "tenures!: i64",
            (SELECT count(*) FROM agencies) AS "agencies!: i64",
            (SELECT count(*) FROM documents) AS "documents!: i64",
            (SELECT count(*) FROM legislative_chains) AS "chains!: i64",
            (SELECT count(*) FROM chain_documents) AS "chain_documents!: i64",
            (SELECT count(*) FROM document_enrichments) AS "enrichments!: i64""#
    )
    .fetch_one(db)
    .await?;
    Ok(TableCounts {
        departments: row.departments,
        people: row.people,
        tenures: row.tenures,
        agencies: row.agencies,
        documents: row.documents,
        chains: row.chains,
        chain_documents: row.chain_documents,
        enrichments: row.enrichments,
    })
}
