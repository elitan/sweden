//! Integration tests for sync procedures, idempotent persistence, and Opper.ai enrichment.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use chrono::NaiveDate;
use northstack::testing::{Client, TestDb};
use serde_json::json;
use server::db::{
    DocumentDocType, DocumentEnrichmentFrictionRating, DocumentSourceSystem, SyncRunMode,
};
use server::features::sync::db::{self as sync_db, UpsertDocumentParams};
use server::features::sync::enrichment::{
    BoxFuture, CURRENT_PROMPT_VERSION, EnrichmentClient, EnrichmentOutput, EnrichmentRequest,
    enrich_pending_documents,
};
use server::features::sync::types::{ListSyncRunsOutput, TriggerSyncOutput};
use server::{AppState, MIGRATOR};

async fn setup() -> (TestDb, Client) {
    let db = northstack::testing::db(&MIGRATOR).await;
    let router =
        server::build().router(AppState::new(db.pool()), db.pool(), Duration::from_secs(30));
    (db, Client::new(router))
}

struct CountingMockOpper {
    calls: AtomicUsize,
    fail_title_contains: Option<String>,
}

impl CountingMockOpper {
    fn new(fail_title_contains: Option<&str>) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            fail_title_contains: fail_title_contains.map(ToOwned::to_owned),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl EnrichmentClient for CountingMockOpper {
    fn model_name(&self) -> &str {
        "mock/opper-v1"
    }

    fn enrich<'a>(
        &'a self,
        req: &'a EnrichmentRequest,
    ) -> BoxFuture<'a, anyhow::Result<EnrichmentOutput>> {
        Box::pin(async move {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Some(needle) = &self.fail_title_contains
                && req.title.contains(needle)
            {
                anyhow::bail!("simulated transient provider failure");
            }
            Ok(EnrichmentOutput {
                headline: format!("Saklig sammanfattning: {}", req.title),
                summary: "Förslaget förändrar regelverket inom området. Myndigheter och berörda aktörer påverkas direkt.".to_string(),
                impacts: vec![
                    "Tydligare tillämpning för ansvariga myndigheter.".to_string(),
                    "Anpassade krav för berörda verksamheter.".to_string(),
                ],
                friction_rating: Some(DocumentEnrichmentFrictionRating::Approved),
                friction_rationale: Some("Utskottet tillstyrkte regeringens förslag utan avslag.".to_string()),
            })
        })
    }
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

#[tokio::test]
async fn enrichment_is_idempotent_and_isolates_single_document_errors() {
    let db = northstack::testing::db(&MIGRATOR).await;
    let pool = db.pool();

    // Insert 3 legislative documents
    let mut tx = northstack::db::begin(&pool).await.unwrap();
    let dept_id = sync_db::upsert_department(
        &mut *tx,
        "Ju",
        "justitiedepartementet",
        "Justitiedepartementet",
        false,
        true,
        None,
    )
    .await
    .unwrap();

    let d1 = NaiveDate::from_ymd_opt(2026, 11, 10).unwrap();
    for (ext, code, title) in [
        ("HE0310", "Prop. 2026/27:10", "Skärpt kontroll av vapen"),
        ("HE0311", "Prop. 2026/27:11", "FEL_DOKUMENT ska skippas"),
        (
            "HE0312",
            "Prop. 2026/27:12",
            "Nya regler om registerkontroll",
        ),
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
                department_id: Some(dept_id),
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
                summary_excerpt: Some("Sammanfattning från riksdagen."),
            },
        )
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();

    // First enrichment run: 1 doc intentionally fails, the other 2 succeed without crashing batch
    let mock = CountingMockOpper::new(Some("FEL_DOKUMENT"));
    let report1 = enrich_pending_documents(&pool, Some(&mock), CURRENT_PROMPT_VERSION, 10)
        .await
        .unwrap();
    assert_eq!(report1.attempted, 3);
    assert_eq!(report1.created, 2);
    assert_eq!(report1.errors, 1);
    assert_eq!(mock.call_count(), 3);

    // Second run with working client: only the 1 previously failed doc is enriched (the 2 already enriched make 0 calls)
    let mock2 = CountingMockOpper::new(None);
    let report2 = enrich_pending_documents(&pool, Some(&mock2), CURRENT_PROMPT_VERSION, 10)
        .await
        .unwrap();
    assert_eq!(report2.attempted, 1);
    assert_eq!(report2.created, 1);
    assert_eq!(report2.errors, 0);
    assert_eq!(mock2.call_count(), 1);

    // Third run: 0 unenriched documents remain -> strictly 0 Opper calls!
    let mock3 = CountingMockOpper::new(None);
    let report3 = enrich_pending_documents(&pool, Some(&mock3), CURRENT_PROMPT_VERSION, 10)
        .await
        .unwrap();
    assert_eq!(report3.attempted, 0);
    assert_eq!(report3.created, 0);
    assert_eq!(mock3.call_count(), 0);
}
