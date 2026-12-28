//! Open in (phase 15 §1.12, §2.5, Builder B; Ensemblr 0.2 ADR 0028): on
//! Linux, the `.desktop` files under `$XDG_DATA_HOME` and `$XDG_DATA_DIRS`
//! (NixOS's profiles included), classified by `ensemblr_core::desktop_entry`,
//! their icons found in the theme, then `hicolor`, then `pixmaps`, cached
//! in memory until a rescan; launched detached under `setsid` with the
//! app's `LaunchEnv`, `Terminal=true` ones through the primary terminal.
//! The primary is the target used last, in the local table under
//! `open_in.primary`. macOS asks Launch Services for a curated set of app
//! bundles and caches their real icons under the Product's data directory.
//! Platform code goes in `open_in/linux.rs` and `open_in/macos.rs`, declared
//! here.

mod remote;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_core::desktop_entry::{DesktopEntry, TargetKind};
use ensemblr_core::env::DISPLAY_VARIABLES;
use ensemblr_core::{Lifecycle, RepoPath, WorkspaceId};
use ensemblr_protocol::settings::{LaunchEnv, OpenTarget, SettingsFailure, SettingsResponse};
use ensemblr_protocol::{Failure, Response};

use crate::config::Config;
use crate::shared::Shared;
use crate::store;

/// The local table's key for the target used last.
const PRIMARY: &str = "open_in.primary";

/// The editors a first Open in prefers, best first; after them the rest, A to
/// Z. Linux names them by desktop file id and macOS by bundle id, so one list
/// holds both and each system only ever matches its own.
const PREFERRED: [&str; 12] = [
    "code.desktop",
    "com.microsoft.VSCode",
    "dev.zed.Zed.desktop",
    "zed.desktop",
    "dev.zed.Zed",
    "cursor.desktop",
    "com.todesktop.230313mzl4w4u92",
    "org.gnome.TextEditor.desktop",
    "org.kde.kate.desktop",
    "sublime_text.desktop",
    "com.sublimetext.4",
    "org.gnome.gedit.desktop",
];

/// One target, as found.
#[derive(Debug, Clone)]
pub(crate) struct Found {
    /// As clients see it.
    pub(crate) target: OpenTarget,
    /// Its entry.
    pub(crate) entry: DesktopEntry,
    /// Its desktop file.
    pub(crate) file: PathBuf,
}

/// The targets found, cached.
#[derive(Debug)]
pub(crate) struct Service {
    found: Mutex<Option<Arc<[Found]>>>,
}

impl Service {
    /// The service for a daemon run with `config`.
    pub(crate) fn new(_config: &Config) -> Self {
        Self {
            found: Mutex::new(None),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<[Found]>>> {
        self.found.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Editors, then terminals, then file managers; in each, the preferred
/// editors first, then by name.
fn sort(found: &mut [Found]) {
    found.sort_by_cached_key(|found| order(&found.target));
}

/// Where `target` goes: its kind, its place among [`PREFERRED`] and its name.
fn order(target: &OpenTarget) -> (TargetKind, usize, String) {
    let rank = PREFERRED
        .iter()
        .position(|id| *id == target.id)
        .unwrap_or(PREFERRED.len());
    (target.kind, rank, target.name.to_lowercase())
}

/// The targets, found once and cached; again with `rescan`.
async fn targets(shared: &Arc<Shared>, rescan: bool) -> Arc<[Found]> {
    if !rescan && let Some(found) = shared.settings.open_in.lock().clone() {
        return found;
    }
    let config = shared.config.clone();
    let found = tokio::task::spawn_blocking(move || {
        #[cfg(target_os = "linux")]
        let mut found = platform::discover(&config.path);
        #[cfg(target_os = "macos")]
        let mut found = platform::discover(&config);
        sort(&mut found);
        found
    })
    .await
    .unwrap_or_else(|error| {
        tracing::error!(%error, "looking for Open in targets failed");
        Vec::new()
    });
    let found: Arc<[Found]> = Arc::from(found);
    *shared.settings.open_in.lock() = Some(Arc::clone(&found));
    found
}

/// The primary's id: the target used last, if it is still there, else the
/// first editor, else the first target.
fn primary(shared: &Shared, found: &[Found]) -> Option<String> {
    let stored = shared
        .state
        .store()
        .read(|connection| store::local_setting(connection, PRIMARY))
        .unwrap_or_else(|error| {
            tracing::warn!(%error, "couldn't read the Open in primary");
            None
        });
    stored
        .filter(|id| found.iter().any(|found| found.target.id == *id))
        .or_else(|| {
            found
                .iter()
                .find(|found| found.target.kind == TargetKind::Editor)
                .or_else(|| found.first())
                .map(|found| found.target.id.clone())
        })
}

/// The targets, found again with `rescan` → `OpenTargets`.
///
/// # Errors
///
/// None: what can't be read is left out.
pub(crate) async fn list(shared: &Arc<Shared>, rescan: bool) -> Result<Response, Failure> {
    let found = targets(shared, rescan).await;
    let primary = primary(shared, &found);
    Ok(Response::Settings(SettingsResponse::OpenTargets {
        targets: found.iter().map(|found| found.target.clone()).collect(),
        primary,
    }))
}

/// Opens `workspace`'s folder, or `path` inside it, in `target`, which
/// becomes the primary → `Done`.
///
/// # Errors
///
/// `unknown_workspace`, `no_live_workspace` for an archived one,
/// `unknown_open_target`, `launch_failed`.
pub(crate) async fn open(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
    path: Option<&RepoPath>,
    target: &str,
    launch: LaunchEnv,
) -> Result<Response, Failure> {
    let folder = {
        let records = shared.state.records();
        let entry = records
            .workspaces
            .get(&workspace)
            .ok_or(Failure::UnknownWorkspace { workspace })?;
        if entry.workspace.lifecycle != Lifecycle::Live {
            return Err(Failure::NoLiveWorkspace);
        }
        entry.place.path.clone()
    };
    let found = targets(shared, false).await;
    let unknown = || {
        Failure::Settings(SettingsFailure::UnknownOpenTarget {
            id: target.to_owned(),
        })
    };
    let chosen = found
        .iter()
        .find(|found| found.target.id == target)
        .ok_or_else(unknown)?;
    let (opened, start) = place(&folder, path, chosen.target.kind).await;
    let argv = if chosen.entry.terminal {
        let terminal = terminal(shared, &found).ok_or_else(unknown)?;
        platform::in_terminal(terminal, chosen, &opened)
    } else {
        platform::argv(chosen, &opened)
    };
    let env = environment(&launch);
    platform::launch(&shared.config, &argv, &start, &env).await?;
    let id = chosen.target.id.clone();
    if let Err(error) = shared
        .state
        .store()
        .local(|sql| store::put_local_setting(sql, PRIMARY, Some(&id)))
    {
        tracing::warn!(%error, "couldn't keep the Open in primary");
    }
    Ok(Response::Done)
}

/// What a target of `kind` opens for `path` inside `folder`, and the
/// folder it starts in. An editor opens the entry itself from `folder`; a
/// terminal or a file manager, or an editor given an entry that is gone (a
/// deleted file's row), opens the folder the entry is, else the one it sat
/// in, else `folder`. With no `path`, both are `folder`.
async fn place(folder: &Path, path: Option<&RepoPath>, kind: TargetKind) -> (PathBuf, PathBuf) {
    let Some(path) = path else {
        return (folder.to_path_buf(), folder.to_path_buf());
    };
    let entry = folder.join(path.as_str());
    let found = tokio::fs::metadata(&entry).await.ok();
    if kind == TargetKind::Editor && found.is_some() {
        return (entry, folder.to_path_buf());
    }
    let parent = entry.parent().unwrap_or(folder).to_path_buf();
    let dir = if found.is_some_and(|metadata| metadata.is_dir()) {
        entry
    } else if tokio::fs::metadata(&parent)
        .await
        .is_ok_and(|metadata| metadata.is_dir())
    {
        parent
    } else {
        folder.to_path_buf()
    };
    (dir.clone(), dir)
}

/// The terminal a `Terminal=true` program runs in: the primary if it is
/// one, else the first.
fn terminal<'a>(shared: &Shared, found: &'a [Found]) -> Option<&'a Found> {
    let primary = primary(shared, found);
    let terminals = || {
        found
            .iter()
            .filter(|found| found.target.kind == TargetKind::Terminal)
    };
    terminals()
        .find(|found| Some(&found.target.id) == primary.as_ref())
        .or_else(|| terminals().next())
}

/// What a launched program gets from the app's `launch`: its display's
/// variables, from [`DISPLAY_VARIABLES`], and the activation token that lets it
/// take focus. Returns them as names and values.
fn environment(launch: &LaunchEnv) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = launch
        .display
        .iter()
        .filter(|(name, value)| DISPLAY_VARIABLES.contains(&name.as_str()) && !value.contains('\0'))
        .cloned()
        .collect();
    if let Some(token) = launch
        .activation_token
        .as_ref()
        .filter(|token| !token.is_empty() && !token.contains('\0'))
    {
        env.push(("XDG_ACTIVATION_TOKEN".to_owned(), token.clone()));
    }
    env
}

/// The icon file of the target `id`, when it was found and has one.
pub(crate) async fn icon_of(shared: &Arc<Shared>, id: &str) -> Option<PathBuf> {
    targets(shared, false)
        .await
        .iter()
        .find(|found| found.target.id == id)
        .and_then(|found| found.target.icon.clone())
}

/// `OpenRemote`: starts `target` on this Machine with `remote`, a folder on
/// another Machine, through the editor's SSH mode (ADR 0193). The editors
/// use the user's own `ssh` setup. A target with no SSH mode, or a host, user
/// or path that is no plain one, or a port the editor can't name, is
/// refused; it doesn't become the primary.
///
/// # Errors
///
/// `unknown_open_target`, `invalid_request` (`remote`), `launch_failed`.
pub(crate) async fn open_remote(
    shared: &Arc<Shared>,
    target: String,
    remote: ensemblr_protocol::settings::RemoteFolder,
    launch: LaunchEnv,
) -> Result<Response, Failure> {
    let found = targets(shared, false).await;
    let chosen = found
        .iter()
        .find(|found| found.target.id == target && found.target.ssh)
        .ok_or_else(|| {
            Failure::Settings(SettingsFailure::UnknownOpenTarget { id: target.clone() })
        })?;
    let argv = platform::remote_argv(chosen, &remote).map_err(|_| Failure::InvalidRequest {
        field: "remote".to_owned(),
    })?;
    let start = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    platform::launch(&shared.config, &argv, &start, &environment(&launch)).await?;
    Ok(Response::Done)
}

#[cfg(test)]
mod tests {
    use ensemblr_core::RepoPath;
    use ensemblr_core::desktop_entry::TargetKind;
    use ensemblr_protocol::settings::{LaunchEnv, OpenTarget};

    use super::order;
    use super::{environment, place};

    #[tokio::test]
    async fn an_editor_opens_the_file_and_the_others_the_folder_it_sits_in() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        tokio::fs::create_dir_all(root.join("src/ui"))
            .await
            .unwrap();
        tokio::fs::write(root.join("src/main.rs"), "fn main() {}")
            .await
            .unwrap();
        let path = |text: &str| RepoPath::parse(text).unwrap();
        let both = |dir: std::path::PathBuf| (dir.clone(), dir);

        assert_eq!(
            place(root, Some(&path("src/main.rs")), TargetKind::Editor).await,
            (root.join("src/main.rs"), root.to_path_buf())
        );
        assert_eq!(
            place(root, Some(&path("src/main.rs")), TargetKind::Terminal).await,
            both(root.join("src"))
        );
        assert_eq!(
            place(root, Some(&path("src/ui")), TargetKind::FileManager).await,
            both(root.join("src/ui"))
        );
        // A deleted file: an editor gets the folder it sat in; one gone
        // with it leaves the Workspace's.
        assert_eq!(
            place(root, Some(&path("src/old.rs")), TargetKind::Editor).await,
            both(root.join("src"))
        );
        assert_eq!(
            place(root, Some(&path("gone/old.rs")), TargetKind::Terminal).await,
            both(root.to_path_buf())
        );
        assert_eq!(
            place(root, None, TargetKind::Editor).await,
            both(root.to_path_buf())
        );
    }

    #[test]
    fn only_the_display_variables_reach_a_launched_program() {
        let launch = LaunchEnv {
            activation_token: Some("token-1".to_owned()),
            display: vec![
                ("WAYLAND_DISPLAY".to_owned(), "wayland-0".to_owned()),
                ("LD_PRELOAD".to_owned(), "/tmp/evil.so".to_owned()),
                ("DISPLAY".to_owned(), ":0".to_owned()),
            ],
        };

        assert_eq!(
            environment(&launch),
            [
                ("WAYLAND_DISPLAY".to_owned(), "wayland-0".to_owned()),
                ("DISPLAY".to_owned(), ":0".to_owned()),
                ("XDG_ACTIVATION_TOKEN".to_owned(), "token-1".to_owned()),
            ]
        );
    }

    #[test]
    fn mac_ids_get_the_preferred_order() {
        let mut targets: Vec<OpenTarget> = [
            (TargetKind::FileManager, "com.apple.finder", "Finder"),
            (TargetKind::Terminal, "com.apple.Terminal", "Terminal"),
            (TargetKind::Editor, "com.barebones.bbedit", "BBEdit"),
            (TargetKind::Editor, "com.sublimetext.4", "Sublime Text"),
            (
                TargetKind::Editor,
                "com.todesktop.230313mzl4w4u92",
                "Cursor",
            ),
            (
                TargetKind::Editor,
                "com.microsoft.VSCodeInsiders",
                "Visual Studio Code Insiders",
            ),
            (TargetKind::Editor, "dev.zed.Zed", "Zed"),
            (
                TargetKind::Editor,
                "com.microsoft.VSCode",
                "Visual Studio Code",
            ),
        ]
        .into_iter()
        .map(|(kind, id, name)| OpenTarget {
            id: id.to_owned(),
            name: name.to_owned(),
            kind,
            icon: None,
            ssh: false,
        })
        .collect();

        targets.sort_by_cached_key(order);

        let names: Vec<&str> = targets.iter().map(|target| target.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "Visual Studio Code",
                "Zed",
                "Cursor",
                "Sublime Text",
                "BBEdit",
                "Visual Studio Code Insiders",
                "Terminal",
                "Finder",
            ]
        );
    }
}
