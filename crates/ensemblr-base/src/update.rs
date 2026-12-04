//! Update state and operations shared by both daemon protocols.

use crate::build::UpdatePolicy;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct UpdateSnapshot {
    pub policy: UpdatePolicy,
    pub automatic_updates: bool,
    pub state: UpdateState,
    /// The last failed install when a verified version can still be retried.
    #[cfg_attr(
        feature = "serde",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub last_install_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
pub enum UpdateBlocked {
    Translocated,
    NotWritable,
    OtherVolume,
    SwapUnsupported,
    /// The running AppImage was unpacked instead of mounted.
    ExtractedAppImage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "state", rename_all = "snake_case"))]
pub enum UpdateState {
    Idle,
    Checking,
    Downloading {
        progress: UpdateProgress,
    },
    Ready {
        version: String,
    },
    Installing,
    Failed {
        reason: String,
    },
    Blocked {
        reason: UpdateBlocked,
        version: Option<String>,
        release_url: Option<String>,
    },
    RolledBack {
        version: String,
    },
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "action", rename_all = "snake_case"))]
pub enum UpdateRequest {
    /// Return the current snapshot, waiting briefly if it equals `after`.
    Watch {
        after: Option<Box<UpdateSnapshot>>,
    },
    SetAutomatic {
        enabled: bool,
    },
    /// Check the feed now, for the user, and return the snapshot the check left.
    Check,
    Restart {
        version: String,
        /// The most running work items the user approved interrupting.
        approved: u32,
    },
    Defer {
        version: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(feature = "serde", serde(tag = "result", rename_all = "snake_case"))]
pub enum UpdateRestart {
    Accepted,
    TurnsRunning { count: usize },
    Stale,
    Unavailable,
    Failed { reason: String },
}
