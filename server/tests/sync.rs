//! Integration tests for sync procedures, idempotent persistence, and Opper.ai enrichment.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use chrono::NaiveDate;
use northstack::testing::{Client, TestDb};
use serde_json::json;
use server::db::{
    AiBatchStatus, DocumentDocType, DocumentEnrichmentFrictionRating, DocumentEnrichmentTopic,
    DocumentSourceSystem, SyncRunMode,
};
use server::features::sync::batch::{
    BatchEnrichmentClient, BatchResultEntry, BatchResultsChunk, BatchStatusInfo,
    BatchSubmissionItem, run_batch_enrichment_cycle,
};
use server::features::sync::db::{self as sync_db, UpsertDocumentParams};
use server::features::sync::enrichment::{
    AffectedGroup, BoxFuture, CURRENT_PROMPT_VERSION, EnrichmentOutput, Explainer, ReviewRemark,
};
use server::features::sync::types::{ListSyncRunsOutput, PollBatchesOutput, TriggerSyncOutput};
use server::{AppState, MIGRATOR};

async fn setup() -> (TestDb, Client) {
    let db = northstack::testing::db(&MIGRATOR).await;
    let router =
        server::build().router(AppState::new(db.pool()), db.pool(), Duration::from_secs(30));
    (db, Client::new(router))
}

#[tokio::test]
async fn trigger_and_list_sync_runs() {
    let (_db, client) = setup().await;

    let initial: ListSyncRunsOutput = client.call("sync.listRuns", &()).await.unwrap();
    assert!(initial.runs.is_empty());

    let trig: TriggerSyncOutput = client
        .call("sync.trigger", &json!({ "mode": "sample" }))
        .await
        .unwrap();
    assert!(trig.enqueued);
    assert_eq!(trig.mode, SyncRunMode::Sample);
}

struct MockOpperBatchClient {
    create_calls: AtomicUsize,
    completed: AtomicBool,
    submitted_custom_ids: Mutex<Vec<String>>,
}

impl MockOpperBatchClient {
    fn new() -> Self {
        Self {
            create_calls: AtomicUsize::new(0),
            completed: AtomicBool::new(false),
            submitted_custom_ids: Mutex::new(Vec::new()),
        }
    }
}

impl BatchEnrichmentClient for MockOpperBatchClient {
    fn provider_name(&self) -> &str {
        "opper"
    }

    fn model_name(&self) -> &str {
        "vertexai-batch/claude-sonnet-5-5"
    }

    fn create_batch<'a>(
        &'a self,
        _prompt_version: &'a str,
        items: &'a [BatchSubmissionItem],
    ) -> BoxFuture<'a, anyhow::Result<BatchStatusInfo>> {
        Box::pin(async move {
            let n = self.create_calls.fetch_add(1, Ordering::SeqCst) + 1;
            let mut guard = self.submitted_custom_ids.lock().unwrap();
            *guard = items.iter().map(|i| i.custom_id.clone()).collect();
            Ok(BatchStatusInfo {
                external_batch_id: format!("batch_mock_{n}"),
                status: AiBatchStatus::InProgress,
                total: items.len() as i64,
                completed: 0,
                failed: 0,
                actual_cost_usd: None,
                error_message: None,
            })
        })
    }

    fn get_batch<'a>(
        &'a self,
        external_batch_id: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<BatchStatusInfo>> {
        Box::pin(async move {
            let total = self.submitted_custom_ids.lock().unwrap().len() as i64;
            let done = self.completed.load(Ordering::SeqCst);
            Ok(BatchStatusInfo {
                external_batch_id: external_batch_id.to_string(),
                status: if done {
                    AiBatchStatus::Completed
                } else {
                    AiBatchStatus::InProgress
                },
                total,
                completed: if done { total } else { 0 },
                failed: 0,
                actual_cost_usd: if done { Some(0.0012) } else { None },
                error_message: None,
            })
        })
    }

    fn get_batch_results<'a>(
        &'a self,
        _external_batch_id: &'a str,
        cursor: Option<&'a str>,
    ) -> BoxFuture<'a, anyhow::Result<BatchResultsChunk>> {
        Box::pin(async move {
            let ids = self.submitted_custom_ids.lock().unwrap().clone();
            // Exercise pagination across 2 pages (1 item per page)
            let start: usize = cursor.and_then(|c| c.parse().ok()).unwrap_or(0);
            let slice_end = (start + 1).min(ids.len());
            let entries = ids[start..slice_end]
                .iter()
                .map(|cid| BatchResultEntry {
                    custom_id: cid.clone(),
                    output: Ok(EnrichmentOutput {
                        headline: format!("Batch-sammanfattning {cid}"),
                        summary:
                            "Förslaget uppdaterar reglerna. Myndigheter och medborgare berörs."
                                .to_string(),
                        impacts: vec!["Lägre handläggningstid".to_string()],
                        friction_rating: Some(DocumentEnrichmentFrictionRating::Approved),
                        friction_rationale: Some("Utskottet tillstyrkte förslaget.".to_string()),
                        explainer: Explainer {
                            problem: "Handläggningen tar för lång tid.".to_string(),
                            proposal: "Nya regler förenklar ansökan.".to_string(),
                            expected_effect: "Kortare väntetider.".to_string(),
                            example: "En förälder får besked på en vecka i stället för en månad."
                                .to_string(),
                            affected: "Föräldrar, Försäkringskassan".to_string(),
                        },
                        topic: DocumentEnrichmentTopic::Familj,
                        in_force_date: Some("2027-01-01".to_string()),
                        budget_impact_sek: Some(-45_000_000),
                        budget_impact_summary: Some(
                            "Beräknas kosta staten 45 miljoner kronor per år.".to_string(),
                        ),
                        affected_groups: vec![
                            AffectedGroup::BarnFamilj,
                            AffectedGroup::Myndigheter,
                        ],
                        review_remarks: vec![ReviewRemark {
                            body: "Lagrådet".to_string(),
                            stance: DocumentEnrichmentFrictionRating::Approved,
                            summary: "Lagrådet lämnade förslaget utan erinran.".to_string(),
                        }],
                    }),
                })
                .collect();
            let has_more = slice_end < ids.len();
            Ok(BatchResultsChunk {
                entries,
                has_more,
                next_cursor: has_more.then(|| slice_end.to_string()),
            })
        })
    }
}

#[tokio::test]
async fn opper_batch_lifecycle_dedupes_in_flight_and_applies_paginated_results() {
    let (db, client) = setup().await;
    let pool = db.pool();

    let poll_rpc: PollBatchesOutput = client.call("sync.pollBatches", &()).await.unwrap();
    assert!(poll_rpc.enqueued);

    let mut tx = northstack::db::begin(&pool).await.unwrap();
    let d1 = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
    for (ext, code, title) in [
        ("HE0380", "Prop. 2026/27:80", "Enklare bygglovsregler"),
        ("HE0381", "Prop. 2026/27:81", "Stärkt konsumentskydd"),
    ] {
        sync_db::upsert_document(
            &mut *tx,
            UpsertDocumentParams {
                external_id: ext,
                doc_type: DocumentDocType::Prop,
                canonical_code: Some(code),
                parliament_session: Some("2026/27"),
                designation: None,
                title,
                department_id: None,
                addressed_person_id: None,
                committee_code: None,
                published_date: d1,
                submitted_date: Some(d1),
                answered_date: None,
                decided_date: None,
                status_text: None,
                outcome: None,
                source_system: DocumentSourceSystem::Riksdagen,
                source_url: "https://data.riksdagen.se/dokument/test",
                summary_excerpt: None,
                party_votes_json: None,
                motions_json: None,
            },
        )
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();

    let mock = MockOpperBatchClient::new();

    // Cycle 1: submits 1 batch with 2 requests
    let r1 = run_batch_enrichment_cycle(&pool, &mock, CURRENT_PROMPT_VERSION, 20, true)
        .await
        .unwrap();
    assert_eq!(r1.submitted_requests, 2);
    assert_eq!(r1.submitted_batch_id.as_deref(), Some("batch_mock_1"));
    assert_eq!(mock.create_calls.load(Ordering::SeqCst), 1);

    // Cycle 2 while batch is still in progress: 0 duplicate batch submissions!
    let r2 = run_batch_enrichment_cycle(&pool, &mock, CURRENT_PROMPT_VERSION, 20, true)
        .await
        .unwrap();
    assert_eq!(r2.batches_polled, 1);
    assert_eq!(r2.batches_completed, 0);
    assert_eq!(r2.submitted_requests, 0);
    assert_eq!(mock.create_calls.load(Ordering::SeqCst), 1);

    // Mark remote batch completed -> Cycle 3 polls, pages results, persists both enrichments, submits 0 new!
    mock.completed.store(true, Ordering::SeqCst);
    let r3 = run_batch_enrichment_cycle(&pool, &mock, CURRENT_PROMPT_VERSION, 20, true)
        .await
        .unwrap();
    assert_eq!(r3.batches_completed, 1);
    assert_eq!(r3.enrichments_applied, 2);
    assert_eq!(r3.submitted_requests, 0);

    let counts = sync_db::table_counts(&pool).await.unwrap();
    assert_eq!(counts.enrichments, 2);

    let batches = sync_db::list_recent_ai_batches(&pool, 5).await.unwrap();
    assert_eq!(batches.len(), 1);
    assert_eq!(batches[0].status, AiBatchStatus::Completed);
    assert_eq!(batches[0].applied_count, 2);
    assert_eq!(batches[0].actual_cost_usd, Some(0.0012));

    // Cycle 4: all docs enriched -> 0 polled, 0 submitted!
    let r4 = run_batch_enrichment_cycle(&pool, &mock, CURRENT_PROMPT_VERSION, 20, true)
        .await
        .unwrap();
    assert_eq!(r4.batches_polled, 0);
    assert_eq!(r4.submitted_requests, 0);
    assert_eq!(mock.create_calls.load(Ordering::SeqCst), 1);
}
