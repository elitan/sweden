//! Opper.ai asynchronous Batch API client & lifecycle manager (`POST /v3/batches`).
//!
//! Opper's Batch API runs provider batch jobs at roughly **50% of synchronous cost**,
//! finishing within 24 hours (often much sooner). All batch state is persisted in SQLite
//! (`ai_batches` + `ai_batch_items`), so restarts never lose track of submitted work and
//! repeated syncs submit strictly 0 duplicate items.

use std::collections::HashMap;
use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::Client;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tracing::{info, warn};
use uuid::Uuid;

use crate::db::{
    AiBatchItemStatus, AiBatchStatus, DocumentEnrichmentFrictionRating,
    LegislativeChainFrictionRating,
};
use crate::features::sync::db::{self, UnenrichedDocument};
use crate::features::sync::enrichment::{
    BoxFuture, EnrichmentOutput, EnrichmentRequest, OpperClient, validate_enrichment_output,
};

pub const DEFAULT_OPPER_BATCHES_BASE: &str = "https://api.opper.ai/v3/batches";

/// Default Opper.ai batch model: Claude Sonnet 5.5 via EU Vertex AI batch endpoint
/// (EU data residency, ~50% batch pricing, automatic `/v1/chat/completions` + JSON schema translation).
pub const DEFAULT_OPPER_BATCH_MODEL: &str = "vertexai-batch/claude-sonnet-5-5";

/// Maximum output tokens declared per batch request so Opper's upfront budget reservation
/// stays tight while leaving ample headroom for structured Swedish JSON + low reasoning effort.
pub const BATCH_MAX_COMPLETION_TOKENS: u32 = 800;

/// Active enrichment mode resolved from environment variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnrichmentExecutionMode {
    /// Submit & poll async batches via Opper.ai `/v3/batches` (~50% lower cost).
    OpperBatch,
    /// Synchronous per-document calls (Opper `/v3/compat/chat/completions` or OpenRouter).
    Synchronous,
    /// Neither `OPPER_API_KEY` nor `OPENROUTER_API_KEY` is configured.
    Disabled,
}

/// Resolve the active enrichment mode from env vars:
/// - When `OPPER_API_KEY` is set: defaults to `OpperBatch` (~50% savings) unless `OPPER_ENRICH_MODE=sync`.
/// - When only `OPENROUTER_API_KEY` is set: uses `Synchronous`.
/// - Otherwise: `Disabled`.
pub fn resolve_execution_mode() -> EnrichmentExecutionMode {
    let has_opper = std::env::var("OPPER_API_KEY")
        .ok()
        .is_some_and(|v| !v.trim().is_empty());
    let has_openrouter = std::env::var("OPENROUTER_API_KEY")
        .ok()
        .is_some_and(|v| !v.trim().is_empty());

    let explicit = std::env::var("OPPER_ENRICH_MODE")
        .ok()
        .map(|s| s.trim().to_lowercase());

    if has_opper {
        match explicit.as_deref() {
            Some("sync") => EnrichmentExecutionMode::Synchronous,
            _ => EnrichmentExecutionMode::OpperBatch,
        }
    } else if has_openrouter {
        EnrichmentExecutionMode::Synchronous
    } else {
        EnrichmentExecutionMode::Disabled
    }
}

#[derive(Debug, Clone)]
pub struct BatchSubmissionItem {
    pub document_id: Uuid,
    pub custom_id: String,
    pub request: EnrichmentRequest,
}

#[derive(Debug, Clone)]
pub struct BatchStatusInfo {
    pub external_batch_id: String,
    pub status: AiBatchStatus,
    pub total: i64,
    pub completed: i64,
    pub failed: i64,
    pub actual_cost_usd: Option<f64>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BatchResultEntry {
    pub custom_id: String,
    pub output: Result<EnrichmentOutput, String>,
}

#[derive(Debug, Clone)]
pub struct BatchResultsChunk {
    pub entries: Vec<BatchResultEntry>,
    pub has_more: bool,
    pub next_cursor: Option<String>,
}

/// Injectable batch API client trait (implemented by [`OpperBatchClient`] and deterministic test mocks).
pub trait BatchEnrichmentClient: Send + Sync {
    fn provider_name(&self) -> &str;
    fn model_name(&self) -> &str;

    fn create_batch<'a>(
        &'a self,
        prompt_version: &'a str,
        items: &'a [BatchSubmissionItem],
    ) -> BoxFuture<'a, anyhow::Result<BatchStatusInfo>>;

    fn get_batch<'a>(
        &'a self,
        external_batch_id: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<BatchStatusInfo>>;

    fn get_batch_results<'a>(
        &'a self,
        external_batch_id: &'a str,
        cursor: Option<&'a str>,
    ) -> BoxFuture<'a, anyhow::Result<BatchResultsChunk>>;
}

/// Production Opper.ai `/v3/batches` REST client.
pub struct OpperBatchClient {
    http: Client,
    api_key: String,
    base_url: String,
    model: String,
    callback_url: Option<String>,
}

impl OpperBatchClient {
    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("OPPER_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())?;
        let model = std::env::var("OPPER_BATCH_MODEL")
            .ok()
            .or_else(|| std::env::var("OPPER_MODEL").ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_OPPER_BATCH_MODEL.to_string());
        let base_url = std::env::var("OPPER_BATCHES_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_OPPER_BATCHES_BASE.to_string());
        let callback_url = std::env::var("OPPER_BATCH_CALLBACK_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s.starts_with("https://"));

        let http = Client::builder()
            .timeout(Duration::from_secs(60))
            .user_agent("regeringskollen/0.1")
            .build()
            .ok()?;

        Some(Self {
            http,
            api_key,
            base_url,
            model,
            callback_url,
        })
    }

    /// Build the exact `POST /v3/batches` JSON payload conforming to Opper's OpenAPI `BatchRequest`.
    pub fn build_create_payload(
        model: &str,
        prompt_version: &str,
        callback_url: Option<&str>,
        items: &[BatchSubmissionItem],
    ) -> Value {
        let requests: Vec<Value> = items
            .iter()
            .map(|item| {
                // Per Opper `/v3/batches` spec: omit `model` and `stream` inside each request `body`,
                // set `reasoning_effort: "low"`, and specify `max_completion_tokens` so upfront budget
                // reservation stays low.
                json!({
                    "custom_id": item.custom_id,
                    "body": {
                        "temperature": 0.1,
                        "max_completion_tokens": BATCH_MAX_COMPLETION_TOKENS,
                        "reasoning_effort": "low",
                        "messages": OpperClient::build_messages(&item.request),
                        "response_format": OpperClient::response_format()
                    }
                })
            })
            .collect();

        let mut payload = json!({
            "endpoint": "/v1/chat/completions",
            "model": model,
            "completion_window": "24h",
            "metadata": {
                "app": "regeringskollen",
                "prompt_version": prompt_version,
            },
            "requests": requests,
        });

        if let Some(cb) = callback_url
            && let Some(obj) = payload.as_object_mut()
        {
            obj.insert("callback_url".to_string(), Value::String(cb.to_string()));
        }

        payload
    }
}

impl BatchEnrichmentClient for OpperBatchClient {
    fn provider_name(&self) -> &str {
        "opper"
    }

    fn model_name(&self) -> &str {
        &self.model
    }

    fn create_batch<'a>(
        &'a self,
        prompt_version: &'a str,
        items: &'a [BatchSubmissionItem],
    ) -> BoxFuture<'a, anyhow::Result<BatchStatusInfo>> {
        Box::pin(async move {
            let payload = Self::build_create_payload(
                &self.model,
                prompt_version,
                self.callback_url.as_deref(),
                items,
            );

            let resp = self
                .http
                .post(&self.base_url)
                .bearer_auth(&self.api_key)
                .json(&payload)
                .send()
                .await
                .context("submitting Opper /v3/batches job")?;

            let status = resp.status();
            let text = resp.text().await.context("reading Opper batch response")?;
            if !status.is_success() {
                bail!("Opper /v3/batches returned HTTP {status}: {text}");
            }

            let val: Value = serde_json::from_str(&text).context("parsing Opper BatchObject")?;
            parse_batch_object(&val)
        })
    }

    fn get_batch<'a>(
        &'a self,
        external_batch_id: &'a str,
    ) -> BoxFuture<'a, anyhow::Result<BatchStatusInfo>> {
        Box::pin(async move {
            let url = format!("{}/{external_batch_id}", self.base_url);
            let resp = self
                .http
                .get(&url)
                .bearer_auth(&self.api_key)
                .send()
                .await
                .context("polling Opper /v3/batches/{id}")?;

            let status = resp.status();
            let text = resp.text().await.context("reading Opper batch status")?;
            if !status.is_success() {
                bail!("Opper GET /v3/batches/{external_batch_id} returned HTTP {status}: {text}");
            }

            let val: Value = serde_json::from_str(&text).context("parsing Opper BatchObject")?;
            parse_batch_object(&val)
        })
    }

    fn get_batch_results<'a>(
        &'a self,
        external_batch_id: &'a str,
        cursor: Option<&'a str>,
    ) -> BoxFuture<'a, anyhow::Result<BatchResultsChunk>> {
        Box::pin(async move {
            let mut url = format!("{}/{external_batch_id}/results?limit=1000", self.base_url);
            if let Some(c) = cursor {
                url.push_str("&cursor=");
                url.push_str(c);
            }

            let resp = self
                .http
                .get(&url)
                .bearer_auth(&self.api_key)
                .send()
                .await
                .context("fetching Opper /v3/batches/{id}/results")?;

            let status = resp.status();
            let text = resp.text().await.context("reading Opper batch results")?;
            if !status.is_success() {
                bail!(
                    "Opper GET /v3/batches/{external_batch_id}/results returned HTTP {status}: {text}"
                );
            }

            let val: Value =
                serde_json::from_str(&text).context("parsing Opper BatchResultsPage")?;
            parse_batch_results_page(&val)
        })
    }
}

pub fn make_custom_id(doc_id: Uuid) -> String {
    format!("doc_{doc_id}")
}

fn parse_batch_status(raw: &str) -> AiBatchStatus {
    match raw.trim().to_lowercase().as_str() {
        "completed" => AiBatchStatus::Completed,
        "finalizing" => AiBatchStatus::Finalizing,
        "in_progress" | "running" => AiBatchStatus::InProgress,
        "failed" => AiBatchStatus::Failed,
        "expired" => AiBatchStatus::Expired,
        "cancelled" | "canceled" | "cancelling" => AiBatchStatus::Cancelled,
        _ => AiBatchStatus::Submitted,
    }
}

fn parse_batch_object(val: &Value) -> anyhow::Result<BatchStatusInfo> {
    let external_batch_id = val
        .get("id")
        .and_then(Value::as_str)
        .context("missing batch id in Opper BatchObject")?
        .to_string();
    let status_str = val
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("submitted");
    let total = val
        .pointer("/request_counts/total")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let completed = val
        .pointer("/request_counts/completed")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let failed = val
        .pointer("/request_counts/failed")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let actual_cost_usd = val.pointer("/usage/cost").and_then(Value::as_f64);
    let error_message = val
        .pointer("/error/message")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| {
            val.pointer("/errors/data/0/message")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        });

    Ok(BatchStatusInfo {
        external_batch_id,
        status: parse_batch_status(status_str),
        total,
        completed,
        failed,
        actual_cost_usd,
        error_message,
    })
}

fn parse_batch_results_page(val: &Value) -> anyhow::Result<BatchResultsChunk> {
    let has_more = val
        .get("has_more")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let next_cursor = val
        .get("next_cursor")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    let mut entries = Vec::new();
    if let Some(items) = val.get("data").and_then(Value::as_array) {
        for item in items {
            let Some(custom_id) = item.get("custom_id").and_then(Value::as_str) else {
                continue;
            };
            if let Some(err_msg) = item.pointer("/error/message").and_then(Value::as_str) {
                entries.push(BatchResultEntry {
                    custom_id: custom_id.to_string(),
                    output: Err(err_msg.to_string()),
                });
                continue;
            }
            let status_code = item
                .pointer("/response/status_code")
                .and_then(Value::as_i64)
                .unwrap_or(0);
            if status_code != 200 {
                entries.push(BatchResultEntry {
                    custom_id: custom_id.to_string(),
                    output: Err(format!("batch item returned HTTP {status_code}")),
                });
                continue;
            }
            let content = item
                .pointer("/response/body/choices/0/message/content")
                .and_then(Value::as_str);
            let parsed = match content {
                Some(raw_json) => match serde_json::from_str::<EnrichmentOutput>(raw_json) {
                    Ok(out) => match validate_enrichment_output(&out) {
                        Ok(()) => Ok(out),
                        Err(e) => Err(e.to_string()),
                    },
                    Err(e) => Err(format!("invalid structured output JSON: {e}")),
                },
                None => Err("missing choices[0].message.content in batch result".to_string()),
            };
            entries.push(BatchResultEntry {
                custom_id: custom_id.to_string(),
                output: parsed,
            });
        }
    }

    Ok(BatchResultsChunk {
        entries,
        has_more,
        next_cursor,
    })
}

/// Summary of a batch poll + optional submission cycle.
#[derive(Debug, Clone, Default)]
pub struct BatchCycleReport {
    pub batches_polled: i64,
    pub batches_completed: i64,
    pub enrichments_applied: i64,
    pub item_errors: i64,
    pub submitted_batch_id: Option<String>,
    pub submitted_requests: i64,
}

/// Poll all active (`submitted` / `in_progress` / `finalizing`) batches in SQLite,
/// download paginated results for completed/expired ones, and persist enrichments idempotently.
pub async fn poll_and_apply_active_batches(
    pool: &SqlitePool,
    client: &dyn BatchEnrichmentClient,
) -> anyhow::Result<BatchCycleReport> {
    let active = db::list_active_ai_batches(pool).await?;
    let mut report = BatchCycleReport::default();

    for batch in active {
        report.batches_polled += 1;
        let remote = match client.get_batch(&batch.external_batch_id).await {
            Ok(info) => info,
            Err(err) => {
                warn!(
                    batch_id = %batch.external_batch_id,
                    error = %err,
                    "failed polling Opper batch; will retry next cycle"
                );
                continue;
            }
        };

        let is_terminal_with_results = matches!(
            remote.status,
            AiBatchStatus::Completed | AiBatchStatus::Expired
        );
        let is_terminal_failed = matches!(
            remote.status,
            AiBatchStatus::Failed | AiBatchStatus::Cancelled
        );

        if is_terminal_with_results {
            let items = db::list_ai_batch_items(pool, batch.id).await?;
            let doc_by_custom_id: HashMap<String, (Uuid, Uuid)> = items
                .into_iter()
                .map(|i| (i.custom_id, (i.id, i.document_id)))
                .collect();

            let mut applied_now: i64 = 0;
            let mut failed_now: i64 = 0;
            let mut cursor: Option<String> = None;

            loop {
                let page = client
                    .get_batch_results(&batch.external_batch_id, cursor.as_deref())
                    .await?;

                let mut tx = northstack::db::begin(pool).await?;
                for entry in page.entries {
                    let Some(&(item_id, doc_id)) = doc_by_custom_id.get(&entry.custom_id) else {
                        continue;
                    };
                    match entry.output {
                        Ok(out) => {
                            let impacts_json = serde_json::to_value(&out.impacts)?;
                            db::upsert_document_enrichment(
                                &mut *tx,
                                doc_id,
                                &batch.prompt_version,
                                &batch.model,
                                out.headline.trim(),
                                out.summary.trim(),
                                &impacts_json,
                                out.friction_rating,
                                out.friction_rationale
                                    .as_deref()
                                    .map(str::trim)
                                    .filter(|s| !s.is_empty()),
                            )
                            .await?;
                            if let Some(fr) = out.friction_rating {
                                let chain_fr = match fr {
                                    DocumentEnrichmentFrictionRating::Approved => {
                                        LegislativeChainFrictionRating::Approved
                                    }
                                    DocumentEnrichmentFrictionRating::Remarks => {
                                        LegislativeChainFrictionRating::Remarks
                                    }
                                    DocumentEnrichmentFrictionRating::Rejected => {
                                        LegislativeChainFrictionRating::Rejected
                                    }
                                    DocumentEnrichmentFrictionRating::Neutral => {
                                        LegislativeChainFrictionRating::Neutral
                                    }
                                };
                                db::update_chain_friction_from_enrichment(
                                    &mut *tx, doc_id, chain_fr,
                                )
                                .await?;
                            }
                            db::update_ai_batch_item_status(
                                &mut *tx,
                                item_id,
                                AiBatchItemStatus::Applied,
                                None,
                            )
                            .await?;
                            applied_now += 1;
                        }
                        Err(err_msg) => {
                            db::update_ai_batch_item_status(
                                &mut *tx,
                                item_id,
                                AiBatchItemStatus::Failed,
                                Some(&err_msg),
                            )
                            .await?;
                            failed_now += 1;
                        }
                    }
                }
                tx.commit().await?;

                if page.has_more && page.next_cursor.is_some() {
                    cursor = page.next_cursor;
                } else {
                    break;
                }
            }

            let mut tx = northstack::db::begin(pool).await?;
            db::update_ai_batch_status(
                &mut *tx,
                batch.id,
                remote.status,
                remote.completed,
                remote.failed.max(failed_now),
                applied_now,
                remote.actual_cost_usd,
                remote.error_message.as_deref(),
                true,
            )
            .await?;
            tx.commit().await?;

            report.batches_completed += 1;
            report.enrichments_applied += applied_now;
            report.item_errors += failed_now;

            info!(
                batch_id = %batch.external_batch_id,
                applied = applied_now,
                failed = failed_now,
                cost_usd = ?remote.actual_cost_usd,
                "applied Opper batch results"
            );
        } else {
            let mut tx = northstack::db::begin(pool).await?;
            db::update_ai_batch_status(
                &mut *tx,
                batch.id,
                remote.status,
                remote.completed,
                remote.failed,
                batch.applied_count,
                remote.actual_cost_usd,
                remote.error_message.as_deref(),
                is_terminal_failed,
            )
            .await?;
            tx.commit().await?;
        }
    }

    Ok(report)
}

/// Submit a single asynchronous Opper.ai `/v3/batches` job for all eligible unenriched documents
/// that are not already in an active batch. Returns `Ok(report)` with `submitted_requests = 0`
/// if everything is already enriched or currently in flight.
pub async fn run_batch_enrichment_cycle(
    pool: &SqlitePool,
    client: &dyn BatchEnrichmentClient,
    prompt_version: &str,
    batch_limit: i64,
    sample_window: bool,
) -> anyhow::Result<BatchCycleReport> {
    // 1. Poll any existing in-flight batches first so completed work is applied immediately
    let mut report = poll_and_apply_active_batches(pool, client).await?;

    // 2. Find eligible documents that are neither enriched nor already in an active batch
    let candidates: Vec<UnenrichedDocument> = if sample_window {
        db::list_unenriched_in_top_window(pool, prompt_version, batch_limit).await?
    } else {
        db::list_unenriched_documents(pool, prompt_version, batch_limit).await?
    };

    if candidates.is_empty() {
        return Ok(report);
    }

    let items: Vec<BatchSubmissionItem> = candidates
        .into_iter()
        .map(|doc| BatchSubmissionItem {
            document_id: doc.id,
            custom_id: make_custom_id(doc.id),
            request: EnrichmentRequest {
                doc_type: doc.doc_type,
                canonical_code: doc.canonical_code,
                title: doc.title,
                status_text: doc.status_text,
                summary_excerpt: doc.summary_excerpt,
            },
        })
        .collect();

    let created = client.create_batch(prompt_version, &items).await?;

    let mut tx = northstack::db::begin(pool).await?;
    let batch_row_id = db::insert_ai_batch(
        &mut *tx,
        client.provider_name(),
        &created.external_batch_id,
        client.model_name(),
        prompt_version,
        created.status,
        items.len() as i64,
    )
    .await?;

    for item in &items {
        db::insert_ai_batch_item(&mut *tx, batch_row_id, item.document_id, &item.custom_id).await?;
    }
    tx.commit().await?;

    report.submitted_batch_id = Some(created.external_batch_id.clone());
    report.submitted_requests = items.len() as i64;

    info!(
        batch_id = %created.external_batch_id,
        requests = items.len(),
        model = client.model_name(),
        prompt_version,
        "submitted Opper.ai /v3/batches job (~50% batch pricing)"
    );

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::DocumentDocType;

    #[test]
    fn builds_valid_opper_v3_batch_payload() {
        let doc_id = Uuid::now_v7();
        let item = BatchSubmissionItem {
            document_id: doc_id,
            custom_id: make_custom_id(doc_id),
            request: EnrichmentRequest {
                doc_type: DocumentDocType::Prop,
                canonical_code: Some("Prop. 2026/27:29".into()),
                title: "Utökat skydd för vissa civila vapentransporter".into(),
                status_text: None,
                summary_excerpt: Some("Regeringen föreslår skärpta krav.".into()),
            },
        };
        let payload = OpperBatchClient::build_create_payload(
            "openai/gpt-4o-mini",
            "v1",
            Some("https://example.com/webhooks/opper"),
            &[item],
        );

        assert_eq!(payload["endpoint"], "/v1/chat/completions");
        assert_eq!(payload["model"], "openai/gpt-4o-mini");
        assert_eq!(payload["completion_window"], "24h");
        assert_eq!(
            payload["callback_url"],
            "https://example.com/webhooks/opper"
        );
        let req0 = &payload["requests"][0];
        assert!(req0["custom_id"].as_str().unwrap().starts_with("doc_"));
        assert!(req0["custom_id"].as_str().unwrap().len() <= 64);
        // Critical Opper batch spec rules: no `model`/`stream` in line body, explicit max_completion_tokens
        assert!(req0["body"].get("model").is_none());
        assert!(req0["body"].get("stream").is_none());
        assert_eq!(
            req0["body"]["max_completion_tokens"],
            BATCH_MAX_COMPLETION_TOKENS
        );
        assert_eq!(req0["body"]["response_format"]["type"], "json_schema");
    }
}
