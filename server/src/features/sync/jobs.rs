//! Background jobs and UTC cron schedules for automated sync and Opper.ai batch polling.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use tracing::info;

use crate::AppState;
use crate::db::{SyncRunMode, SyncRunTrigger};
use crate::features::sync::batch::{self, OpperBatchClient};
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

#[derive(Debug, Serialize, Deserialize)]
pub struct PollBatchesJob;

impl northstack::Job for PollBatchesJob {
    const KIND: &'static str = "sync.poll_batches";
    const MAX_ATTEMPTS: i32 = 3;
    const TIMEOUT: Duration = Duration::from_secs(180);
}

pub async fn poll_batches(state: AppState, _job: PollBatchesJob) -> anyhow::Result<()> {
    let Some(client) = OpperBatchClient::from_env() else {
        return Ok(());
    };
    let report = batch::poll_and_apply_active_batches(&state.db, &client).await?;
    if report.batches_polled > 0 {
        info!(
            polled = report.batches_polled,
            completed = report.batches_completed,
            applied = report.enrichments_applied,
            "polled Opper.ai /v3/batches jobs"
        );
    }
    Ok(())
}
