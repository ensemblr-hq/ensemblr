//! A worktree's `.ensemblr/settings.toml` read through
//! `ensemblr_core::settings`, the layers assembled for it, and the writers
//! of `[scripts]` and `[infisical]`, which touch only a live Workspace's
//! worktree, never the Project's own checkout (phase 4, Builder C).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::config::UserConfig;
use ensemblr_core::layers::{Layers, PersonalSettings};
use ensemblr_core::settings::{self, EditRefused, Infisical, Parsed, RepoSettings, Scripts};
use ensemblr_core::{Lifecycle, ProjectId, WorkspaceId};
use ensemblr_protocol::{Failure, Response, WorkState};

use crate::files;
use crate::shared::Shared;
use crate::workspaces;

/// The settings file of the worktree at `worktree`: defaults when it has
/// none, or when it can't be read.
pub(crate) fn read(worktree: &Path) -> Parsed {
    let path = worktree.join(settings::FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => settings::parse(&text),
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                tracing::warn!(%error, path = %path.display(), "couldn't read the settings");
            }
            Parsed::default()
        }
    }
}

/// What the layers of one Project's worktree are built from, owned, so the
/// locks they come from are free again.
#[derive(Debug, Clone)]
pub(crate) struct LayerData {
    /// The worktree's committed settings.
    pub(crate) committed: RepoSettings,
    /// The user's overrides for the Project.
    pub(crate) personal: PersonalSettings,
    /// `config.json`.
    pub(crate) config: UserConfig,
    /// The Project's checkout.
    pub(crate) project_path: PathBuf,
}

impl LayerData {
    /// The layers.
    pub(crate) fn layers(&self) -> Layers<'_> {
        Layers {
            committed: &self.committed,
            personal: &self.personal,
            config: &self.config,
            project_path: &self.project_path,
        }
    }
}

/// The layers of `project` with `committed` as its worktree's settings.
pub(crate) fn layer_data(
    shared: &Shared,
    project: ProjectId,
    committed: RepoSettings,
) -> Result<LayerData, Failure> {
    let (personal, project_path) = {
        let records = shared.state.records();
        let entry = records
            .projects
            .get(&project)
            .ok_or(Failure::UnknownProject { project })?;
        (entry.personal.clone(), entry.place.path.clone())
    };
    Ok(LayerData {
        committed,
        personal,
        config: shared.state.user_config(),
        project_path,
    })
}

/// The layers of `workspace`'s worktree.
pub(crate) fn workspace_layers(
    shared: &Shared,
    workspace: WorkspaceId,
) -> Result<LayerData, Failure> {
    let (project, committed) = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        (entry.workspace.project, entry.settings.settings.clone())
    };
    layer_data(shared, project, committed)
}

/// `WriteScripts`.
pub(crate) async fn write_scripts(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    scripts: &Scripts,
) -> Result<Response, Failure> {
    write(shared, workspace, |original| {
        settings::edit_scripts(original, scripts)
    })
    .await
}

/// `WriteInfisical`.
pub(crate) async fn write_infisical(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    infisical: Option<&Infisical>,
) -> Result<Response, Failure> {
    write(shared, workspace, |original| {
        settings::edit_infisical(original, infisical)
    })
    .await
}

/// Rewrites `workspace`'s settings file with `edit`, atomically, when it
/// is live and has its worktree; a file that doesn't parse is left alone.
async fn write(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    edit: impl FnOnce(Option<&str>) -> Result<String, EditRefused>,
) -> Result<Response, Failure> {
    let _held = shared.state.workspace_lock(workspace)?;
    let worktree = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        let root = records
            .projects
            .get(&entry.workspace.project)
            .map(|project| project.place.path.clone());
        let live = entry.workspace.lifecycle == Lifecycle::Live && entry.work == WorkState::Ready;
        // Never the Project's own checkout (ADR 0107).
        if !live || root.as_deref() == Some(entry.place.path.as_path()) {
            return Err(Failure::NoLiveWorkspace);
        }
        entry.place.path.clone()
    };
    let path = worktree.join(settings::FILE);
    let original = match tokio::fs::read_to_string(&path).await {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read the settings");
            return Err(Failure::Internal);
        }
    };
    let edited = edit(original.as_deref())
        .map_err(|_refused: EditRefused| Failure::SettingsUnparseable { path: path.clone() })?;
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| files::write_atomic(&path, edited.as_bytes()));
    if let Err(error) = written {
        tracing::warn!(%error, path = %path.display(), "couldn't write the settings");
        return Err(Failure::Internal);
    }
    workspaces::reread_settings(shared, workspace);
    workspaces::answer(shared, workspace, Vec::new())
}
