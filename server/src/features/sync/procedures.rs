//! RPC handlers for sync status, on-demand sync runs, and Opper batch polling.

use northstack::{Ctx, RpcResult};

use super::db;
use super::jobs::{PollBatchesJob, RunSyncJob};
use super::pipeline;
use super::types::*;
use crate::AppState;

pub async fn list_runs(ctx: Ctx<AppState>, _input: ()) -> RpcResult<ListSyncRunsOutput> {
    let runs = db::list_sync_runs(&ctx.state.db, 20).await?;
    Ok(ListSyncRunsOutput { runs })
}

pub async fn trigger(ctx: Ctx<AppState>, input: TriggerSyncInput) -> RpcResult<TriggerSyncOutput> {
    let mode = input.mode.unwrap_or_else(pipeline::mode_from_env);
    let mut tx = northstack::db::begin(&ctx.state.db).await?;
    northstack::enqueue(
        &mut *tx,
        &RunSyncJob {
            mode,
            trigger: SyncRunTrigger::Rpc,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(TriggerSyncOutput {
        enqueued: true,
        mode,
    })
}

pub async fn poll_batches(ctx: Ctx<AppState>, _input: ()) -> RpcResult<PollBatchesOutput> {
    let mut tx = northstack::db::begin(&ctx.state.db).await?;
    northstack::enqueue(&mut *tx, &PollBatchesJob).await?;
    tx.commit().await?;
    Ok(PollBatchesOutput { enqueued: true })
}
