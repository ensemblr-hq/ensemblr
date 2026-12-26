//! Shared tracker failures at protocol and control boundaries.
use crate::control::ops::workspace::linear::Trouble;
use ensemblr_kaneo::KaneoError;
use ensemblr_protocol::{Failure, IntegrationsFailure, TrackerProblem};
use std::time::Duration;
/// Wraps the shared `tracker` code in the additive neutral refusal path.
pub(super) fn shared_failure(tracker: TrackerProblem) -> Failure {
    Failure::Integrations(IntegrationsFailure::Tracker { tracker })
}
/// The longest wait an instance's `Retry-After` is believed for.
const MAX_RETRY_DELAY: Duration = Duration::from_hours(1);

/// Returns the time `delay` from now in ms since the epoch, `delay` capped at
/// [`MAX_RETRY_DELAY`].
fn reset_after(delay: Duration) -> i64 {
    let delay = i64::try_from(delay.min(MAX_RETRY_DELAY).as_millis()).unwrap_or(i64::MAX);
    chrono::Utc::now().timestamp_millis().saturating_add(delay)
}

/// Converts REST `error` to a shared tracker code without untrusted service text.
pub(super) fn failure(error: &KaneoError) -> Failure {
    shared_failure(match error {
        KaneoError::Address => TrackerProblem::AddressInvalid,
        KaneoError::Unauthorized => TrackerProblem::ReconnectRequired,
        KaneoError::RateLimited { retry_after } => TrackerProblem::RateLimited {
            reset_at_ms: retry_after.map(reset_after),
        },
        KaneoError::SpecMismatch { .. } => TrackerProblem::SpecRefused,
        KaneoError::NotFound => TrackerProblem::NotFound,
        KaneoError::Http { status: 403 } => TrackerProblem::PermissionDenied,
        KaneoError::Http { status: 400 | 422 } => TrackerProblem::InvalidRequest,
        _ => TrackerProblem::Unreachable,
    })
}
/// Converts protocol `failure` into the frozen control refusal categories.
pub(super) fn trouble(failure: &Failure) -> Trouble {
    match failure {
        Failure::Integrations(IntegrationsFailure::Tracker {
            tracker: TrackerProblem::ReconnectRequired,
        }) => Trouble::NotConnected,
        Failure::Integrations(IntegrationsFailure::Tracker {
            tracker: TrackerProblem::NotFound,
        }) => Trouble::NotFound,
        Failure::Integrations(IntegrationsFailure::Tracker {
            tracker: TrackerProblem::RateLimited { .. } | TrackerProblem::SyncPaused,
        }) => Trouble::RateLimited {
            retry_after_s: Some(60),
        },
        Failure::Integrations(IntegrationsFailure::Tracker {
            tracker: TrackerProblem::PermissionDenied,
        }) => Trouble::PermissionDenied,
        Failure::Integrations(IntegrationsFailure::Tracker {
            tracker:
                TrackerProblem::InvalidRequest
                | TrackerProblem::AddressInvalid
                | TrackerProblem::AssetHostRefused,
        }) => Trouble::InvalidRequest,
        _ => Trouble::Network,
    }
}

/// Returns whether `tracker` says only that the account's call budget is
/// spent: it passes by itself and the cache stays good.
pub(super) fn paced(tracker: TrackerProblem) -> bool {
    matches!(
        tracker,
        TrackerProblem::SyncPaused | TrackerProblem::RateLimited { .. }
    )
}

/// Returns the shared code carried by `failure`, defaulting service failures to Unreachable.
pub(super) fn code(failure: &Failure) -> TrackerProblem {
    match failure {
        Failure::Integrations(IntegrationsFailure::Tracker { tracker }) => *tracker,
        _ => TrackerProblem::Unreachable,
    }
}
