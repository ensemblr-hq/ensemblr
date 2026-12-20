//! The secret layers of a process's environment (plan §2.8, G11's order):
//! Infisical's values below the plain rows, the Secret rows above them.
//! Every terminal, run and setup script and compute-queue
//! job gets them through `terminals::env`, resolved as it launches; a
//! native chat's launch (`sessions::launch`) never calls this, so Claude
//! Code, Codex and Pi get neither (Ensemblr 0.2's ADR 0051). Each value is
//! remembered in the redaction set as it goes into an environment.

use ensemblr_core::integrations::SecretScope;
use ensemblr_core::{ProjectId, WorkspaceId};
use ensemblr_secrets::Secret;

use crate::integrations::{infisical, local::keys};
use crate::shared::Shared;

use super::rows;

/// What a process of a Workspace gets from Infisical and the Secret rows.
#[derive(Debug, Default)]
pub(crate) struct Layers {
    /// Infisical's values, below the plain rows.
    pub(crate) infisical: Vec<(String, Secret)>,
    /// The Secret rows' values, above them, a narrower scope winning.
    pub(crate) rows: Vec<(String, Secret)>,
}

/// A Secret row's value couldn't be read from the keyring.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RowsUnavailable;

/// Puts `workspace`'s stored Secret rows into the redaction set, as a
/// launch does, but fails when one can't be read: a reader that must not
/// answer unredacted (an automation run's `list_tabs`) can't use
/// [`for_process`], which leaves such a value out. A row with no value is
/// skipped; a Workspace the daemon doesn't know has none.
///
/// # Errors
///
/// [`RowsUnavailable`] when the keyring fails on any row.
pub(crate) async fn remember_rows(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<(), RowsUnavailable> {
    let project = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.project);
    let Some(project) = project else {
        return Ok(());
    };
    let mut rows = Vec::new();
    for (scope, name) in rows::names_for(shared, project, workspace) {
        match shared
            .integrations
            .keyring
            .get(&keys::secret_row(scope, &name))
            .await
        {
            Ok(Some(value)) => rows.push((name, value)),
            Ok(None) => {}
            Err(_) => return Err(RowsUnavailable),
        }
    }
    shared
        .integrations
        .secrets
        .redaction
        .remember(workspace, &rows);
    Ok(())
}

/// The layers of a process `workspace` launches now. Never fails: a value
/// that can't be had is left out, with a notice for Infisical's.
pub(crate) async fn for_process(shared: &Shared, workspace: WorkspaceId) -> Layers {
    let project = shared
        .state
        .records()
        .workspaces
        .get(&workspace)
        .map(|entry| entry.workspace.project);
    let Some(project) = project else {
        return Layers::default();
    };
    let infisical = infisical::resolve(shared, workspace).await;
    let rows = read_rows(shared, rows::names_for(shared, project, workspace)).await;
    let redaction = &shared.integrations.secrets.redaction;
    redaction.remember(workspace, &infisical);
    redaction.remember(workspace, &rows);
    Layers { infisical, rows }
}

/// The layers of a process of `project` that runs outside any Workspace, an
/// automation's run: Infisical's link as `worktree_link`, the one in the
/// checkout's verified settings, which is distrusted as a worktree's is, and
/// the app's and the Project's Secret rows. Never fails. The values aren't
/// kept in the Workspaces' redaction set: the run's own redactor carries
/// them ([`super::project_redactor`]).
pub(crate) async fn for_project_process(
    shared: &Shared,
    project: ProjectId,
    worktree_link: Option<ensemblr_core::settings::Infisical>,
) -> Layers {
    let infisical = infisical::resolve_for_project(shared, project, worktree_link).await;
    let rows = read_rows(shared, rows::names_for_project(shared, project)).await;
    Layers { infisical, rows }
}

/// `text` with the values of `project`'s Secret rows and the daemon's live
/// tokens replaced by `[redacted:NAME]`: for text stored or shown about a
/// Project outside any run, such as a failed fetch's error. Infisical isn't
/// asked, which would wait on the network: its values are redacted in a
/// run's own log.
///
/// # Arguments
///
/// * `shared` - the daemon's state.
/// * `project` - the Project whose secrets are taken out.
/// * `text` - the text to clean.
///
/// # Returns
///
/// `text` with each secret's value replaced by `[redacted:NAME]`.
pub(crate) async fn redact_project_text(shared: &Shared, project: ProjectId, text: &str) -> String {
    let rows = read_rows(shared, rows::names_for_project(shared, project)).await;
    let layers = Layers {
        infisical: Vec::new(),
        rows,
    };
    let redactor = super::redaction::project_redactor(shared, &layers, &[]);
    super::redaction::redact_with(&redactor, text).0
}

/// The values of the Secret rows `names`, in order, leaving out one whose
/// value is missing or can't be read.
async fn read_rows(shared: &Shared, names: Vec<(SecretScope, String)>) -> Vec<(String, Secret)> {
    let mut rows = Vec::new();
    for (scope, name) in names {
        match shared
            .integrations
            .keyring
            .get(&keys::secret_row(scope, &name))
            .await
        {
            Ok(Some(value)) => rows.push((name, value)),
            Ok(None) => tracing::warn!(name = name.as_str(), "a Secret row has no value"),
            Err(_) => tracing::warn!(
                name = name.as_str(),
                "a Secret row's value couldn't be read; the process starts without it"
            ),
        }
    }
    rows
}
