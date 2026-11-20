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
/// none, or when it can't be read, isn't a regular file or is too big.
pub(crate) fn read(worktree: &Path) -> Parsed {
    files::read_small_text(&worktree.join(settings::FILE), files::SMALL_FILE_MAX)
        .map_or_else(Parsed::default, |text| settings::parse(&text))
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

/// `WriteInfisical`: only the app and the CLI send it, so the project it
/// links is one the user chose, and is kept as approved for the
/// Workspace's Project before the file is written (ADR 0175).
pub(crate) async fn write_infisical(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    infisical: Option<&Infisical>,
) -> Result<Response, Failure> {
    if let Some(link) = infisical {
        crate::integrations::infisical::approve(shared, workspace, link)?;
    }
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
    let reading = path.clone();
    let read =
        tokio::task::spawn_blocking(move || files::read_small(&reading, files::SMALL_FILE_MAX))
            .await
            .map_err(|error| {
                tracing::warn!(%error, "lost the settings read");
                Failure::Internal
            })?;
    let original = match read {
        Ok(Some(bytes)) => Some(
            String::from_utf8(bytes)
                .map_err(|_| Failure::SettingsUnparseable { path: path.clone() })?,
        ),
        Ok(None) => return Err(Failure::SettingsUnparseable { path }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "couldn't read the settings");
            return Err(Failure::Internal);
        }
    };
    let edited = edit(original.as_deref())
        .map_err(|_refused: EditRefused| Failure::SettingsUnparseable { path: path.clone() })?;
    if let Err(error) = write_file(&worktree, edited.as_bytes()) {
        tracing::warn!(%error, path = %path.display(), "couldn't write the settings");
        return Err(Failure::Internal);
    }
    workspaces::reread_settings(shared, workspace);
    workspaces::answer(shared, workspace, Vec::new())
}

/// Writes `bytes` as `worktree`'s settings file, atomically. Its folder is
/// made with `dir_inside`, which refuses a link at any component, so a
/// `.ensemblr` that points out of the worktree is never written through.
pub(crate) fn write_file(worktree: &Path, bytes: &[u8]) -> io::Result<()> {
    let file = Path::new(settings::FILE);
    let (Some(folder), Some(name)) = (file.parent(), file.file_name()) else {
        return Err(io::Error::other("the settings file has no folder"));
    };
    let dir = crate::context_files::dir_inside(worktree, folder, 0o777)?;
    files::write_atomic(&dir.join(name), bytes)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_core::settings::{FILE, Parsed};

    use super::read;
    use crate::files::SMALL_FILE_MAX;

    fn worktree_with(text: &str) -> tempfile::TempDir {
        let temp = tempfile::tempdir().unwrap();
        fs::create_dir_all(temp.path().join(".ensemblr")).unwrap();
        fs::write(temp.path().join(FILE), text).unwrap();
        temp
    }

    #[test]
    fn the_settings_are_read_when_small() {
        let worktree = worktree_with("[scripts]\nsetup = \"just setup\"\n");

        let parsed = read(worktree.path());

        assert_eq!(parsed.settings.scripts.setup.as_deref(), Some("just setup"));
    }

    #[test]
    fn settings_over_the_limit_or_on_a_device_are_the_defaults() {
        let padding = "#".repeat(usize::try_from(SMALL_FILE_MAX).unwrap());
        let big = worktree_with(&format!("[scripts]\nsetup = \"just setup\"\n{padding}\n"));
        let device = tempfile::tempdir().unwrap();
        fs::create_dir_all(device.path().join(".ensemblr")).unwrap();
        std::os::unix::fs::symlink("/dev/zero", device.path().join(FILE)).unwrap();

        assert_eq!(read(big.path()), Parsed::default());
        assert_eq!(read(device.path()), Parsed::default());
    }

    #[test]
    fn writing_through_a_linked_settings_folder_is_refused() {
        let worktree = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), worktree.path().join(".ensemblr")).unwrap();

        assert!(super::write_file(worktree.path(), b"[scripts]\n").is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}
