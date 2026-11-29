//! The one error the [`crate::Updater`] returns, with a typed cause.

use crate::download::DownloadError;
use crate::feed::FeedError;
use crate::fetch::FetchError;
use crate::preflight::Blocked;
use crate::release::ReleaseError;
use crate::swap::SwapError;
use crate::verify::VerifyError;
use crate::version::VersionError;

/// What an updater call fails with.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The running version isn't strict semver.
    #[error(transparent)]
    Version(#[from] VersionError),
    /// The release list couldn't be used.
    #[error(transparent)]
    Release(#[from] ReleaseError),
    /// The feed document is missing, malformed or points elsewhere.
    #[error(transparent)]
    Feed(#[from] FeedError),
    /// A request failed.
    #[error(transparent)]
    Fetch(#[from] FetchError),
    /// The download failed, or the staging folder isn't usable.
    #[error(transparent)]
    Download(#[from] DownloadError),
    /// The artifact isn't trusted: unsigned, wrongly signed or altered.
    #[error(transparent)]
    Verify(#[from] VerifyError),
    /// The copy can't be replaced, and the person is told why.
    #[error(transparent)]
    Blocked(#[from] Blocked),
    /// The swap failed.
    #[error(transparent)]
    Swap(#[from] SwapError),
    /// The unpacked bundle isn't the running app's to install.
    #[cfg(target_os = "macos")]
    #[error(transparent)]
    Mac(#[from] crate::mac::MacError),
    /// This platform has no updater: the release ships macOS and Linux, and
    /// a macOS target can't be staged on Linux.
    #[error("updates for {0} can't be staged on this system")]
    Unsupported(crate::target::Target),
    /// The release isn't newer than the running version: a downgrade or the
    /// same version.
    #[error("{candidate} is not newer than {current}")]
    NotNewer {
        /// The running version.
        current: String,
        /// The version offered.
        candidate: String,
    },
    /// The staged update is gone, moved out of the staging folder or no
    /// longer newer than the running version.
    #[error("there is no staged update to install")]
    NothingStaged,
    /// A file in the staging folder couldn't be read or written.
    #[error("staging folder: {0}")]
    Io(#[from] std::io::Error),
}
