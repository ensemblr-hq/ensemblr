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
    /// A request failed. A GitHub rate limit is
    /// [`FetchError::RateLimited`].
    #[error(transparent)]
    Fetch(#[from] FetchError),
    /// The download failed, or the staging folder isn't usable.
    #[error(transparent)]
    Download(#[from] DownloadError),
    /// The artifact isn't trusted: unsigned, wrongly signed, signed for
    /// another asset or altered.
    #[error(transparent)]
    Verify(#[from] VerifyError),
    /// The copy can't be replaced, and the person is told why.
    #[error(transparent)]
    Blocked(#[from] Blocked),
    /// The swap failed.
    #[error(transparent)]
    Swap(SwapError),
    /// The copies were exchanged, then verification, sync or settlement failed.
    /// The marker stays, and the next start settles the install.
    #[error("the update transaction failed after the exchange: {0}")]
    AfterExchange(#[source] Box<UpdateError>),
    /// The install volume cannot exchange the two copies atomically.
    #[error("the install volume does not support an atomic exchange")]
    SwapUnsupported,
    /// The installed daemon cannot report its version and formats.
    #[error("installed daemon self-check failed: {0}")]
    InstalledSelfCheck(#[source] std::io::Error),
    /// The staged daemon could not start or report the requested version.
    #[error("staged daemon self-check failed: {0}")]
    SelfCheck(#[source] std::io::Error),
    /// The unpacked bundle isn't the running app's to install.
    #[cfg(target_os = "macos")]
    #[error(transparent)]
    Mac(#[from] crate::mac::MacError),
    /// The caller's callback asked to stop. Nothing is left staged.
    #[error("the update was cancelled")]
    Cancelled,
    /// This release was installed before and rolled back because its daemon
    /// didn't start, so it isn't staged again.
    #[error("version {version} was rolled back and is not offered again")]
    RolledBack {
        /// The version that was rolled back.
        version: String,
    },
    /// The release isn't newer than the running version: a downgrade or the
    /// same version.
    #[error("{candidate} is not newer than {current}")]
    NotNewer {
        /// The running version.
        current: String,
        /// The version offered.
        candidate: String,
    },
    /// The staged update is gone, isn't where this version's update is
    /// staged, is a symlink or is no longer newer than the running version.
    #[error("there is no staged update to install")]
    NothingStaged,
    /// A format-changing install had a missing file and was released for a fresh download.
    #[error("the unfinished update was retired because a staged file was missing")]
    ForwardRetired,
    /// An update download already owns the download directory.
    #[error("another update download is running")]
    DownloadPending,
    /// An earlier install's marker is still in the staging folder: that swap
    /// is in flight.
    #[error("another install is pending")]
    InstallPending,
    /// The marker no longer belongs to this install. Nothing was swapped.
    #[error("the install was settled by someone else before it was committed")]
    InstallSuperseded,
    /// The installed copy changed while it was being examined.
    #[error("the installed copy changed during the update check; restart the app before updating")]
    RunningCopyChanged,
    /// The install path has no file name, so there is nothing to keep a
    /// backup of.
    #[error("the install path has no file name")]
    BadInstallPath,
    /// The record of the staged update couldn't be made.
    #[error("couldn't record the staged update: {0}")]
    Record(#[from] serde_json::Error),
    /// A file in the staging folder couldn't be read or written.
    #[error("staging folder: {0}")]
    Io(#[from] std::io::Error),
    /// A macOS update can't be staged on Linux.
    #[error("updates for {0} can't be staged on this system")]
    Unsupported(crate::target::Target),
}

impl UpdateError {
    /// Whether the copies were already exchanged, so the old daemon has to
    /// stop and let the next start settle the install.
    #[must_use]
    pub fn after_exchange(&self) -> bool {
        matches!(
            self,
            Self::AfterExchange(_) | Self::Swap(SwapError::Durability { .. })
        )
    }
}

impl From<SwapError> for UpdateError {
    /// Lifts a swap error, exposing unsupported exchanges to the caller.
    fn from(error: SwapError) -> Self {
        match error {
            SwapError::Unsupported => Self::SwapUnsupported,
            other => Self::Swap(other),
        }
    }
}
