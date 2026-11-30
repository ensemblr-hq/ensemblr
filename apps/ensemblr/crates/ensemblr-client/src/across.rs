//! What spans two Environments (ADR 0189, 0193). Daemons never talk to each
//! other, so whatever needs two is the client's, with two [`Client`]s in
//! hand. Here rather than in the app, it is tested against two real daemons
//! without GPUI, and the CLI can reach it later.

use ensemblr_core::WorkspaceId;
use ensemblr_core::config::copy::copyable;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::resolve::Source;
use ensemblr_core::integrations::InfisicalAccountId;
use ensemblr_core::workspace::Lifecycle;
use ensemblr_protocol::settings::CloneLine;
use ensemblr_protocol::{
    LinearAccountInfo, LinearRelay, NewWorkspace, ProjectInfo, SignInExport, SignInRef, WorkState,
    WorkspaceSummary,
};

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
}

/// What [`copy_settings`] wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettingsCopied {
    /// How many values.
    pub count: usize,
    /// The target's config revision after the write.
    pub revision: u64,
}

/// The target's Project with `origin`. If it is unregistered, asks the
/// target to adopt or clone `origin_url`, passing clone progress to `log`.
///
/// # Errors
///
/// [`AcrossError::NoRemote`] when `origin_url` is empty;
/// [`AcrossError::Client`] when either Environment fails.
pub async fn ensure_project(
    to: &Client,
    origin: &str,
    origin_url: &str,
    log: impl FnMut(CloneLine) + Send,
) -> Result<ProjectInfo, AcrossError> {
    let projects = to.list_projects().await?;
    if let Some(found) = projects
        .into_iter()
        .find(|project| project.origin.as_deref() == Some(origin))
    {
        return Ok(found);
    }
    if origin_url.is_empty() {
        return Err(AcrossError::NoRemote);
    }
    Ok(to
        .clone_project_logged(origin_url.to_owned(), None, log)
        .await?)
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
    require_untouched(from, workspace).await?;
    let made = to.create_workspace(new).await?.summary;
    let swapped = async {
        from.delete_untouched_workspace(workspace)
            .await
            .map_err(|error| match error {
                ClientError::Daemon(ensemblr_protocol::Failure::WorkspaceTouched { .. }) => {
                    AcrossError::Touched
                }
                other => AcrossError::Client(other),
            })?;
        Ok::<(), AcrossError>(())
    }
    .await;
    if let Err(error) = swapped {
        // Best effort: the original is what matters, and it is as it was.
        let _ = to.delete_untouched_workspace(made.id).await;
        return Err(error);
    }
    Ok(made)
}

/// ADR 0189's rule on the daemon's own answer: live and ready, no Session
/// ever opened in it, no changed file and no commit. (The app adds its
/// `opening` tabs.)
async fn require_untouched(from: &Client, workspace: WorkspaceId) -> Result<(), AcrossError> {
    let now = from.subscribe_workspaces().await?;
    let untouched = now
        .workspaces()
        .iter()
        .find(|summary| summary.id == workspace)
        .is_some_and(|summary| {
            summary.lifecycle == Lifecycle::Live
                && summary.state == WorkState::Ready
                && summary
                    .changes
                    .as_ref()
                    .is_none_or(|changes| changes.files == 0 && changes.ahead == 0)
        })
        && !now
            .sessions()
            .iter()
            .any(|session| session.workspace == workspace);
    if untouched {
        Ok(())
    } else {
        Err(AcrossError::Touched)
    }
}

/// "Copy settings to…": every [`ensemblr_core::config::copy::copyable`]
/// value the user set on `from`, in one `patch_config` on `to`. A value the
/// target's `managed.locked` locks is left out, as the daemon would refuse
/// the whole patch for it.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_settings(from: &Client, to: &Client) -> Result<SettingsCopied, AcrossError> {
    let source = from.subscribe_config().await?;
    let target = to.subscribe_config().await?;
    let locked = &target.current().values;
    let changes: Vec<ConfigChange> = source
        .current()
        .values
        .iter()
        .filter(|set| set.source == Source::Config && copyable(set.id))
        .filter(|set| {
            !locked
                .iter()
                .any(|there| there.id == set.id && there.locked)
        })
        .map(|set| ConfigChange {
            id: set.id,
            value: Some(set.value.clone()),
        })
        .collect();
    let count = changes.len();
    let revision = if changes.is_empty() {
        target.current().revision
    } else {
        to.patch_config(changes).await?
    };
    Ok(SettingsCopied { count, revision })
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
    let exported = from
        .export_sign_in(SignInRef::Infisical { account })
        .await?;
    let SignInExport::Infisical {
        label,
        site_url,
        client_id,
        client_secret,
    } = exported
    else {
        return Err(ClientError::Unexpected.into());
    };
    to.add_infisical_account(Some(label), site_url, client_id, client_secret)
        .await?;
    Ok(())
}

/// Copies `gh`'s token: `ExportSignIn { Gh }` on `from`, `ImportGhToken` on
/// `to`.
///
/// # Errors
///
/// [`AcrossError::Client`] when either Environment fails.
pub async fn copy_gh(from: &Client, to: &Client) -> Result<(), AcrossError> {
    let SignInExport::Gh { token } = from.export_sign_in(SignInRef::Gh).await? else {
        return Err(ClientError::Unexpected.into());
    };
    to.import_gh_token(token).await?;
    Ok(())
}

/// A Linear sign-in for `to` with the browser on this Machine: `own` binds
/// the callback, `to` runs PKCE, and `open_url` opens Linear's page. Linear
/// rotates refresh tokens, so `to` gets its own authorization, never copied
/// tokens.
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
    let (callback, redirect_uri, state) = own.bind_linear_callback().await?;
    let relayed = async {
        let started = to
            .linear_sign_in_relayed(LinearRelay {
                redirect_uri,
                state: state.clone(),
            })
            .await?;
        open_url(&started.url);
        let code = own.await_linear_callback(callback).await?;
        to.finish_linear_sign_in(started.attempt, code, state).await
    }
    .await;
    if relayed.is_err() {
        // Frees the port; a callback that was caught is already gone.
        let _ = own.cancel_linear_callback(callback).await;
    }
    Ok(relayed?)
}
