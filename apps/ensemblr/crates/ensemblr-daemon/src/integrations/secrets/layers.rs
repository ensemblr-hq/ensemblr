//! The secret layers of a process's environment (plan §2.8, G11's order):
//! Infisical's values below the plain rows, the Secret rows above them.
//! Every terminal, run and setup script, Terminal agent and compute-queue
//! job gets them through `terminals::env`, resolved as it launches; a
//! native chat's launch (`sessions::launch`) never calls this, so Claude
//! Code, Codex and Pi get neither (Ensemblr 0.2's ADR 0051). Each value is
//! remembered in the redaction set as it goes into an environment.

use ensemblr_core::WorkspaceId;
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
    let mut rows = Vec::new();
    for (scope, name) in rows::names_for(shared, project, workspace) {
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
    let redaction = &shared.integrations.secrets.redaction;
    redaction.remember(workspace, &infisical);
    redaction.remember(workspace, &rows);
    Layers { infisical, rows }
}
