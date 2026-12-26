//! A Project's settings for the Repo panes (phase 15 §1.10, §2.6, Builder
//! A): every key in every layer from `settings::layer_data` and the
//! personal table (`read`), and the three-way merge that publishes the root
//! checkout's stranded `.ensemblr/settings.toml` edits onto a live
//! Workspace (`merge`; Ensemblr 0.2 ADR 0070, fresh code): `git merge-file`
//! over `HEAD`'s text, the checkout's and the Workspace's; a preview's
//! token hashes everything it was made from; each write keeps the
//! `#:schema` line (ADR 0107), snapshots the side it changes first, and is
//! atomic.

mod merge;
mod read;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_core::settings::{self, Parsed};
use ensemblr_core::{DiagnosticCode, Lifecycle, ProjectId, WorkspaceId};
use ensemblr_protocol::settings::{
    IssueLinksView, MergePreview, MergeToken, RepoFile, RepoSettingsView, SettingsFailure,
    SettingsResponse, TrackerLinks,
};
use ensemblr_protocol::{Failure, Response, WorkState};

use crate::integrations::links;
use crate::shared::Shared;
use crate::{files, settings as layer, user_config, workspaces};
use merge::{Inputs, Merged};

/// The file a Workspace's `.worktreeinclude` is, beside its settings.
const WORKTREE_INCLUDE: &str = ".worktreeinclude";

/// `project`'s settings in every layer → `RepoSettings`.
///
/// # Errors
///
/// `unknown_project`, `unknown_workspace`, `no_live_workspace`.
pub(crate) async fn read(
    shared: &Arc<Shared>,
    project: ProjectId,
    workspace: Option<WorkspaceId>,
) -> Result<Response, Failure> {
    let root = checkout(shared, project)?;
    let dir = match workspace {
        Some(workspace) => worktree(shared, project, workspace)?,
        None => root.clone(),
    };
    let path = dir.join(settings::FILE);
    let (parsed, file, include) = {
        let (dir, root) = (dir.clone(), root.clone());
        tokio::task::spawn_blocking(move || read_file(&dir, &root))
            .await
            .map_err(|_| Failure::Internal)?
    };
    let stranded = merge::stranded(&shared.config, &root).await?;
    let data = layer::layer_data(shared, project, parsed.settings.clone())?;
    let app = user_config::resolved(shared);
    let issue_links = issue_links(shared, project, &root);
    let gh_login = workspaces::login_for_root(shared, &root).await;
    let keys = read::keys(&read::Inputs {
        layers: data.layers(),
        include: include.as_deref(),
        gh_login: gh_login.as_deref(),
        app: &app,
    });
    Ok(Response::Settings(SettingsResponse::RepoSettings {
        view: Box::new(RepoSettingsView {
            project,
            workspace,
            path,
            file,
            keys,
            scripts: parsed.settings.scripts,
            infisical: parsed.settings.infisical,
            issue_links,
            diagnostics: parsed.diagnostics,
            stranded,
        }),
    }))
}

/// The Issue links of `project`, whose checkout is at `root`: what was picked
/// on `shared` and what the checkout's own file names, which is the one every
/// reader of the links uses.
fn issue_links(shared: &Shared, project: ProjectId, root: &Path) -> IssueLinksView {
    let picked = links::Picks::read(shared).of(project, root);
    let file = links::file(&layer::read(root).settings);
    IssueLinksView {
        linear: TrackerLinks {
            picked: picked.linear,
            file: file.linear,
        },
        kaneo: TrackerLinks {
            picked: picked.kaneo,
            file: file.kaneo,
        },
    }
}

/// The settings file in `dir`, where it stands, and the `.worktreeinclude`
/// file copying would use for it: that of `dir`, else that of the checkout at
/// `root`.
fn read_file(dir: &Path, root: &Path) -> (Parsed, RepoFile, Option<String>) {
    let include = [dir, root]
        .into_iter()
        .find_map(|dir| files::read_small_text(&dir.join(WORKTREE_INCLUDE), files::SMALL_FILE_MAX));
    let Some(text) = files::read_small_text(&dir.join(settings::FILE), files::SMALL_FILE_MAX)
    else {
        return (Parsed::default(), RepoFile::Missing, include);
    };
    let parsed = settings::parse(&text);
    let file = parsed
        .diagnostics
        .iter()
        .find_map(|diagnostic| match diagnostic.code {
            DiagnosticCode::Unparseable { line, column } => {
                Some(RepoFile::Unparseable { line, column })
            }
            _ => None,
        })
        .unwrap_or(RepoFile::Parsed);
    (parsed, file, include)
}

/// What publishing the root checkout's stranded edits onto `workspace`
/// would change → `SettingsMergePreview`.
///
/// # Errors
///
/// `unknown_project`, `unknown_workspace`, `no_live_workspace`,
/// `git_failed`, `settings_unparseable`.
pub(crate) async fn preview(
    shared: &Arc<Shared>,
    project: ProjectId,
    workspace: WorkspaceId,
) -> Result<Response, Failure> {
    let root = checkout(shared, project)?;
    let dir = worktree(shared, project, workspace)?;
    let inputs = Inputs::read(&shared.config, &root, &dir).await?;
    let preview = if inputs.stranded() {
        match merge::merge(&shared.config, &scratch(shared), &inputs).await? {
            Merged::Nothing => MergePreview::NothingToMerge,
            Merged::Clean(text) => MergePreview::Clean {
                token: inputs.token(project, workspace),
                diff: merge::diff(inputs.ours(), &text),
            },
            Merged::Conflicted(count) => MergePreview::Conflicted { count },
        }
    } else {
        MergePreview::NothingToMerge
    };
    Ok(Response::Settings(SettingsResponse::SettingsMergePreview {
        preview,
    }))
}

/// Publishes a previewed merge onto its Workspace → `SettingsPublished`.
///
/// # Errors
///
/// `preview_stale`, `merge_conflicted`, `no_live_workspace`, `git_failed`,
/// `settings_unparseable`.
pub(crate) async fn publish(shared: &Arc<Shared>, token: MergeToken) -> Result<Response, Failure> {
    let stale = || Failure::Settings(SettingsFailure::PreviewStale);
    let (project, workspace) = merge::parse_token(&token).ok_or_else(stale)?;
    let root = checkout(shared, project)?;
    let dir = worktree(shared, project, workspace)?;
    let _held = shared.state.workspace_lock(workspace)?;
    let inputs = Inputs::read(&shared.config, &root, &dir).await?;
    if inputs.token(project, workspace) != token {
        return Err(stale());
    }
    let text = match merge::merge(&shared.config, &scratch(shared), &inputs).await? {
        Merged::Clean(text) => text,
        Merged::Conflicted(count) => {
            return Err(Failure::Settings(SettingsFailure::MergeConflicted {
                count,
            }));
        }
        Merged::Nothing => return Err(stale()),
    };
    if !inputs.ours_unchanged()? {
        return Err(stale());
    }
    let snapshot = merge::snapshot(
        &shared.config.places.data_dir,
        project,
        "workspace",
        inputs.ours(),
    )?;
    let path = dir.join(settings::FILE);
    if let Err(error) = layer::write_file(&dir, &text) {
        tracing::warn!(%error, path = %path.display(), "couldn't publish the settings");
        return Err(Failure::Internal);
    }
    workspaces::reread_settings(shared, workspace);
    Ok(Response::Settings(SettingsResponse::SettingsPublished {
        snapshot,
    }))
}

/// Restores the root checkout's `settings.toml` to `HEAD`'s →
/// `SettingsRestored`.
///
/// # Errors
///
/// `root_settings_staged_or_conflicted`, `git_failed`.
pub(crate) async fn restore(shared: &Arc<Shared>, project: ProjectId) -> Result<Response, Failure> {
    let root = checkout(shared, project)?;
    let lock = shared.state.project_lock(project);
    let _held = lock.lock().await;
    let inputs = Inputs::read(&shared.config, &root, &root).await?;
    if inputs.staged_or_conflicted() {
        return Err(Failure::Settings(
            SettingsFailure::RootSettingsStagedOrConflicted,
        ));
    }
    let snapshot = merge::snapshot(
        &shared.config.places.data_dir,
        project,
        "root",
        inputs.theirs(),
    )?;
    merge::restore(&shared.config, &root).await?;
    Ok(Response::Settings(SettingsResponse::SettingsRestored {
        snapshot,
    }))
}

/// `project`'s own checkout.
fn checkout(shared: &Shared, project: ProjectId) -> Result<PathBuf, Failure> {
    shared
        .state
        .records()
        .projects
        .get(&project)
        .map(|entry| entry.place.path.clone())
        .ok_or(Failure::UnknownProject { project })
}

/// The worktree of `workspace`, a live Workspace of `project` with its
/// worktree there, never the checkout itself (ADR 0107).
fn worktree(
    shared: &Shared,
    project: ProjectId,
    workspace: WorkspaceId,
) -> Result<PathBuf, Failure> {
    let records = shared.state.records();
    let entry = records
        .workspaces
        .get(&workspace)
        .filter(|entry| entry.workspace.project == project)
        .ok_or(Failure::UnknownWorkspace { workspace })?;
    let root = records
        .projects
        .get(&project)
        .map(|entry| &entry.place.path);
    let live = entry.workspace.lifecycle == Lifecycle::Live && entry.work == WorkState::Ready;
    if !live || root == Some(&entry.place.path) {
        return Err(Failure::NoLiveWorkspace);
    }
    Ok(entry.place.path.clone())
}

/// Where a merge's three inputs wait while `git merge-file` reads them.
fn scratch(shared: &Shared) -> PathBuf {
    shared.config.places.data_dir.join("settings-snapshots")
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{WORKTREE_INCLUDE, read_file};

    #[test]
    fn a_worktree_without_a_worktreeinclude_shows_the_checkouts() {
        let checkout = tempfile::tempdir().unwrap();
        let worktree = tempfile::tempdir().unwrap();
        fs::write(checkout.path().join(WORKTREE_INCLUDE), "local.env\n").unwrap();

        let (_, _, include) = read_file(worktree.path(), checkout.path());

        assert_eq!(include.as_deref(), Some("local.env\n"));
    }
}
