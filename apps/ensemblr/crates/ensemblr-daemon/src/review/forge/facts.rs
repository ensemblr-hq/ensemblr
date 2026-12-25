//! What review's GitHub side reads of a Workspace, once per request, so no
//! lock is held across a `gh` call.

use std::path::PathBuf;

use ensemblr_core::review::prompts::Carried;
use ensemblr_core::{BaseBranch, BranchName, Lifecycle, ProjectId, Source, WorkspaceId, layers};
use ensemblr_protocol::Failure;

use crate::settings::{self, LayerData};
use crate::shared::Shared;
use crate::workspaces::carried::carried;

/// A Workspace, as the pull request's side needs it.
#[derive(Debug, Clone)]
pub(in crate::review) struct Facts {
    /// The Workspace.
    pub(in crate::review) workspace: WorkspaceId,
    /// Its Project.
    pub(in crate::review) project: ProjectId,
    /// The Project's own checkout.
    pub(in crate::review) root: PathBuf,
    /// Its worktree.
    pub(in crate::review) worktree: PathBuf,
    /// Its Owned branch.
    pub(in crate::review) branch: BranchName,
    /// Its Base branch, if one is known.
    pub(in crate::review) base: Option<BaseBranch>,
    /// What it was created from.
    pub(in crate::review) source: Source,
    /// It is archived.
    pub(in crate::review) archived: bool,
    /// The remote it pushes to.
    pub(in crate::review) remote: String,
    /// Its settings' layers.
    pub(in crate::review) layers: LayerData,
}

impl Facts {
    /// `refs/remotes/<remote>/<branch>`: the branch's remote-tracking ref.
    pub(in crate::review) fn tracking_ref(&self) -> String {
        format!("refs/remotes/{}/{}", self.remote, self.branch)
    }

    /// The other repository's request whose commits this branch still
    /// carries, read on a blocking thread for a Workspace cut from one.
    pub(in crate::review) async fn carried(
        &self,
        tip: Option<ensemblr_core::review::CommitId>,
    ) -> Option<Carried> {
        let (worktree, remote, base, source, branch) = (
            self.worktree.clone(),
            self.remote.clone(),
            self.base.clone(),
            match &self.source {
                Source::PullRequest { from: Some(_), .. } => self.source.clone(),
                _ => Source::DefaultBranch,
            },
            self.branch.clone(),
        );
        let tip = tip.map_or_else(|| format!("refs/heads/{branch}"), |tip| tip.to_string());
        tokio::task::spawn_blocking(move || {
            carried(&worktree, (&remote, base.as_ref()), &source, &tip)
        })
        .await
        .inspect_err(|error| tracing::warn!(%error, "couldn't ask what the branch carries"))
        .ok()
        .flatten()
    }

    /// The Base branch as the remote names it: `main` for `origin/main`.
    pub(in crate::review) fn base_name(&self) -> Option<String> {
        self.base
            .as_ref()
            .map(|base| base.bare(&self.remote).to_owned())
    }
}

/// `workspace`'s facts.
///
/// # Errors
///
/// [`Failure::UnknownWorkspace`] or [`Failure::UnknownProject`].
pub(in crate::review) fn of(shared: &Shared, workspace: WorkspaceId) -> Result<Facts, Failure> {
    let layers = settings::workspace_layers(shared, workspace)?;
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    let project =
        records
            .projects
            .get(&entry.workspace.project)
            .ok_or(Failure::UnknownProject {
                project: entry.workspace.project,
            })?;
    Ok(Facts {
        workspace,
        project: entry.workspace.project,
        root: project.place.path.clone(),
        worktree: entry.place.path.clone(),
        branch: entry.workspace.branch.clone(),
        base: entry.workspace.base.clone(),
        source: entry.workspace.source.clone(),
        archived: entry.workspace.lifecycle == Lifecycle::Archived,
        remote: layers::remote(&layers.layers()),
        layers,
    })
}

/// `workspace`'s facts, if it is live.
///
/// # Errors
///
/// As [`of`], and [`Failure::AlreadyArchived`] for an archived one.
pub(in crate::review) fn live(shared: &Shared, workspace: WorkspaceId) -> Result<Facts, Failure> {
    let facts = of(shared, workspace)?;
    if facts.archived {
        return Err(Failure::AlreadyArchived);
    }
    Ok(facts)
}

/// Milliseconds since the Unix epoch, now.
pub(in crate::review) fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
