//! Structured AI document enrichment via Opper.ai (`POST https://api.opper.ai/v3/compat/chat/completions`).
//!
//! Uses an injectable [`EnrichmentClient`] trait so unit and integration tests execute deterministically
//! without network access, while production runs against Opper.ai with strict `json_schema` validation,
//! exponential backoff retries, and per-document error isolation.

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use anyhow::{Context, bail};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tracing::{info, warn};

use crate::db::{
    DocumentDocType, DocumentEnrichmentFrictionRating, LegislativeChainFrictionRating,
};
use crate::features::sync::db::{self, UnenrichedDocument};

/// Current prompt version key stored in `document_enrichments.prompt_version`.
/// Bump this only when intentionally re-enriching existing documents under a new prompt.
pub const CURRENT_PROMPT_VERSION: &str = "v1";

pub const DEFAULT_OPPER_BASE_URL: &str = "https://api.opper.ai/v3/compat/chat/completions";
pub const DEFAULT_OPENROUTER_BASE_URL: &str = "https://openrouter.ai/api/v1/chat/completions";
pub const DEFAULT_OPPER_MODEL: &str = "openai/gpt-4o-mini";

/// Structured Swedish output required from Opper.ai for every enriched document.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnrichmentOutput {
    /// Neutral, factual Swedish headline (max ~15 words).
    pub headline: String,
    /// Two short neutral Swedish sentences explaining what the proposal means and who is affected.
    pub summary: String,
    /// 1 to 3 concrete, neutral Swedish impacts.
    pub impacts: Vec<String>,
    /// Friction classification where evidence exists (remiss / Lagrådet / betänkande).
    pub friction_rating: Option<DocumentEnrichmentFrictionRating>,
    /// One short factual sentence motivating the friction rating.
    pub friction_rationale: Option<String>,
}

/// Input payload passed to an [`EnrichmentClient`].
#[derive(Debug, Clone)]
pub struct EnrichmentRequest {
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub status_text: Option<String>,
    pub summary_excerpt: Option<String>,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Injectable enrichment client trait (implemented by [`OpperClient`] for live calls and mocks in tests).
pub trait EnrichmentClient: Send + Sync {
    fn model_name(&self) -> &str;
    fn enrich<'a>(
        &'a self,
        req: &'a EnrichmentRequest,
    ) -> BoxFuture<'a, anyhow::Result<EnrichmentOutput>>;
}

/// Live structured-output REST client supporting Opper.ai (`/v3/compat/chat/completions`)
/// and OpenRouter (`/api/v1/chat/completions`) with strict JSON Schema validation.
pub struct OpperClient {
    http: Client,
    provider: String,
    api_key: String,
    endpoint: String,
    model: String,
    max_attempts: usize,
    base_backoff_ms: u64,
}

impl OpperClient {
    /// Construct from `OPPER_API_KEY` (primary) or `OPENROUTER_API_KEY` (OpenAI-compatible fallback).
    /// Returns `None` when neither key is configured so offline/dev runs degrade cleanly.
    pub fn from_env() -> Option<Self> {
        let opper_key = std::env::var("OPPER_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let openrouter_key = std::env::var("OPENROUTER_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());

        let (provider, api_key, default_url) = opper_key
            .map(|k| ("opper".to_string(), k, DEFAULT_OPPER_BASE_URL))
            .or_else(|| {
                openrouter_key.map(|k| ("openrouter".to_string(), k, DEFAULT_OPENROUTER_BASE_URL))
            })?;

        let model = std::env::var("OPPER_MODEL")
            .ok()
            .or_else(|| std::env::var("OPENROUTER_MODEL").ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| DEFAULT_OPPER_MODEL.to_string());
        let endpoint = std::env::var("OPPER_API_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| default_url.to_string());

        let http = Client::builder()
            .timeout(Duration::from_secs(45))
            .user_agent("regeringskollen/0.1")
            .build()
            .ok()?;

        Some(Self {
            http,
            provider,
            api_key,
            endpoint,
            model,
            max_attempts: 3,
            base_backoff_ms: 400,
        })
    }

    pub fn provider_name(&self) -> &str {
        &self.provider
    }

    pub fn new(api_key: String, endpoint: String, model: String) -> anyhow::Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(45))
            .user_agent("regeringskollen/0.1")
            .build()?;
        Ok(Self {
            http,
            provider: "opper".to_string(),
            api_key,
            endpoint,
            model,
            max_attempts: 3,
            base_backoff_ms: 400,
        })
    }

    pub(crate) fn strict_output_schema() -> Value {
        json!({
            "type": "object",
            "additionalProperties": false,
            "required": [
                "headline",
                "summary",
                "impacts",
                "friction_rating",
                "friction_rationale"
            ],
            "properties": {
                "headline": {
                    "type": "string",
                    "description": "Saklig och neutral svensk rubrik, max 15 ord."
                },
                "summary": {
                    "type": "string",
                    "description": "Två korta, neutrala meningar på svenska om vad förslaget innebär och vem som påverkas."
                },
                "impacts": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 3,
                    "items": { "type": "string" },
                    "description": "1 till 3 konkreta, neutrala effekter på svenska."
                },
                "friction_rating": {
                    "type": ["string", "null"],
                    "enum": ["approved", "remarks", "rejected", "neutral", null],
                    "description": "Friktionsklassificering när underlag finns (t.ex. remiss, Lagrådet eller utskottsbetänkande), annars null."
                },
                "friction_rationale": {
                    "type": ["string", "null"],
                    "description": "En kort saklig motivering på svenska om friction_rating är satt, annars null."
                }
            }
        })
    }

    /// Build the neutral Swedish system + user messages shared by both sync and `/v3/batches` calls.
    pub(crate) fn build_messages(req: &EnrichmentRequest) -> Value {
        let system_prompt = "Du är en strikt neutral svensk utredningsanalytiker. \
            Sammanfatta officiella regerings- och riksdagsdokument på saklig, värderingsfri, lättläst svenska \
            som begrips av både medborgare, journalister och departement — utan åsikter, värdeord eller spekulation. \
            Håll dig strikt till underlaget. Sätt friction_rating endast när underlaget innehåller remiss-, lagråds- \
            eller utskottsbedömning; sätt annars null.";

        let doc_type_label = doc_type_swedish_label(req.doc_type);
        let user_prompt = format!(
            "Dokumenttyp: {doc_type_label}\nBeteckning: {}\nTitel: {}\nStatus: {}\nUtdrag:\n{}",
            req.canonical_code.as_deref().unwrap_or("Saknas"),
            req.title,
            req.status_text.as_deref().unwrap_or("Ej angiven"),
            req.summary_excerpt
                .as_deref()
                .unwrap_or("Inget ytterligare textutdrag tillgängligt; basera sammanfattningen sakligt på titel och dokumenttyp.")
        );

        json!([
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ])
    }

    /// Build the strict `response_format` JSON schema envelope shared by sync and batch requests.
    pub(crate) fn response_format() -> Value {
        json!({
            "type": "json_schema",
            "json_schema": {
                "name": "swedish_gov_document_enrichment",
                "strict": true,
                "schema": Self::strict_output_schema()
            }
        })
    }

    async fn call_once(&self, req: &EnrichmentRequest) -> anyhow::Result<EnrichmentOutput> {
        let payload = json!({
            "model": self.model,
            "temperature": 0.1,
            "max_completion_tokens": 450,
            "messages": Self::build_messages(req),
            "response_format": Self::response_format()
        });

        let mut req_builder = self
            .http
            .post(&self.endpoint)
            .bearer_auth(&self.api_key)
            .json(&payload);
        if self.provider == "openrouter" {
            req_builder = req_builder
                .header("HTTP-Referer", "https://github.com/elitan/sweden")
                .header("X-Title", "Regeringskollen");
        }

        let resp = req_builder
            .send()
            .await
            .context("calling AI enrichment API")?;

        let status = resp.status();
        let body_text = resp
            .text()
            .await
            .context("reading Opper.ai response body")?;
        if !status.is_success() {
            bail!("Opper.ai returned HTTP {status}: {body_text}");
        }

        let parsed: Value =
            serde_json::from_str(&body_text).context("parsing Opper.ai JSON envelope")?;
        let content = parsed
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .context("missing choices[0].message.content in Opper.ai response")?;

        let output: EnrichmentOutput =
            serde_json::from_str(content).context("validating Opper.ai structured output")?;
        validate_enrichment_output(&output)?;
        Ok(output)
    }
}

impl EnrichmentClient for OpperClient {
    fn model_name(&self) -> &str {
        &self.model
    }

    fn enrich<'a>(
        &'a self,
        req: &'a EnrichmentRequest,
    ) -> BoxFuture<'a, anyhow::Result<EnrichmentOutput>> {
        Box::pin(async move {
            let mut last_err = None;
            for attempt in 1..=self.max_attempts {
                match self.call_once(req).await {
                    Ok(out) => return Ok(out),
                    Err(e) => {
                        last_err = Some(e);
                        if attempt < self.max_attempts {
                            let delay = self.base_backoff_ms * (1_u64 << (attempt - 1));
                            tokio::time::sleep(Duration::from_millis(delay)).await;
                        }
                    }
                }
            }
            Err(last_err.unwrap_or_else(|| anyhow::anyhow!("Opper.ai call failed")))
        })
    }
}

pub fn validate_enrichment_output(out: &EnrichmentOutput) -> anyhow::Result<()> {
    if out.headline.trim().is_empty() {
        bail!("enrichment headline must not be empty");
    }
    if out.summary.trim().is_empty() {
        bail!("enrichment summary must not be empty");
    }
    if out.impacts.is_empty() || out.impacts.len() > 3 {
        bail!(
            "enrichment impacts must contain 1-3 items, got {}",
            out.impacts.len()
        );
    }
    Ok(())
}

/// Summary of an enrichment batch execution.
#[derive(Debug, Clone, Default)]
pub struct EnrichmentBatchReport {
    pub attempted: i64,
    pub created: i64,
    pub errors: i64,
    pub skipped_no_key: bool,
}

/// Enrich documents lacking an enrichment row for [`CURRENT_PROMPT_VERSION`].
///
/// When `sample_window` is `true`, considers only the deterministic top `batch_limit` priority
/// documents so running `SYNC_MODE=sample` twice in a row makes strictly **0** AI calls on the
/// second run. When `false` (`full` mode), enriches up to `batch_limit` unenriched documents across
/// the full corpus. Individual document failures are logged and skipped without aborting the batch.
pub async fn enrich_pending_documents_scoped(
    pool: &SqlitePool,
    client: Option<&dyn EnrichmentClient>,
    prompt_version: &str,
    batch_limit: i64,
    sample_window: bool,
) -> anyhow::Result<EnrichmentBatchReport> {
    let Some(client) = client else {
        return Ok(EnrichmentBatchReport {
            skipped_no_key: true,
            ..Default::default()
        });
    };

    let candidates: Vec<UnenrichedDocument> = if sample_window {
        db::list_unenriched_in_top_window(pool, prompt_version, batch_limit).await?
    } else {
        db::list_unenriched_documents(pool, prompt_version, batch_limit).await?
    };
    let mut report = EnrichmentBatchReport::default();

    for doc in candidates {
        report.attempted += 1;
        let req = EnrichmentRequest {
            doc_type: doc.doc_type,
            canonical_code: doc.canonical_code.clone(),
            title: doc.title.clone(),
            status_text: doc.status_text.clone(),
            summary_excerpt: doc.summary_excerpt.clone(),
        };

        match client.enrich(&req).await {
            Ok(out) => {
                if let Err(v_err) = validate_enrichment_output(&out) {
                    warn!(doc_id = %doc.id, error = %v_err, "invalid AI output; skipping document");
                    report.errors += 1;
                    continue;
                }
                let impacts_json = serde_json::to_value(&out.impacts)?;
                let mut tx = northstack::db::begin(pool).await?;
                db::upsert_document_enrichment(
                    &mut *tx,
                    doc.id,
                    prompt_version,
                    client.model_name(),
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
                    db::update_chain_friction_from_enrichment(&mut *tx, doc.id, chain_fr).await?;
                }
                tx.commit().await?;
                report.created += 1;
            }
            Err(err) => {
                warn!(doc_id = %doc.id, title = %doc.title, error = %err, "enrichment failed; skipping document");
                report.errors += 1;
            }
        }
    }

    info!(
        attempted = report.attempted,
        created = report.created,
        errors = report.errors,
        prompt_version,
        "completed enrichment batch"
    );
    Ok(report)
}

/// Convenience wrapper for enriching up to `batch_limit` unenriched documents across the full corpus.
pub async fn enrich_pending_documents(
    pool: &SqlitePool,
    client: Option<&dyn EnrichmentClient>,
    prompt_version: &str,
    batch_limit: i64,
) -> anyhow::Result<EnrichmentBatchReport> {
    enrich_pending_documents_scoped(pool, client, prompt_version, batch_limit, false).await
}

fn doc_type_swedish_label(dt: DocumentDocType) -> &'static str {
    match dt {
        DocumentDocType::Dir => "Kommittédirektiv (Dir.)",
        DocumentDocType::Sou => "Statens offentliga utredningar (SOU)",
        DocumentDocType::Ds => "Departementsserien (Ds)",
        DocumentDocType::Remiss => "Remiss",
        DocumentDocType::Lagradsremiss => "Lagrådsremiss",
        DocumentDocType::Prop => "Proposition (Prop.)",
        DocumentDocType::Bet => "Utskottsbetänkande (Bet.)",
        DocumentDocType::Sfs => "Svensk författningssamling (SFS)",
        DocumentDocType::Ip => "Interpellation",
        DocumentDocType::Fr => "Skriftlig fråga",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_strict_enrichment_schema_rules() {
        let valid = EnrichmentOutput {
            headline: "Nya regler för civila vapentransporter".into(),
            summary:
                "Förslaget skärper säkerhetskraven. Transportörer och tillsynsmyndigheter berörs."
                    .into(),
            impacts: vec!["Tydligare tillståndskrav".into()],
            friction_rating: Some(DocumentEnrichmentFrictionRating::Neutral),
            friction_rationale: Some("Ingen formell avvikelse noterad i underlaget.".into()),
        };
        assert!(validate_enrichment_output(&valid).is_ok());

        let mut empty_impacts = valid.clone();
        empty_impacts.impacts = vec![];
        assert!(validate_enrichment_output(&empty_impacts).is_err());

        let mut too_many_impacts = valid.clone();
        too_many_impacts.impacts = vec!["a".into(), "b".into(), "c".into(), "d".into()];
        assert!(validate_enrichment_output(&too_many_impacts).is_err());

        let mut empty_headline = valid;
        empty_headline.headline = "   ".into();
        assert!(validate_enrichment_output(&empty_headline).is_err());
    }
}
