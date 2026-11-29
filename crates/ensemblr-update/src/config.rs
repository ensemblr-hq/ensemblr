//! What the caller gives the updater, and what the updater hands back.

use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::feed::FeedDocument;
use crate::source::Source;
use crate::target::{App, Target};
use crate::verify::RELEASE_PUBLIC_KEY;
use crate::watchdog::WatchdogArgs;

/// Everything the updater needs to know about the running app. It knows
/// nothing else about it: no ids, no UI, no daemon.
#[derive(Debug, Clone)]
pub struct Config {
    /// Which app is updating.
    pub app: App,
    /// The running version, strict semver without a `v`.
    pub current_version: String,
    /// The platform and architecture the running build is for.
    pub target: Target,
    /// The running app: its `.app` bundle on macOS, its AppImage file on
    /// Linux.
    pub install_path: PathBuf,
    /// A folder the updater owns, on the same volume as `install_path`, for
    /// downloads, the unpacked bundle, the backup and the marker.
    pub staging_dir: PathBuf,
    /// Where the releases are. GitHub's, except in tests.
    pub source: Source,
    /// The minisign public key artifacts are checked against.
    /// [`RELEASE_PUBLIC_KEY`], except in tests.
    pub public_key: String,
    /// The requirement a staged bundle has to meet on macOS. `None` is the
    /// running app's own designated requirement, which is what an app wants;
    /// a test sets one because an ad-hoc fixture's own requirement is its
    /// hash.
    pub requirement: Option<String>,
}

impl Config {
    /// A configuration with GitHub as the source, the built-in public key and
    /// the running app's own requirement.
    #[must_use]
    pub fn new(
        app: App,
        current_version: &str,
        target: Target,
        install_path: &Path,
        staging_dir: &Path,
    ) -> Self {
        Self {
            app,
            current_version: current_version.to_owned(),
            target,
            install_path: install_path.to_owned(),
            staging_dir: staging_dir.to_owned(),
            source: Source::github(),
            public_key: RELEASE_PUBLIC_KEY.to_owned(),
            requirement: None,
        }
    }
}

/// What a check found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// The release list hasn't changed since the `ETag` that was sent.
    NotModified,
    /// The newest release is the running version or older.
    UpToDate {
        /// The list's `ETag`, to send with the next check.
        etag: Option<String>,
    },
    /// A newer release is out.
    Available(Available),
}

/// A newer release, checked as far as its feed document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Available {
    /// The release's version.
    pub version: Version,
    /// The feed document, whose `url` is the artifact.
    pub feed: FeedDocument,
    /// The release list's `ETag`. Keep it only once the update is staged:
    /// sending it earlier would answer the next check with `NotModified`
    /// and lose this one.
    pub etag: Option<String>,
}

/// An update that is downloaded, verified and ready to install.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Staged {
    /// The version it holds.
    pub version: String,
    /// The new `.app` bundle on macOS, or the new AppImage on Linux, in the
    /// staging folder.
    pub path: PathBuf,
}

/// A swap that has happened. The new copy is at the install path and the
/// old one in the backup, until the watchdog hears from the new daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Where the old copy is. Run the watchdog from the binary in it.
    pub backup: PathBuf,
    /// What to pass [`crate::watchdog::spawn`].
    pub watchdog: WatchdogArgs,
}
