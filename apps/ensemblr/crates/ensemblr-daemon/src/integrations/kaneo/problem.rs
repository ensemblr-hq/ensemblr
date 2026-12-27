//! Shared tracker failures at protocol and control boundaries.
use crate::control::ops::workspace::trackers::Trouble;
use ensemblr_kaneo::KaneoError;
use ensemblr_protocol::{Failure, IntegrationsFailure, TrackerProblem};
/// Wraps the shared `tracker` code in the additive neutral refusal path.
pub(super) fn shared_failure(tracker: TrackerProblem) -> Failure {
    Failure::Integrations(IntegrationsFailure::Tracker { tracker })
}
/// Converts REST `error` to a shared tracker code without untrusted service text.
pub(super) fn failure(error: &KaneoError) -> Failure {
    shared_failure(match error {
        KaneoError::Address => TrackerProblem::AddressInvalid,
        KaneoError::Unauthorized => TrackerProblem::ReconnectRequired,
        KaneoError::RateLimited { .. } => TrackerProblem::RateLimited { reset_at_ms: None },
        KaneoError::SpecMismatch { .. } => TrackerProblem::SpecRefused,
        KaneoError::NotFound => TrackerProblem::NotFound,
        KaneoError::Http { status: 403 } => TrackerProblem::PermissionDenied,
        KaneoError::Http {
            status: 400 | 409 | 422,
        } => TrackerProblem::InvalidRequest,
        _ => TrackerProblem::Unreachable,
    })
}
/// Converts protocol `failure` into the frozen control refusal categories. How
/// long a rate limit lasts is the account's pacer's to say, so it names none.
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
            retry_after_s: None,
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
