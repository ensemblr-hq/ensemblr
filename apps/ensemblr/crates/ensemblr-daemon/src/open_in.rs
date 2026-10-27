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

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ensemblr_core::desktop_entry::{DesktopEntry, TargetKind};
use ensemblr_core::{Lifecycle, WorkspaceId};
use ensemblr_protocol::settings::{LaunchEnv, OpenTarget, SettingsFailure, SettingsResponse};
use ensemblr_protocol::{Failure, Response};

use crate::config::Config;
use crate::shared::Shared;
use crate::store;

/// The local table's key for the target used last.
const PRIMARY: &str = "open_in.primary";

/// The editors a first Open in prefers, by desktop file id, best first;
/// after them the rest, A to Z.
const PREFERRED: [&str; 8] = [
    "code.desktop",
    "dev.zed.Zed.desktop",
    "zed.desktop",
    "cursor.desktop",
    "org.gnome.TextEditor.desktop",
    "org.kde.kate.desktop",
    "sublime_text.desktop",
    "org.gnome.gedit.desktop",
];

/// The variables a launched program takes from the app's session; nothing
/// else the app sends reaches it.
const DISPLAY_VARIABLES: [&str; 6] = [
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "DBUS_SESSION_BUS_ADDRESS",
    "DESKTOP_STARTUP_ID",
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
    let rank = |found: &Found| {
        PREFERRED
            .iter()
            .position(|id| *id == found.target.id)
            .unwrap_or(PREFERRED.len())
    };
    found.sort_by(|one, two| {
        (one.target.kind, rank(one), one.target.name.to_lowercase()).cmp(&(
            two.target.kind,
            rank(two),
            two.target.name.to_lowercase(),
        ))
    });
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

/// Opens `workspace`'s folder in `target`, which becomes the primary →
/// `Done`.
///
/// # Errors
///
/// `unknown_workspace`, `no_live_workspace` for an archived one,
/// `unknown_open_target`, `launch_failed`.
pub(crate) async fn open(
    shared: &Arc<Shared>,
    workspace: WorkspaceId,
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
    let argv = if chosen.entry.terminal {
        let terminal = terminal(shared, &found).ok_or_else(unknown)?;
        platform::in_terminal(terminal, chosen, &folder)
    } else {
        platform::argv(chosen, &folder)
    };
    let env = environment(&launch);
    platform::launch(&shared.config, &argv, &folder, &env).await?;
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

/// What a launched program gets from the app: its display's variables,
/// from a fixed list, and the activation token that lets it take focus.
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

#[cfg(test)]
mod tests {
    use ensemblr_protocol::settings::LaunchEnv;

    use super::environment;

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
}
