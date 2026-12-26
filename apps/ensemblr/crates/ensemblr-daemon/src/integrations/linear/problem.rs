//! Why one account couldn't answer, as every reader of it needs it: the
//! wire's failure, a narrowed read's problem, the control port's trouble.

use ensemblr_core::integrations::LinearAccountId;
use ensemblr_linear::LinearError;
use ensemblr_protocol::{Failure, IntegrationsFailure, TrackerProblem};

use crate::control::ops::workspace::trackers::Trouble;

/// Why an account couldn't answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Problem {
    /// A refused pair is waiting for a Fleet member.
    WaitingForFleet,
    /// No Linear here: no account, or no Linear configured.
    NotConnected,
    /// Its refresh token was refused.
    ReconnectRequired,
    /// Linear limits its requests.
    RateLimited {
        /// When the limit resets, ms since the epoch.
        reset_at_ms: Option<i64>,
    },
    /// Linear refused it the call.
    PermissionDenied,
    /// Linear refused a value of the call.
    Invalid,
    /// What was named isn't there.
    NotFound,
    /// Linear couldn't be reached, or answered nonsense.
    Unreachable,
}

impl Problem {
    /// What `error`, from a call that may already have refreshed once,
    /// means.
    pub(crate) const fn of(error: LinearError) -> Self {
        match error {
            LinearError::RateLimited { reset_at_ms } => Self::RateLimited { reset_at_ms },
            LinearError::Authentication | LinearError::InvalidGrant => Self::ReconnectRequired,
            LinearError::Forbidden | LinearError::Denied => Self::PermissionDenied,
            LinearError::Invalid => Self::Invalid,
            LinearError::NotFound => Self::NotFound,
            LinearError::Unreachable | LinearError::Http { .. } | LinearError::Malformed => {
                Self::Unreachable
            }
        }
    }

    /// A narrowed read's word for it.
    pub(crate) const fn linear(self) -> TrackerProblem {
        match self {
            Self::WaitingForFleet => TrackerProblem::WaitingForFleet,
            Self::NotConnected | Self::ReconnectRequired => TrackerProblem::ReconnectRequired,
            Self::RateLimited { reset_at_ms } => TrackerProblem::RateLimited { reset_at_ms },
            Self::PermissionDenied => TrackerProblem::PermissionDenied,
            Self::Invalid | Self::NotFound | Self::Unreachable => TrackerProblem::Unreachable,
        }
    }

    /// The wire's failure for it, about `account` and `issue` (an id, an
    /// identifier or nothing).
    pub(crate) fn failure(self, account: LinearAccountId, issue: &str) -> Failure {
        Failure::Integrations(match self {
            Self::WaitingForFleet => IntegrationsFailure::LinearWaitingForFleet { account },
            Self::NotConnected => IntegrationsFailure::LinearNotConnected,
            Self::ReconnectRequired => IntegrationsFailure::LinearReconnectRequired { account },
            Self::RateLimited { reset_at_ms } => {
                IntegrationsFailure::LinearRateLimited { reset_at_ms }
            }
            Self::PermissionDenied => IntegrationsFailure::LinearPermissionDenied,
            Self::Invalid => IntegrationsFailure::LinearInvalid {
                field: "input".to_owned(),
            },
            Self::NotFound => IntegrationsFailure::LinearNotFound {
                issue: issue.to_owned(),
            },
            Self::Unreachable => IntegrationsFailure::LinearUnreachable,
        })
    }

    /// The control port's word for it.
    pub(crate) fn trouble(self) -> Trouble {
        match self {
            Self::WaitingForFleet | Self::NotConnected | Self::ReconnectRequired => {
                Trouble::NotConnected
            }
            Self::RateLimited { reset_at_ms } => Trouble::RateLimited {
                retry_after_s: reset_at_ms.and_then(|reset| {
                    u64::try_from((reset - super::now_ms()).max(0) / 1000 + 1).ok()
                }),
            },
            Self::PermissionDenied => Trouble::PermissionDenied,
            Self::Invalid => Trouble::InvalidRequest,
            Self::NotFound => Trouble::NotFound,
            Self::Unreachable => Trouble::Network,
        }
    }
}
