//! RPC handlers for sync status, on-demand sync runs, and Opper batch polling.

use northstack::{Ctx, RpcError, RpcResult};

use super::db;
use super::jobs::{PollBatchesJob, RunSyncJob};
use super::pipeline;
use super::types::*;
use crate::AppState;

pub async fn list_runs(ctx: Ctx<AppState>, _input: ()) -> RpcResult<ListSyncRunsOutput> {
    let runs = db::list_sync_runs(&ctx.state.db, 20).await?;
    Ok(ListSyncRunsOutput { runs })
}

/// Env var holding the operator token required to start syncs and batch polls (which cost money).
pub const OPS_TOKEN_ENV: &str = "SYNC_ADMIN_TOKEN";

/// Syncs and AI batches spend API credits, so they need `Authorization: Bearer $SYNC_ADMIN_TOKEN`.
/// Fail-closed: without a configured token, only debug (development/test) builds may call them.
fn require_operator(ctx: &Ctx<AppState>) -> RpcResult<()> {
    let expected = std::env::var(OPS_TOKEN_ENV).ok();
    if is_authorized(
        expected.as_deref(),
        ctx.header("authorization"),
        cfg!(debug_assertions),
    ) {
        Ok(())
    } else {
        Err(RpcError::unauthorized(
            "Kräver operatörsnyckel (SYNC_ADMIN_TOKEN)",
        ))
    }
}

pub(crate) fn is_authorized(
    expected: Option<&str>,
    auth_header: Option<&str>,
    allow_when_unset: bool,
) -> bool {
    match expected.map(str::trim).filter(|t| !t.is_empty()) {
        None => allow_when_unset,
        Some(token) => auth_header
            .and_then(|h| h.strip_prefix("Bearer "))
            .is_some_and(|given| constant_time_eq(given.trim().as_bytes(), token.as_bytes())),
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub async fn trigger(ctx: Ctx<AppState>, input: TriggerSyncInput) -> RpcResult<TriggerSyncOutput> {
    require_operator(&ctx)?;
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
    require_operator(&ctx)?;
    let mut tx = northstack::db::begin(&ctx.state.db).await?;
    northstack::enqueue(&mut *tx, &PollBatchesJob).await?;
    tx.commit().await?;
    Ok(PollBatchesOutput { enqueued: true })
}

#[cfg(test)]
mod tests {
    use super::is_authorized;

    #[test]
    fn operator_token_is_required_when_configured() {
        assert!(is_authorized(Some("s3cret"), Some("Bearer s3cret"), false));
        assert!(!is_authorized(Some("s3cret"), Some("Bearer wrong"), true));
        assert!(!is_authorized(Some("s3cret"), None, true));
        assert!(!is_authorized(Some("s3cret"), Some("s3cret"), true));
        // Unset token: fail-closed in release builds, open in debug builds.
        assert!(!is_authorized(None, None, false));
        assert!(is_authorized(None, None, true));
        assert!(!is_authorized(Some("  "), None, false));
    }
}
