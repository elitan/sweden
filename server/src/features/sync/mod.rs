//! Automated data ingestion, legislative chain linking, and Opper.ai sync/batch enrichment.

pub mod adapters;
pub mod batch;
pub mod chain_linker;
pub mod db;
pub mod doc_text;
pub mod enrichment;
pub mod jobs;
pub mod pipeline;
mod procedures;
pub mod slug;
pub mod types;

use crate::AppState;
use crate::db::SyncRunTrigger;
use northstack::{Cron, Jobs, Rpc};

pub fn rpc() -> Rpc<AppState> {
    Rpc::new()
        .query("sync.listRuns", procedures::list_runs)
        .mutation("sync.trigger", procedures::trigger)
        .mutation("sync.pollBatches", procedures::poll_batches)
}

pub fn jobs() -> Jobs<AppState> {
    Jobs::new()
        .register(jobs::run_sync)
        .register(jobs::poll_batches)
}

pub fn cron() -> Cron {
    Cron::new()
        // Runs every 6 hours (00:00, 06:00, 12:00, 18:00 UTC) respecting SYNC_MODE env var.
        .add("sync.every_6h", "0 0 */6 * * *", |_at| jobs::RunSyncJob {
            mode: pipeline::mode_from_env(),
            trigger: SyncRunTrigger::Cron,
        })
        // Polls any in-flight Opper.ai /v3/batches jobs every 15 minutes and persists completed results.
        .add("sync.poll_batches_15m", "0 */15 * * * *", |_at| {
            jobs::PollBatchesJob
        })
}
