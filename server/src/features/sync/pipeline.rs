//! Idempotent multi-tier data synchronization pipeline.
//!
//! Runs Tier 1 (`data.riksdagen.se`), Tier 2 (`g0v.se` + `regeringen.se` defensively),
//! Tier 3 (`AgencyAdapter`), temporal department attribution, legislative chain linking,
//! and optional Opper.ai structured enrichment.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use reqwest::Client;
use serde_json::json;
use sqlx::SqlitePool;
use tracing::{info, warn};
use uuid::Uuid;

use crate::db::{SyncRun, SyncRunMode, SyncRunStatus, SyncRunTrigger};
use crate::features::sync::adapters::agencies::{AgencyAdapter, SeedAgencyAdapter};
use crate::features::sync::adapters::{g0v, riksdagen};
use crate::features::sync::batch::{
    self, BatchEnrichmentClient, EnrichmentExecutionMode, OpperBatchClient,
};
use crate::features::sync::chain_linker;
use crate::features::sync::db::{self, FinishSyncRunParams, UpsertDocumentParams};
use crate::features::sync::enrichment::{
    self, CURRENT_PROMPT_VERSION, EnrichmentClient, OpperClient,
};
use crate::features::sync::slug::{KNOWN_DEPARTMENTS, slugify};

/// Determine `SyncRunMode` from the `SYNC_MODE` env var (defaults to `sample` for fast dev/test loops).
pub fn mode_from_env() -> SyncRunMode {
    match std::env::var("SYNC_MODE")
        .unwrap_or_else(|_| "sample".to_string())
        .trim()
        .to_lowercase()
        .as_str()
    {
        "full" => SyncRunMode::Full,
        _ => SyncRunMode::Sample,
    }
}

/// Run the full live sync pipeline using default adapters.
///
/// Automatically selects Opper.ai `/v3/batches` (~50% lower cost) when `OPPER_API_KEY` is set
/// (unless overridden with `OPPER_ENRICH_MODE=sync`), or synchronous calls when `OPENROUTER_API_KEY`
/// is configured.
pub async fn run_live_sync(
    pool: &SqlitePool,
    mode: SyncRunMode,
    trigger: SyncRunTrigger,
) -> anyhow::Result<SyncRun> {
    match batch::resolve_execution_mode() {
        EnrichmentExecutionMode::OpperBatch => {
            let batch_client = OpperBatchClient::from_env();
            let batch_ref: Option<&dyn BatchEnrichmentClient> = batch_client
                .as_ref()
                .map(|c| c as &dyn BatchEnrichmentClient);
            run_sync_with_adapters(pool, mode, trigger, &SeedAgencyAdapter, None, batch_ref).await
        }
        EnrichmentExecutionMode::Synchronous => {
            let sync_client = OpperClient::from_env();
            let sync_ref: Option<&dyn EnrichmentClient> =
                sync_client.as_ref().map(|c| c as &dyn EnrichmentClient);
            run_sync_with_adapters(pool, mode, trigger, &SeedAgencyAdapter, sync_ref, None).await
        }
        EnrichmentExecutionMode::Disabled => {
            run_sync_with_adapters(pool, mode, trigger, &SeedAgencyAdapter, None, None).await
        }
    }
}

/// Run the sync pipeline with injectable agency and synchronous AI enrichment adapters.
pub async fn run_sync_with_options(
    pool: &SqlitePool,
    mode: SyncRunMode,
    trigger: SyncRunTrigger,
    agency_adapter: &dyn AgencyAdapter,
    enrichment_client: Option<&dyn EnrichmentClient>,
) -> anyhow::Result<SyncRun> {
    run_sync_with_adapters(pool, mode, trigger, agency_adapter, enrichment_client, None).await
}

/// Run the sync pipeline with full injectable control over agency, sync AI, and batch AI adapters.
pub async fn run_sync_with_adapters(
    pool: &SqlitePool,
    mode: SyncRunMode,
    trigger: SyncRunTrigger,
    agency_adapter: &dyn AgencyAdapter,
    enrichment_client: Option<&dyn EnrichmentClient>,
    batch_client: Option<&dyn BatchEnrichmentClient>,
) -> anyhow::Result<SyncRun> {
    let run_id = {
        let mut tx = northstack::db::begin(pool).await?;
        let id = db::start_sync_run(&mut *tx, mode, trigger).await?;
        tx.commit().await?;
        id
    };

    let http = Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("regeringskollen/0.1 (+https://github.com/elitan/sweden)")
        .build()?;

    let mut had_partial_warning = false;
    let mut source_summary = serde_json::Map::new();

    // 1. Seed canonical departments
    let mut dept_ids: HashMap<String, Uuid> = HashMap::new();
    let departments_upserted: i64 = {
        let mut tx = northstack::db::begin(pool).await?;
        for dept in KNOWN_DEPARTMENTS {
            let id = db::upsert_department(
                &mut *tx,
                dept.code,
                dept.slug,
                dept.name,
                dept.is_prime_ministers_office,
                dept.is_active,
                Some(dept.source_url),
            )
            .await?;
            dept_ids.insert(dept.code.to_string(), id);
        }
        tx.commit().await?;
        KNOWN_DEPARTMENTS.len() as i64
    };

    // 2. Tier 1: Riksdagen (required)
    let tier1 = match riksdagen::fetch_tier1(&http, mode).await {
        Ok(payload) => {
            source_summary.insert(
                "riksdagen".to_string(),
                json!({
                    "status": "ok",
                    "people": payload.people.len(),
                    "tenures": payload.tenures.len(),
                    "documents": payload.documents.len(),
                    "edges": payload.edges.len(),
                }),
            );
            payload
        }
        Err(err) => {
            source_summary.insert(
                "riksdagen".to_string(),
                json!({ "status": "failed", "error": err.to_string() }),
            );
            let mut tx = northstack::db::begin(pool).await?;
            let failed = db::finish_sync_run(
                &mut *tx,
                FinishSyncRunParams {
                    id: run_id,
                    status: SyncRunStatus::Failed,
                    departments_upserted,
                    people_upserted: 0,
                    tenures_upserted: 0,
                    agencies_upserted: 0,
                    documents_inserted: 0,
                    documents_updated: 0,
                    chains_upserted: 0,
                    enrichments_created: 0,
                    enrichment_errors: 0,
                    source_summary: serde_json::Value::Object(source_summary),
                    error_message: Some(format!("Tier 1 Riksdagen sync failed: {err}")),
                },
            )
            .await?;
            tx.commit().await?;
            return Ok(failed);
        }
    };

    // 3. Tier 2: g0v.se + regeringen.se (defensive — failure degrades to partial, never aborts Tier 1)
    let tier2 = match g0v::fetch_tier2(&http, mode).await {
        Ok(payload) => {
            source_summary.insert(
                "g0v_regeringen".to_string(),
                json!({
                    "status": "ok",
                    "documents": payload.documents.len(),
                    "chain_groups": payload.chain_groups.len(),
                    "state_secretaries": payload.state_secretaries.len(),
                }),
            );
            Some(payload)
        }
        Err(err) => {
            warn!(error = %err, "Tier 2 adapter failed; continuing with Tier 1 data");
            had_partial_warning = true;
            source_summary.insert(
                "g0v_regeringen".to_string(),
                json!({ "status": "degraded", "error": err.to_string() }),
            );
            None
        }
    };

    // 4. Tier 3: Agencies (behind AgencyAdapter trait)
    let agency_records = match agency_adapter.load() {
        Ok(records) => {
            source_summary.insert(
                "agencies".to_string(),
                json!({
                    "status": "ok",
                    "adapter": agency_adapter.source_label(),
                    "count": records.len(),
                }),
            );
            records
        }
        Err(err) => {
            warn!(error = %err, "Tier 3 agency adapter failed");
            had_partial_warning = true;
            source_summary.insert(
                "agencies".to_string(),
                json!({ "status": "degraded", "error": err.to_string() }),
            );
            Vec::new()
        }
    };

    // 5. Persist people, tenures, and agencies in short write transaction
    let mut person_id_by_ext: HashMap<String, Uuid> = HashMap::new();
    let mut people_upserted: i64 = 0;
    let mut tenures_upserted: i64 = 0;
    let mut agencies_upserted: i64 = 0;

    {
        let mut tx = northstack::db::begin(pool).await?;

        for p in &tier1.people {
            let slug = resolve_unique_person_slug(&mut tx, &p.external_id, &p.full_name).await?;
            let pid = db::upsert_person(
                &mut *tx,
                &p.external_id,
                p.intressent_id.as_deref(),
                &slug,
                &p.full_name,
                &p.first_name,
                &p.last_name,
                p.party.as_deref(),
                p.portrait_url.as_deref(),
                p.source_url.as_deref(),
            )
            .await?;
            person_id_by_ext.insert(p.external_id.clone(), pid);
            people_upserted += 1;
        }

        for t in &tier1.tenures {
            let Some(&person_id) = person_id_by_ext.get(&t.person_external_id) else {
                continue;
            };
            let Some(&department_id) = dept_ids.get(&t.department_code) else {
                continue;
            };
            db::upsert_tenure(
                &mut *tx,
                person_id,
                department_id,
                None,
                &t.role_title,
                t.role_kind,
                t.valid_from,
                t.valid_to,
                t.is_current,
                &t.source_system,
                t.source_url.as_deref(),
            )
            .await?;
            tenures_upserted += 1;
        }

        // State secretaries from Tier 2 (reuse existing person if a former minister became a state secretary)
        if let Some(t2) = &tier2 {
            // Map lowercase full_name -> person_id for `reports_to_person_id` lookup
            let mut by_name: HashMap<String, Uuid> = HashMap::new();
            for p in &tier1.people {
                if let Some(&pid) = person_id_by_ext.get(&p.external_id) {
                    by_name.insert(p.full_name.to_lowercase(), pid);
                }
            }

            for (sp, st) in &t2.state_secretaries {
                let candidate_slug = slugify(&sp.full_name);
                let person_id = if let Some(existing) =
                    db::find_person_by_external_id(&mut *tx, &sp.external_id).await?
                {
                    existing
                } else if let Some(existing_by_slug) =
                    db::find_person_by_slug(&mut *tx, &candidate_slug).await?
                {
                    existing_by_slug
                } else {
                    let pid = db::upsert_person(
                        &mut *tx,
                        &sp.external_id,
                        None,
                        &candidate_slug,
                        &sp.full_name,
                        &sp.first_name,
                        &sp.last_name,
                        sp.party.as_deref(),
                        None,
                        sp.source_url.as_deref(),
                    )
                    .await?;
                    people_upserted += 1;
                    pid
                };

                if let Some(&department_id) = dept_ids.get(&st.department_code) {
                    let reports_to = st
                        .reports_to_name
                        .as_deref()
                        .and_then(|n| by_name.get(&n.to_lowercase()).copied());
                    db::upsert_tenure(
                        &mut *tx,
                        person_id,
                        department_id,
                        reports_to,
                        &st.role_title,
                        st.role_kind,
                        st.valid_from,
                        st.valid_to,
                        st.is_current,
                        &st.source_system,
                        st.source_url.as_deref(),
                    )
                    .await?;
                    tenures_upserted += 1;
                }
            }
        }

        for ag in &agency_records {
            let Some(&department_id) = dept_ids.get(&ag.department_code) else {
                continue;
            };
            db::upsert_agency(
                &mut *tx,
                department_id,
                &ag.slug,
                &ag.name,
                ag.short_name.as_deref(),
                ag.org_number.as_deref(),
                &ag.category,
                &ag.source_name,
                &ag.source_url,
            )
            .await?;
            agencies_upserted += 1;
        }

        tx.commit().await?;
    }

    // 6. Build person intressent_id lookup and merge Tier 1 + Tier 2 documents
    let person_lookups = db::load_person_lookups(pool).await?;
    let mut person_by_intressent: HashMap<String, Uuid> = HashMap::new();
    for (pid, int_id, _) in person_lookups {
        if let Some(iid) = int_id {
            person_by_intressent.insert(iid, pid);
        }
    }

    let mut all_docs = tier1.documents;
    let tier1_canonicals: HashSet<String> = all_docs
        .iter()
        .filter_map(|d| d.canonical_code.clone())
        .collect();

    if let Some(t2) = &tier2 {
        // Enrich Tier 1 docs (especially Riksdagen SOU/Dir missing `organ`) with Tier 2 dept + summary
        for doc in &mut all_docs {
            if let Some(code) = &doc.canonical_code
                && let Some((dept_code, t2_summary)) = t2.dept_overrides_by_canonical.get(code)
            {
                if doc.department_code.is_none() {
                    doc.department_code = Some(dept_code.clone());
                }
                if doc.summary_excerpt.is_none() {
                    doc.summary_excerpt = t2_summary.clone();
                }
            }
        }

        // Add Tier 2 docs that aren't already represented by canonical code in Tier 1
        for doc in &t2.documents {
            if let Some(code) = &doc.canonical_code
                && tier1_canonicals.contains(code)
            {
                continue;
            }
            all_docs.push(doc.clone());
        }
    }

    // 7. Upsert documents idempotently and count inserts vs updates
    let mut documents_inserted: i64 = 0;
    let mut documents_updated: i64 = 0;
    {
        let mut tx = northstack::db::begin(pool).await?;
        for doc in &all_docs {
            let existed = db::find_document_by_external_id(&mut *tx, &doc.external_id)
                .await?
                .is_some();
            let department_id = doc
                .department_code
                .as_deref()
                .and_then(|c| dept_ids.get(c).copied());
            let addressed_person_id = doc
                .addressed_intressent_id
                .as_deref()
                .and_then(|iid| person_by_intressent.get(iid).copied());

            db::upsert_document(
                &mut *tx,
                UpsertDocumentParams {
                    external_id: &doc.external_id,
                    doc_type: doc.doc_type,
                    canonical_code: doc.canonical_code.as_deref(),
                    parliament_session: doc.parliament_session.as_deref(),
                    designation: doc.designation.as_deref(),
                    title: &doc.title,
                    department_id,
                    addressed_person_id,
                    committee_code: doc.committee_code.as_deref(),
                    published_date: doc.published_date,
                    submitted_date: doc.submitted_date,
                    answered_date: doc.answered_date,
                    decided_date: doc.decided_date,
                    status_text: doc.status_text.as_deref(),
                    outcome: doc.outcome,
                    source_system: doc.source_system,
                    source_url: &doc.source_url,
                    summary_excerpt: doc.summary_excerpt.as_deref(),
                },
            )
            .await?;

            if existed {
                documents_updated += 1;
            } else {
                documents_inserted += 1;
            }
        }
        tx.commit().await?;
    }

    // 8. Resolve missing `department_id` on `fr`/`ip` via temporal tenure lookup (Invariant 2)
    let missing_dept_docs = db::list_documents_missing_department(pool).await?;
    if !missing_dept_docs.is_empty() {
        let mut tx = northstack::db::begin(pool).await?;
        for d in missing_dept_docs {
            if let Some(pid) = d.addressed_person_id
                && let Some(dept_id) =
                    db::resolve_person_department_on_date(&mut *tx, pid, d.published_date).await?
            {
                db::update_document_department(&mut *tx, d.id, dept_id).await?;
            }
        }
        tx.commit().await?;
    }

    // 9. Build & persist deterministic legislative chains
    let linkable_docs = db::list_linkable_documents(pool).await?;
    let g0v_groups = tier2
        .as_ref()
        .map(|t2| t2.chain_groups.as_slice())
        .unwrap_or(&[]);
    let chains = chain_linker::build_chains(&linkable_docs, &tier1.edges, g0v_groups);

    let chains_upserted = chains.len() as i64;
    {
        let mut tx = northstack::db::begin(pool).await?;
        let mut active_keys: HashSet<String> = HashSet::with_capacity(chains.len());

        for c in &chains {
            active_keys.insert(c.chain_key.clone());
            let chain_id = db::upsert_legislative_chain(
                &mut *tx,
                &c.chain_key,
                &c.slug,
                &c.title,
                c.department_id,
                c.current_stage,
                c.started_date,
                c.latest_date,
                c.decided_date,
                c.friction_rating,
            )
            .await?;

            for m in &c.members {
                db::delete_stale_chain_membership(&mut *tx, m.document_id, chain_id).await?;
                db::upsert_chain_document(
                    &mut *tx,
                    chain_id,
                    m.document_id,
                    m.stage,
                    m.link_source,
                    m.matched_citation.as_deref(),
                )
                .await?;
            }
        }

        // Prune chains whose key was superseded when two earlier chains merged cleanly
        let existing_chains = db::list_all_chain_ids_and_keys(&mut *tx).await?;
        for (existing_id, existing_key) in existing_chains {
            if !active_keys.contains(&existing_key) {
                db::delete_chain_by_id(&mut *tx, existing_id).await?;
            }
        }
        tx.commit().await?;
    }

    // 10. Structured AI enrichment: Opper.ai `/v3/batches` (~50% lower cost) OR synchronous client
    let (enrich_limit, sample_window) = match mode {
        SyncRunMode::Sample => (20_i64, true),
        SyncRunMode::Full => (100_i64, false),
    };

    let (enrichments_created, enrichment_errors) = if let Some(bc) = batch_client {
        match batch::run_batch_enrichment_cycle(
            pool,
            bc,
            CURRENT_PROMPT_VERSION,
            enrich_limit,
            sample_window,
        )
        .await
        {
            Ok(br) => {
                source_summary.insert(
                    "opper_ai".to_string(),
                    json!({
                        "status": if br.item_errors == 0 { "ok" } else { "partial" },
                        "mode": "batch",
                        "model": bc.model_name(),
                        "prompt_version": CURRENT_PROMPT_VERSION,
                        "batches_polled": br.batches_polled,
                        "batches_completed": br.batches_completed,
                        "applied": br.enrichments_applied,
                        "submitted_batch_id": br.submitted_batch_id,
                        "submitted_requests": br.submitted_requests,
                        "errors": br.item_errors,
                    }),
                );
                if br.item_errors > 0 {
                    had_partial_warning = true;
                }
                (br.enrichments_applied, br.item_errors)
            }
            Err(err) => {
                warn!(error = %err, "Opper batch enrichment failed; sync continues");
                had_partial_warning = true;
                source_summary.insert(
                    "opper_ai".to_string(),
                    json!({
                        "status": "degraded",
                        "mode": "batch",
                        "prompt_version": CURRENT_PROMPT_VERSION,
                        "error": err.to_string(),
                    }),
                );
                (0, 1)
            }
        }
    } else {
        let enrich_report = enrichment::enrich_pending_documents_scoped(
            pool,
            enrichment_client,
            CURRENT_PROMPT_VERSION,
            enrich_limit,
            sample_window,
        )
        .await?;

        source_summary.insert(
            "opper_ai".to_string(),
            if enrich_report.skipped_no_key {
                json!({
                    "status": "skipped",
                    "mode": "disabled",
                    "reason": "OPPER_API_KEY / OPENROUTER_API_KEY not configured",
                    "prompt_version": CURRENT_PROMPT_VERSION,
                })
            } else {
                json!({
                    "status": if enrich_report.errors == 0 { "ok" } else { "partial" },
                    "mode": "sync",
                    "model": enrichment_client.map(|c| c.model_name()).unwrap_or("unknown"),
                    "prompt_version": CURRENT_PROMPT_VERSION,
                    "attempted": enrich_report.attempted,
                    "created": enrich_report.created,
                    "errors": enrich_report.errors,
                })
            },
        );

        if enrich_report.errors > 0 {
            had_partial_warning = true;
        }
        (enrich_report.created, enrich_report.errors)
    };

    let final_status = if had_partial_warning {
        SyncRunStatus::Partial
    } else {
        SyncRunStatus::Succeeded
    };

    let run = {
        let mut tx = northstack::db::begin(pool).await?;
        let updated = db::finish_sync_run(
            &mut *tx,
            FinishSyncRunParams {
                id: run_id,
                status: final_status,
                departments_upserted,
                people_upserted,
                tenures_upserted,
                agencies_upserted,
                documents_inserted,
                documents_updated,
                chains_upserted,
                enrichments_created,
                enrichment_errors,
                source_summary: serde_json::Value::Object(source_summary),
                error_message: None,
            },
        )
        .await?;
        tx.commit().await?;
        updated
    };

    info!(
        run_id = %run.id,
        status = ?run.status,
        departments = run.departments_upserted,
        people = run.people_upserted,
        tenures = run.tenures_upserted,
        agencies = run.agencies_upserted,
        docs_inserted = run.documents_inserted,
        docs_updated = run.documents_updated,
        chains = run.chains_upserted,
        enrichments = run.enrichments_created,
        "sync run finished"
    );

    Ok(run)
}

async fn resolve_unique_person_slug(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    external_id: &str,
    full_name: &str,
) -> sqlx::Result<String> {
    if let Some(existing_id) = db::find_person_by_external_id(&mut **tx, external_id).await? {
        return db::get_person_slug(&mut **tx, existing_id).await;
    }

    let base = slugify(full_name);
    if db::find_person_by_slug(&mut **tx, &base).await?.is_none() {
        return Ok(base);
    }

    let short_suffix: String = external_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(6)
        .collect::<String>()
        .to_lowercase();
    Ok(format!("{base}-{short_suffix}"))
}
