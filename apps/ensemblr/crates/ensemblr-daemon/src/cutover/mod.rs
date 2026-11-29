//! The one-time, read-first Release cutover from Ensemblr 0.2 (ADR 0127).

mod apply;
mod evidence;
mod running;
mod scan;

use std::sync::Arc;

use ensemblr_protocol::CutoverResponse;
use ensemblr_protocol::{CutoverFailure, CutoverRequest, Failure, Response};

use crate::shared::Shared;

pub(crate) use evidence::{pending, preserve_config};

/// Answers a client's cutover request from the daemon's places and records.
///
/// # Errors
///
/// Refuses developer builds, a live legacy app, unsafe or changed source
/// facts, and failed adoptions or receipt writes.
pub(crate) async fn handle(
    shared: &Arc<Shared>,
    request: CutoverRequest,
) -> Result<Response, Failure> {
    if !shared.config.product.is_release_build() {
        return Err(Failure::Cutover(CutoverFailure::WrongChannel {
            channel: shared.config.product.channel,
        }));
    }
    let _cutover = shared.cutover.lock().await;
    let scanning = Arc::clone(shared);
    let plan = tokio::task::spawn_blocking(move || {
        if running::legacy(&evidence::config_dir(&scanning.config)) {
            return Err(Failure::Cutover(CutoverFailure::LegacyRunning));
        }
        scan::plan(&scanning)
    })
    .await
    .map_err(|error| {
        tracing::error!(%error, "the cutover scan task failed");
        Failure::Internal
    })??;
    match request {
        CutoverRequest::DryRun => Ok(Response::Cutover(CutoverResponse::Plan { plan })),
        CutoverRequest::Apply { fingerprint } => {
            if plan.fingerprint != fingerprint {
                return Err(Failure::Cutover(CutoverFailure::StalePlan {
                    expected: fingerprint,
                    actual: plan.fingerprint,
                }));
            }
            let applied = apply::plan(shared, plan).await?;
            let recording = Arc::clone(shared);
            tokio::task::spawn_blocking(move || {
                let mut pending = recording.cutover_pending.blocking_lock();
                evidence::record_apply(&recording.config, fingerprint)?;
                *pending = false;
                Ok::<(), Failure>(())
            })
            .await
            .map_err(|error| {
                tracing::error!(%error, "the cutover receipt task failed");
                Failure::Internal
            })??;
            Ok(Response::Cutover(applied))
        }
    }
}
