//! A Project's settings for the Repo panes (phase 15 §1.10, §2.6, Builder
//! A): every key in every layer from `settings::layer_data` and the
//! personal table, and the three-way merge that publishes the root
//! checkout's stranded `.ensemblr/settings.toml` edits onto a live
//! Workspace (Ensemblr 0.2 ADR 0070, fresh code): `git merge-file` over
//! `HEAD`'s text, the checkout's and the Workspace's; a preview's token
//! hashes everything it was made from; each write keeps the `#:schema`
//! line (ADR 0107), snapshots the side it changes first, and is atomic.

use std::sync::Arc;

use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_protocol::settings::MergeToken;
use ensemblr_protocol::{Failure, Response};

use crate::shared::Shared;

/// `project`'s settings in every layer → `RepoSettings`.
///
/// # Errors
///
/// `unknown_project`, `unknown_workspace`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A reads the files off the runtime's workers"
)]
pub(crate) async fn read(
    shared: &Arc<Shared>,
    project: ProjectId,
    workspace: Option<WorkspaceId>,
) -> Result<Response, Failure> {
    let _ = (shared, project, workspace);
    Err(Failure::Unsupported)
}

/// What publishing the root checkout's stranded edits onto `workspace`
/// would change → `SettingsMergePreview`.
///
/// # Errors
///
/// `unknown_project`, `no_live_workspace`, `git_failed`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A runs git merge-file"
)]
pub(crate) async fn preview(
    shared: &Arc<Shared>,
    project: ProjectId,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let _ = (shared, project, workspace);
    Err(Failure::Unsupported)
}

/// Publishes a previewed merge onto its Workspace → `SettingsPublished`.
///
/// # Errors
///
/// `preview_stale`, `merge_conflicted`, `write_failed`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A writes the file"
)]
pub(crate) async fn publish(shared: &Arc<Shared>, token: MergeToken) -> Result<Response, Failure> {
    let _ = (shared, token);
    Err(Failure::Unsupported)
}

/// Restores the root checkout's `settings.toml` to `HEAD`'s →
/// `SettingsRestored`.
///
/// # Errors
///
/// `root_settings_staged_or_conflicted`, `git_failed`.
#[expect(
    clippy::unused_async,
    reason = "phase 15 step 0: Builder A runs git restore"
)]
pub(crate) async fn restore(shared: &Arc<Shared>, project: ProjectId) -> Result<Response, Failure> {
    let _ = (shared, project);
    Err(Failure::Unsupported)
}
