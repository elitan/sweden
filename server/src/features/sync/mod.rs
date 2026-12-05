//! Automated data ingestion, legislative chain linking, and Opper.ai enrichment.

pub mod adapters;
pub mod chain_linker;
pub mod db;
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
}

pub fn jobs() -> Jobs<AppState> {
    Jobs::new().register(jobs::run_sync)
}

pub fn cron() -> Cron {
    // Runs every 6 hours (00:00, 06:00, 12:00, 18:00 UTC) respecting SYNC_MODE env var.
    Cron::new().add("sync.every_6h", "0 0 */6 * * *", |_at| jobs::RunSyncJob {
        mode: pipeline::mode_from_env(),
        trigger: SyncRunTrigger::Cron,
    })
}
