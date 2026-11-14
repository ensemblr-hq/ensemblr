//! What spans two Environments (ADR 0189, 0193). Daemons never talk to each
//! other, so whatever needs two is the client's, with two [`Client`]s in
//! hand. Here rather than in the app, it is tested against two real daemons
//! without GPUI, and the CLI can reach it later.
//!
//! Part B0 fixes the signatures; each body returns
//! [`AcrossError::NotBuilt`] until part B4 fills it in.
#![expect(
    clippy::unused_async,
    reason = "part B0's stubs; part B4's bodies await the two clients"
)]

use ensemblr_core::WorkspaceId;
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_protocol::settings::CloneLine;
use ensemblr_protocol::{LinearAccountInfo, NewWorkspace, ProjectInfo, WorkspaceSummary};

use crate::client::Client;
use crate::error::ClientError;

/// Why something across two Environments didn't happen.
#[derive(Debug, thiserror::Error)]
pub enum AcrossError {
    /// One of the two Environments failed.
    #[error(transparent)]
    Client(#[from] ClientError),
    /// The Workspace got a message or a change since the app looked.
    #[error("the Workspace isn't empty any more")]
    Touched,
    /// The Project has no `origin`, so it can't be cloned to another
    /// Environment.
    #[error("the Project has no remote")]
    NoRemote,
    /// Part B4 hasn't built this yet; it removes this variant.
    #[error("not built yet")]
    NotBuilt,
}

/// What [`copy_settings`] wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsCopied {
    /// How many values.
    pub count: usize,
    /// The target's config revision after the write.
    pub revision: u64,
}

/// The target's clone of the Project with `origin`, cloning it first and
/// passing each line of the clone's progress to `log`.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn ensure_project(
    to: &Client,
    origin: &str,
    origin_url: &str,
    log: impl FnMut(CloneLine) + Send,
) -> Result<ProjectInfo, AcrossError> {
    let _ = (to, origin, origin_url, log);
    Err(AcrossError::NotBuilt)
}

/// The picker: creates `new` on `to`, then deletes `workspace` on `from` if
/// it is still untouched. On any failure before the delete, nothing on
/// `from` changes, and what `to` had made is deleted.
///
/// # Errors
///
/// [`AcrossError::Touched`] when `workspace` got a message or a change since
/// the app looked; [`AcrossError::Client`] when either Environment fails.
pub async fn recreate_on(
    from: &Client,
    workspace: WorkspaceId,
    to: &Client,
    new: NewWorkspace,
) -> Result<WorkspaceSummary, AcrossError> {
    let _ = (from, workspace, to, new);
    Err(AcrossError::NotBuilt)
}

/// "Copy settings to…": every [`ensemblr_core::config::copy::copyable`]
/// value the user set on `from`, in one `patch_config` on `to`.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_settings(from: &Client, to: &Client) -> Result<SettingsCopied, AcrossError> {
    let _ = (from, to);
    Err(AcrossError::NotBuilt)
}

/// Copies an Infisical account: `ExportSignIn` on `from`,
/// `InfisicalAddAccount` on `to`.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_infisical(
    from: &Client,
    account: InfisicalAccountId,
    to: &Client,
) -> Result<(), AcrossError> {
    let _ = (from, account, to);
    Err(AcrossError::NotBuilt)
}

/// Copies `gh`'s token: `ExportSignIn { Gh }` on `from`, `ImportGhToken` on
/// `to`.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_gh(from: &Client, to: &Client) -> Result<(), AcrossError> {
    let _ = (from, to);
    Err(AcrossError::NotBuilt)
}

/// A Linear sign-in for `to` with the browser on this Machine: `own` binds
/// the callback, `to` runs PKCE, and `open_url` opens Linear's page.
///
/// # Errors
///
/// [`AcrossError::Client`] when an Environment fails, the user denies, or
/// the callback times out.
pub async fn linear_sign_in_for(
    own: &Client,
    to: &Client,
    open_url: impl FnOnce(&str) + Send,
) -> Result<LinearAccountInfo, AcrossError> {
    let _ = (own, to, open_url);
    Err(AcrossError::NotBuilt)
}
