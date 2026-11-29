//! The one-time, read-first Release cutover from Ensemblr 0.2 (ADR 0127).

#[cfg(target_os = "linux")]
mod apply;
#[cfg(target_os = "linux")]
mod running;
#[cfg(target_os = "linux")]
mod scan;

use std::sync::Arc;

#[cfg(target_os = "linux")]
use ensemblr_protocol::CutoverResponse;
use ensemblr_protocol::{CutoverFailure, CutoverRequest, Failure, Response};

use crate::shared::Shared;

/// Scans or applies exactly the plan a client reviewed.
#[cfg(target_os = "linux")]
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
        if running::legacy(&scanning.config.places.config_dir) {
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
            apply::plan(shared, plan).await.map(Response::Cutover)
        }
    }
}

/// Non-Linux builds keep the wire stable but do not inspect native places.
#[cfg(not(target_os = "linux"))]
pub(crate) fn handle(
    shared: &Arc<Shared>,
    _request: CutoverRequest,
) -> std::future::Ready<Result<Response, Failure>> {
    let failure = if shared.config.product.is_release_build() {
        CutoverFailure::UnsupportedPlatform
    } else {
        CutoverFailure::WrongChannel {
            channel: shared.config.product.channel,
        }
    };
    std::future::ready(Err(Failure::Cutover(failure)))
}

#[cfg(all(test, not(target_os = "linux")))]
mod tests {
    use ensemblr_core::paths::Places;
    use ensemblr_core::product::{Channel, Product, UpdatePolicy};

    use super::*;
    use crate::config::Config;

    #[tokio::test]
    async fn a_release_build_is_unsupported_and_a_developer_build_is_refused_off_linux() {
        for (update_policy, expected) in [
            (
                UpdatePolicy::SelfUpdating,
                CutoverFailure::UnsupportedPlatform,
            ),
            (
                UpdatePolicy::Developer,
                CutoverFailure::WrongChannel {
                    channel: Channel::Release,
                },
            ),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let mut config = Config::new(Places::under(temp.path()));
            config.product = Product {
                channel: Channel::Release,
                update_policy,
            };
            let shared = Shared::open(config).unwrap();

            assert_eq!(
                handle(&shared, CutoverRequest::DryRun).await,
                Err(Failure::Cutover(expected))
            );

            shared.close();
        }
    }
}
