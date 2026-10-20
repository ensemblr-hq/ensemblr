//! Permission prompts, why they asked and how they ended, as the log writes
//! them down (ADR 0083).

use concierge_core::AskReason;
use serde::{Deserialize, Serialize};

use crate::event::PermissionOutcome;

/// Why a Task asked. A reason a newer Concierge wrote reads as
/// [`StoredAskReason::Unknown`], and the prompt it belongs to is left out
/// of the history rather than shown with the wrong reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredAskReason {
    ApprovalMode,
    PermanentDelete,
    OutsideAccessLevel,
    ConnectorAsksFirst,
    #[serde(other)]
    Unknown,
}

/// How a prompt ended. One a newer Concierge wrote reads as
/// [`StoredPermissionOutcome::Unknown`], and the prompt is left out like
/// one with an unknown reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredPermissionOutcome {
    Allowed,
    AllowedForTask,
    Denied,
    Withdrawn,
    #[serde(other)]
    Unknown,
}

impl StoredAskReason {
    pub(super) const fn from_reason(reason: AskReason) -> Self {
        match reason {
            AskReason::ApprovalMode => Self::ApprovalMode,
            AskReason::PermanentDelete => Self::PermanentDelete,
            AskReason::OutsideAccessLevel => Self::OutsideAccessLevel,
            AskReason::ConnectorAsksFirst => Self::ConnectorAsksFirst,
        }
    }

    pub(super) const fn to_reason(self) -> Option<AskReason> {
        Some(match self {
            Self::ApprovalMode => AskReason::ApprovalMode,
            Self::PermanentDelete => AskReason::PermanentDelete,
            Self::OutsideAccessLevel => AskReason::OutsideAccessLevel,
            Self::ConnectorAsksFirst => AskReason::ConnectorAsksFirst,
            Self::Unknown => return None,
        })
    }
}

impl StoredPermissionOutcome {
    pub(super) const fn from_outcome(outcome: PermissionOutcome) -> Self {
        match outcome {
            PermissionOutcome::Allowed => Self::Allowed,
            PermissionOutcome::AllowedForTask => Self::AllowedForTask,
            PermissionOutcome::Denied => Self::Denied,
            PermissionOutcome::Withdrawn => Self::Withdrawn,
        }
    }

    pub(super) const fn to_outcome(self) -> Option<PermissionOutcome> {
        Some(match self {
            Self::Allowed => PermissionOutcome::Allowed,
            Self::AllowedForTask => PermissionOutcome::AllowedForTask,
            Self::Denied => PermissionOutcome::Denied,
            Self::Withdrawn => PermissionOutcome::Withdrawn,
            Self::Unknown => return None,
        })
    }
}
