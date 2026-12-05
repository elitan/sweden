//! Background job and 6-hour UTC cron schedule for automated data sync.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::AppState;
use crate::db::{SyncRunMode, SyncRunTrigger};
use crate::features::sync::pipeline;

#[derive(Debug, Serialize, Deserialize)]
pub struct RunSyncJob {
    pub mode: SyncRunMode,
    pub trigger: SyncRunTrigger,
}

impl northstack::Job for RunSyncJob {
    const KIND: &'static str = "sync.run";
    const MAX_ATTEMPTS: i32 = 3;
    const TIMEOUT: Duration = Duration::from_secs(600);
}

pub async fn run_sync(state: AppState, job: RunSyncJob) -> anyhow::Result<()> {
    let run = pipeline::run_live_sync(&state.db, job.mode, job.trigger).await?;
    info!(run_id = %run.id, status = ?run.status, "background sync job completed");
    Ok(())
}
