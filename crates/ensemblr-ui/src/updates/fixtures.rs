//! Shared daemon snapshots for both apps' offline update scenes.

use ensemblr_base::build::{PackageManager, UpdatePolicy};
use ensemblr_base::update::{UpdateBlocked, UpdateProgress, UpdateSnapshot, UpdateState};

/// One state of the Update Settings section or Main window notice.
#[derive(Debug, Clone, Copy)]
pub enum Case {
    Idle,
    Off,
    Checking,
    Downloading,
    Ready,
    Installing,
    Failed,
    Retry,
    Blocked,
    Translocated,
    RolledBack,
    Unsupported,
    Developer,
    Nix,
    Homebrew,
}

impl Case {
    /// Constructs the local release snapshot used in this scene.
    #[must_use]
    pub fn snapshot(self) -> UpdateSnapshot {
        let version = || "3.2.1".to_owned();
        let policy = match self {
            Self::Developer => UpdatePolicy::Developer,
            Self::Nix => UpdatePolicy::ManagedExternally(PackageManager::Nix),
            Self::Homebrew => UpdatePolicy::ManagedExternally(PackageManager::Homebrew),
            _ => UpdatePolicy::SelfUpdating,
        };
        let state = match self {
            Self::Idle | Self::Off => UpdateState::Idle,
            Self::Checking => UpdateState::Checking,
            Self::Downloading => UpdateState::Downloading {
                progress: UpdateProgress {
                    downloaded: 48_000_000,
                    total: Some(100_000_000),
                },
            },
            Self::Ready | Self::Retry => UpdateState::Ready { version: version() },
            Self::Installing => UpdateState::Installing,
            Self::Failed => UpdateState::Failed {
                reason: "The application update failed. See the daemon log for details.".to_owned(),
            },
            Self::Blocked => UpdateState::Blocked {
                reason: UpdateBlocked::NotWritable,
                version: Some(version()),
                release_url: Some("https://example.invalid/releases/3.2.1".to_owned()),
            },
            Self::Translocated => UpdateState::Blocked {
                reason: UpdateBlocked::Translocated,
                version: Some(version()),
                release_url: None,
            },
            Self::RolledBack => UpdateState::RolledBack { version: version() },
            Self::Unsupported | Self::Developer | Self::Nix | Self::Homebrew => {
                UpdateState::Unsupported
            }
        };
        UpdateSnapshot {
            policy,
            automatic_updates: !matches!(self, Self::Off),
            state,
            last_install_error: matches!(self, Self::Retry).then(|| {
                "The application update failed. See the daemon log for details.".to_owned()
            }),
        }
    }
}
