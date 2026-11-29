//! What the caller gives the updater, and what the updater hands back.

use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::download::Progress;
use crate::feed::FeedDocument;
use crate::source::Source;
use crate::target::{App, Target};
use crate::verify::RELEASE_PUBLIC_KEY;

/// Everything the updater needs to know about the running app. It knows
/// nothing else about it: no ids, no UI, no daemon.
///
/// The release source, the public key and the macOS requirement are the
/// trust anchors. They have defaults the product uses and can't be set
/// outside this crate, except by the `test-support` feature's builder.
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
    pub(crate) source: Source,
    pub(crate) public_key: String,
    #[cfg(target_os = "macos")]
    pub(crate) requirement: Option<String>,
}

impl Config {
    /// A configuration with GitHub as the source, the built-in public key and
    /// the running app's own designated requirement.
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
            #[cfg(target_os = "macos")]
            requirement: None,
        }
    }

    /// The same configuration reading releases from `source`.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn with_source(mut self, source: Source) -> Self {
        self.source = source;
        self
    }

    /// The same configuration checking signatures against `public_key`.
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn with_public_key(mut self, public_key: &str) -> Self {
        public_key.clone_into(&mut self.public_key);
        self
    }

    /// The same configuration requiring a staged bundle to meet `requirement`
    /// instead of the running app's own designated requirement. macOS only:
    /// Linux has no such check.
    #[cfg(all(target_os = "macos", any(test, feature = "test-support")))]
    #[must_use]
    pub fn with_requirement(mut self, requirement: &str) -> Self {
        self.requirement = Some(requirement.to_owned());
        self
    }
}

/// What [`Updater::download`](crate::Updater::download) is doing, as it tells
/// its callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Fetching the artifact.
    Downloading(Progress),
    /// Hashing the artifact against its signature; called about once per
    /// mebibyte.
    Verifying,
    /// About to unpack and check the artifact, which can't be stopped once
    /// it starts.
    Unpacking,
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
    /// The newest release was installed before and rolled back because its
    /// daemon didn't start. It is not offered again; the next release is.
    RolledBack {
        /// The version that was rolled back.
        version: Version,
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
    /// staging folder. [`Updater::begin_install`](crate::Updater::begin_install)
    /// refuses any path but the one the version calls for.
    #[serde(with = "crate::marker::unix_path")]
    pub path: PathBuf,
}
