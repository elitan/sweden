//! API types for the sync feature. Row types come from `crate::db`.

pub use crate::db::{AiBatch, AiBatchStatus, SyncRun, SyncRunMode, SyncRunStatus, SyncRunTrigger};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TriggerSyncInput {
    /// Sync scope: `sample` (fast subset) or `full`. Defaults to `sample`.
    #[serde(default)]
    #[ts(optional)]
    pub mode: Option<SyncRunMode>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TriggerSyncOutput {
    pub enqueued: bool,
    pub mode: SyncRunMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PollBatchesOutput {
    pub enqueued: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ListSyncRunsOutput {
    pub runs: Vec<SyncRun>,
}
