//! Standalone CLI binary for running the automated data sync pipeline on demand or via external cron.
//!
//! Usage:
//!   SYNC_MODE=sample cargo run -p server --bin sync
//!   SYNC_MODE=full cargo run -p server --bin sync
//!   just sync

use std::env;

use anyhow::Context;
use server::db::{SyncRunMode, SyncRunTrigger};
use server::features::sync::pipeline;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,server=info".into()),
        )
        .init();

    // Load `.env` if present (matches `just` / northstack behavior)
    if let Ok(content) = std::fs::read_to_string(".env") {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let key = k.trim();
                let val = v.trim().trim_matches('"').trim_matches('\'');
                if env::var_os(key).is_none() {
                    // Safe here: called single-threaded at CLI startup before spawning tasks.
                    unsafe {
                        env::set_var(key, val);
                    }
                }
            }
        }
    }

    let database_url =
        env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:data/dev.db".to_string());

    let arg1 = env::args().nth(1);
    if matches!(arg1.as_deref(), Some("poll-batches" | "--poll-batches")) {
        let pool = northstack::db::connect(&database_url, 4)
            .await
            .with_context(|| format!("connecting to {database_url}"))?;
        northstack::migrate(&pool, &server::MIGRATOR)
            .await
            .context("applying database migrations")?;
        let Some(client) = server::features::sync::batch::OpperBatchClient::from_env() else {
            println!("poll-batches skipped: OPPER_API_KEY is not set");
            return Ok(());
        };
        let report =
            server::features::sync::batch::poll_and_apply_active_batches(&pool, &client).await?;
        println!(
            "poll-batches finished: polled={} completed={} applied={} errors={}",
            report.batches_polled,
            report.batches_completed,
            report.enrichments_applied,
            report.item_errors,
        );
        return Ok(());
    }

    let mode = arg1
        .map(|arg| match arg.trim().to_lowercase().as_str() {
            "full" | "--full" => SyncRunMode::Full,
            _ => SyncRunMode::Sample,
        })
        .unwrap_or_else(pipeline::mode_from_env);

    let pool = northstack::db::connect(&database_url, 4)
        .await
        .with_context(|| format!("connecting to {database_url}"))?;

    northstack::migrate(&pool, &server::MIGRATOR)
        .await
        .context("applying database migrations")?;

    let run = pipeline::run_live_sync(&pool, mode, SyncRunTrigger::Cli).await?;

    println!(
        "sync finished: status={:?} mode={:?} departments={} people={} tenures={} agencies={} docs_inserted={} docs_updated={} chains={} enrichments={} errors={}",
        run.status,
        run.mode,
        run.departments_upserted,
        run.people_upserted,
        run.tenures_upserted,
        run.agencies_upserted,
        run.documents_inserted,
        run.documents_updated,
        run.chains_upserted,
        run.enrichments_created,
        run.enrichment_errors,
    );
    Ok(())
}
