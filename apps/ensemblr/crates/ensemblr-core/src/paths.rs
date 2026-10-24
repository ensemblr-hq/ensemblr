//! Where Ensemblr keeps its state (ADR 0106). Every place comes from
//! [`resolve`]; anything that builds one from a default path of its own is
//! a bug.
//!
//! Until cutover the places are Ensemblr Next's, never Ensemblr 0.2's or
//! Concierge's, and [`forbidden`] refuses any that is. Each can be moved by
//! an `ENSEMBLR_NEXT_*` variable, and [`DIRS`] moves them all under one
//! directory, laid out as [`Places::under`] says.
//!
//! Pure: the caller reads the environment into an [`Env`] and says which
//! [`Platform`] it is on.

use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::id::WorkspaceId;

/// Moves every place under one directory, for tests and `just bench`.
pub const DIRS: &str = "ENSEMBLR_NEXT_DIRS";
/// Replaces the root.
pub const ROOT: &str = "ENSEMBLR_NEXT_ROOT";
/// Replaces the config directory.
pub const CONFIG_DIR: &str = "ENSEMBLR_NEXT_CONFIG_DIR";
/// Replaces the data directory.
pub const DATA_DIR: &str = "ENSEMBLR_NEXT_DATA_DIR";
/// Replaces the daemon's socket.
pub const SOCKET: &str = "ENSEMBLR_NEXT_SOCKET";

/// Every variable that moves a place, most specific last.
pub const VARIABLES: [&str; 5] = [DIRS, ROOT, CONFIG_DIR, DATA_DIR, SOCKET];

/// The platform whose defaults apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// XDG directories.
    Linux,
    /// `~/Library/Application Support/Ensemblr Next`.
    Macos,
}

/// The variables the places depend on, as the process has them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Env {
    /// `HOME`.
    pub home: Option<OsString>,
    /// `XDG_CONFIG_HOME`.
    pub xdg_config_home: Option<OsString>,
    /// `XDG_DATA_HOME`.
    pub xdg_data_home: Option<OsString>,
    /// `XDG_RUNTIME_DIR`.
    pub xdg_runtime_dir: Option<OsString>,
    /// [`DIRS`].
    pub dirs: Option<OsString>,
    /// [`ROOT`].
    pub root: Option<OsString>,
    /// [`CONFIG_DIR`].
    pub config_dir: Option<OsString>,
    /// [`DATA_DIR`].
    pub data_dir: Option<OsString>,
    /// [`SOCKET`].
    pub socket: Option<OsString>,
}

impl Env {
    /// The variables as `lookup` reads them, such as `std::env::var_os`.
    #[must_use]
    pub fn from_vars(lookup: impl Fn(&str) -> Option<OsString>) -> Self {
        Self {
            home: lookup("HOME"),
            xdg_config_home: lookup("XDG_CONFIG_HOME"),
            xdg_data_home: lookup("XDG_DATA_HOME"),
            xdg_runtime_dir: lookup("XDG_RUNTIME_DIR"),
            dirs: lookup(DIRS),
            root: lookup(ROOT),
            config_dir: lookup(CONFIG_DIR),
            data_dir: lookup(DATA_DIR),
            socket: lookup(SOCKET),
        }
    }
}

/// Where everything is. Every path is absolute.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Places {
    /// The root: `repos/`, `workspaces/` and `archived-contexts/`.
    pub root: PathBuf,
    /// Where `config.json` is.
    pub config_dir: PathBuf,
    /// The store, logs and the daemon's other files.
    pub data_dir: PathBuf,
    /// The daemon's socket.
    pub socket: PathBuf,
}

impl Places {
    /// Every place under `dir`, as [`DIRS`] lays them out: `root/`,
    /// `config/`, `data/` and `run/daemon.sock`. Short, so the socket's path
    /// fits in `sun_path` even under a deep temporary directory.
    #[must_use]
    pub fn under(dir: &Path) -> Self {
        Self {
            root: dir.join("root"),
            config_dir: dir.join("config"),
            data_dir: dir.join("data"),
            socket: dir.join("run").join("daemon.sock"),
        }
    }

    /// Where cloned Projects go: `<root>/repos/<repo-slug>`.
    #[must_use]
    pub fn repos(&self) -> PathBuf {
        self.root.join("repos")
    }

    /// Where worktrees go: `<root>/workspaces/<repo-slug>/<workspace-slug>`.
    #[must_use]
    pub fn workspaces(&self) -> PathBuf {
        self.root.join("workspaces")
    }

    /// Where archived `.context/` folders go:
    /// `<root>/archived-contexts/<repo-slug>/<workspace-slug>-<timestamp>`.
    #[must_use]
    pub fn archived_contexts(&self) -> PathBuf {
        self.root.join("archived-contexts")
    }

    /// `config.json`.
    #[must_use]
    pub fn config_file(&self) -> PathBuf {
        self.config_dir.join(crate::config::FILE)
    }

    /// The SQLite file of the log and the local tables.
    #[must_use]
    pub fn database(&self) -> PathBuf {
        self.data_dir.join("store.sqlite3")
    }

    /// The daemon's own log, when it runs detached.
    #[must_use]
    pub fn log_file(&self) -> PathBuf {
        self.data_dir.join("daemon.log")
    }

    /// The app's own view state: what is open, the sidebar's order and
    /// collapse, the window's size (ADR 0105: the app keeps only view
    /// state).
    #[must_use]
    pub fn app_layout(&self) -> PathBuf {
        self.data_dir.join("app").join("layout.json")
    }

    /// The directory of the app's single-instance socket and lock, beside
    /// the daemon's socket (phase 7 Q15).
    #[must_use]
    pub fn app_instance_dir(&self) -> PathBuf {
        self.socket
            .parent()
            .map_or_else(|| self.data_dir.clone(), Path::to_path_buf)
    }

    /// The output of `workspace`'s setup script.
    #[must_use]
    pub fn setup_log(&self, workspace: WorkspaceId) -> PathBuf {
        self.data_dir
            .join("logs")
            .join("setup")
            .join(format!("{workspace}.log"))
    }
}

/// Why the places couldn't be worked out.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlacesError {
    /// A variable holds a relative path.
    #[error("{variable} is not an absolute path")]
    Relative {
        /// The variable.
        variable: &'static str,
    },
    /// A variable a default needs isn't set, such as `HOME`, or
    /// `XDG_RUNTIME_DIR` for the socket on Linux.
    #[error("{variable} is not set")]
    Unset {
        /// The variable.
        variable: &'static str,
    },
}

/// The places, from the variables in `env`. Per place, its own variable
/// wins, then [`DIRS`], then the default:
///
/// | Place | Linux | macOS |
/// | --- | --- | --- |
/// | root | `~/Ensemblr-next` | `~/Ensemblr-next` |
/// | config | `$XDG_CONFIG_HOME/ensemblr-next`, or `~/.config/ensemblr-next` | `~/Library/Application Support/Ensemblr Next` |
/// | data | `$XDG_DATA_HOME/ensemblr-next`, or `~/.local/share/ensemblr-next` | the same as config |
/// | socket | `$XDG_RUNTIME_DIR/ensemblr-next/daemon.sock` | `daemon.sock` in the data directory |
///
/// An empty variable counts as unset. An `XDG_*` variable that isn't an
/// absolute path is ignored, as the XDG specification says; an
/// `ENSEMBLR_NEXT_*` one, or `HOME`, is an error.
///
/// # Errors
///
/// [`PlacesError::Relative`] for a relative path, [`PlacesError::Unset`]
/// for a missing variable a default needs.
pub fn resolve(env: &Env, platform: Platform) -> Result<Places, PlacesError> {
    let under = own(env.dirs.as_ref(), DIRS)?.map(|dir| Places::under(&dir));
    let under = under.as_ref();
    let root = place(env.root.as_ref(), ROOT, under.map(|p| &p.root), || {
        Ok(home(env)?.join("Ensemblr-next"))
    })?;
    let config_dir = place(
        env.config_dir.as_ref(),
        CONFIG_DIR,
        under.map(|p| &p.config_dir),
        || default_config_dir(env, platform),
    )?;
    let data_dir = place(
        env.data_dir.as_ref(),
        DATA_DIR,
        under.map(|p| &p.data_dir),
        || default_data_dir(env, platform),
    )?;
    let socket = place(
        env.socket.as_ref(),
        SOCKET,
        under.map(|p| &p.socket),
        || default_socket(env, platform, &data_dir),
    )?;
    Ok(Places {
        root,
        config_dir,
        data_dir,
        socket,
    })
}

fn default_config_dir(env: &Env, platform: Platform) -> Result<PathBuf, PlacesError> {
    match platform {
        Platform::Linux => Ok(xdg_or(env, env.xdg_config_home.as_ref(), ".config")?.join(NEXT)),
        Platform::Macos => application_support(env),
    }
}

fn default_data_dir(env: &Env, platform: Platform) -> Result<PathBuf, PlacesError> {
    match platform {
        Platform::Linux => Ok(xdg_or(env, env.xdg_data_home.as_ref(), ".local/share")?.join(NEXT)),
        Platform::Macos => application_support(env),
    }
}

fn default_socket(env: &Env, platform: Platform, data_dir: &Path) -> Result<PathBuf, PlacesError> {
    match platform {
        Platform::Linux => xdg(env.xdg_runtime_dir.as_ref())
            .map(|dir| dir.join(NEXT).join("daemon.sock"))
            .ok_or(PlacesError::Unset {
                variable: "XDG_RUNTIME_DIR",
            }),
        Platform::Macos => Ok(data_dir.join("daemon.sock")),
    }
}

/// The directory name Ensemblr Next's XDG places have.
const NEXT: &str = "ensemblr-next";

/// One place: its own variable, else where [`DIRS`] puts it, else
/// `default`.
fn place(
    value: Option<&OsString>,
    variable: &'static str,
    under: Option<&PathBuf>,
    default: impl FnOnce() -> Result<PathBuf, PlacesError>,
) -> Result<PathBuf, PlacesError> {
    match own(value, variable)? {
        Some(path) => Ok(path),
        None => under.cloned().map_or_else(default, Ok),
    }
}

/// An XDG directory, else `relative` under `HOME`.
fn xdg_or(env: &Env, value: Option<&OsString>, relative: &str) -> Result<PathBuf, PlacesError> {
    xdg(value).map_or_else(|| Ok(home(env)?.join(relative)), Ok)
}

/// `~/Library/Application Support/Ensemblr Next`.
fn application_support(env: &Env) -> Result<PathBuf, PlacesError> {
    Ok(home(env)?.join("Library/Application Support/Ensemblr Next"))
}

/// One of the `ENSEMBLR_NEXT_*` variables: unset or empty is `None`, a
/// relative path an error.
fn own(value: Option<&OsString>, variable: &'static str) -> Result<Option<PathBuf>, PlacesError> {
    match value.filter(|value| !value.is_empty()).map(PathBuf::from) {
        Some(path) if path.is_relative() => Err(PlacesError::Relative { variable }),
        path => Ok(path),
    }
}

/// `HOME`, which every default but the socket's needs.
fn home(env: &Env) -> Result<PathBuf, PlacesError> {
    own(env.home.as_ref(), "HOME")?.ok_or(PlacesError::Unset { variable: "HOME" })
}

/// An `XDG_*` variable, when it holds an absolute path.
fn xdg(value: Option<&OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

/// What Ensemblr Next must never touch, under the home directory: Ensemblr
/// 0.2's root and state, and Concierge's state.
const FORBIDDEN: [&str; 7] = [
    "Ensemblr",
    ".config/ensemblr",
    ".local/share/ensemblr",
    "Library/Application Support/Ensemblr",
    ".config/concierge",
    ".local/share/concierge",
    "Library/Application Support/Concierge",
];

/// The first of `places` that is, or is under, a place Ensemblr Next must
/// never touch: `~/Ensemblr`, `~/.config/ensemblr`,
/// `~/.local/share/ensemblr`, `~/Library/Application Support/Ensemblr`, or
/// any of Concierge's. Compared by component, so `~/Ensemblr-next` is not
/// flagged, ignoring ASCII case, as macOS's file system does, and after
/// resolving `..`. The daemon refuses to start on `Some`.
#[must_use]
pub fn forbidden(places: &Places, home: &Path) -> Option<PathBuf> {
    let home = lexical(home);
    [
        &places.root,
        &places.config_dir,
        &places.data_dir,
        &places.socket,
    ]
    .into_iter()
    .find(|place| {
        let place = lexical(place);
        FORBIDDEN
            .iter()
            .any(|dir| is_within(&place, &home.join(dir)))
    })
    .cloned()
}

/// `path` with `.` and `..` resolved by name, without asking the file
/// system.
pub(crate) fn lexical(path: &Path) -> PathBuf {
    path.components()
        .fold(PathBuf::new(), |mut resolved, component| {
            match component {
                Component::ParentDir => {
                    resolved.pop();
                }
                Component::CurDir => {}
                other => resolved.push(other),
            }
            resolved
        })
}

/// Whether `path` is `dir` or under it, component by component, ignoring
/// ASCII case.
fn is_within(path: &Path, dir: &Path) -> bool {
    let mut components = path.components();
    dir.components().all(|expected| {
        components
            .next()
            .is_some_and(|component| component.as_os_str().eq_ignore_ascii_case(expected))
    })
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use super::{Env, Places, PlacesError, Platform, forbidden, resolve};

    fn env(vars: &[(&str, &str)]) -> Env {
        Env::from_vars(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        })
    }

    const LINUX: &[(&str, &str)] = &[("HOME", "/h"), ("XDG_RUNTIME_DIR", "/run/user/1000")];

    #[test]
    fn linux_defaults_follow_xdg() {
        let places = resolve(&env(LINUX), Platform::Linux).unwrap();

        assert_eq!(
            places,
            Places {
                root: "/h/Ensemblr-next".into(),
                config_dir: "/h/.config/ensemblr-next".into(),
                data_dir: "/h/.local/share/ensemblr-next".into(),
                socket: "/run/user/1000/ensemblr-next/daemon.sock".into(),
            }
        );
    }

    #[test]
    fn xdg_homes_move_config_and_data() {
        let vars = [
            ("HOME", "/h"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
            ("XDG_CONFIG_HOME", "/xdg/config"),
            ("XDG_DATA_HOME", "/xdg/data"),
        ];

        let places = resolve(&env(&vars), Platform::Linux).unwrap();

        assert_eq!(places.config_dir, Path::new("/xdg/config/ensemblr-next"));
        assert_eq!(places.data_dir, Path::new("/xdg/data/ensemblr-next"));
    }

    #[test]
    fn a_relative_xdg_home_is_ignored() {
        let vars = [
            ("HOME", "/h"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
            ("XDG_CONFIG_HOME", "config"),
        ];

        let places = resolve(&env(&vars), Platform::Linux).unwrap();

        assert_eq!(places.config_dir, Path::new("/h/.config/ensemblr-next"));
    }

    #[test]
    fn dirs_moves_all_four_places() {
        let vars = [("HOME", "/h"), ("ENSEMBLR_NEXT_DIRS", "/tmp/e")];

        let places = resolve(&env(&vars), Platform::Linux).unwrap();

        assert_eq!(places, Places::under(Path::new("/tmp/e")));
        assert_eq!(places.socket, Path::new("/tmp/e/run/daemon.sock"));
    }

    #[test]
    fn each_variable_wins_over_dirs() {
        let vars = [
            ("ENSEMBLR_NEXT_DIRS", "/tmp/e"),
            ("ENSEMBLR_NEXT_ROOT", "/r"),
            ("ENSEMBLR_NEXT_CONFIG_DIR", "/c"),
            ("ENSEMBLR_NEXT_DATA_DIR", "/d"),
            ("ENSEMBLR_NEXT_SOCKET", "/s.sock"),
        ];

        let places = resolve(&env(&vars), Platform::Linux).unwrap();

        assert_eq!(
            places,
            Places {
                root: "/r".into(),
                config_dir: "/c".into(),
                data_dir: "/d".into(),
                socket: "/s.sock".into(),
            }
        );
    }

    #[test]
    fn one_variable_moves_only_its_place() {
        let vars = [
            ("ENSEMBLR_NEXT_DIRS", "/tmp/e"),
            ("ENSEMBLR_NEXT_ROOT", "/r"),
        ];

        let places = resolve(&env(&vars), Platform::Linux).unwrap();

        assert_eq!(places.root, Path::new("/r"));
        assert_eq!(places.data_dir, Path::new("/tmp/e/data"));
    }

    #[test]
    fn a_relative_value_is_an_error() {
        for variable in super::VARIABLES {
            let vars = [
                ("HOME", "/h"),
                ("XDG_RUNTIME_DIR", "/run"),
                (variable, "rel"),
            ];

            assert_eq!(
                resolve(&env(&vars), Platform::Linux),
                Err(PlacesError::Relative { variable }),
                "{variable}"
            );
        }
    }

    #[test]
    fn the_linux_socket_needs_a_runtime_directory() {
        let vars = [("HOME", "/h")];

        assert_eq!(
            resolve(&env(&vars), Platform::Linux),
            Err(PlacesError::Unset {
                variable: "XDG_RUNTIME_DIR"
            })
        );
    }

    #[test]
    fn the_defaults_need_a_home() {
        assert_eq!(
            resolve(&env(&[("XDG_RUNTIME_DIR", "/run")]), Platform::Linux),
            Err(PlacesError::Unset { variable: "HOME" })
        );
    }

    #[test]
    fn macos_keeps_config_data_and_socket_in_application_support() {
        let places = resolve(&env(&[("HOME", "/Users/u")]), Platform::Macos).unwrap();
        let support = PathBuf::from("/Users/u/Library/Application Support/Ensemblr Next");

        assert_eq!(places.root, Path::new("/Users/u/Ensemblr-next"));
        assert_eq!(places.config_dir, support);
        assert_eq!(places.data_dir, support);
        assert_eq!(places.socket, support.join("daemon.sock"));
    }

    #[test]
    fn the_defaults_touch_nothing_of_ensemblr_or_concierge() {
        for platform in [Platform::Linux, Platform::Macos] {
            let places = resolve(&env(LINUX), platform).unwrap();

            assert_eq!(forbidden(&places, Path::new("/h")), None, "{platform:?}");
            for place in [
                &places.root,
                &places.config_dir,
                &places.data_dir,
                &places.socket,
            ] {
                assert!(!place.starts_with("/h/Ensemblr"), "{place:?}");
                assert!(!place.starts_with("/h/.config/ensemblr"), "{place:?}");
            }
        }
    }

    #[test]
    fn a_place_under_ensemblr_or_concierge_is_forbidden() {
        let home = Path::new("/h");
        for dir in [
            "/h/Ensemblr",
            "/h/Ensemblr/repos",
            "/h/.config/ensemblr",
            "/h/.local/share/ensemblr/x",
            "/h/Library/Application Support/Ensemblr",
            "/h/.config/concierge",
            "/h/.local/share/concierge",
            "/h/Library/Application Support/Concierge/x",
            "/h/ensemblr",
            "/h/x/../Ensemblr",
        ] {
            let places = Places {
                data_dir: PathBuf::from(dir),
                ..Places::under(Path::new("/tmp/e"))
            };

            assert_eq!(forbidden(&places, home), Some(PathBuf::from(dir)), "{dir}");
        }
    }

    #[test]
    fn a_sibling_with_a_longer_name_is_not_forbidden() {
        let places = Places {
            root: "/h/Ensemblr-next".into(),
            config_dir: "/h/.config/ensemblr-next".into(),
            data_dir: "/h/.local/share/concierge-old".into(),
            socket: "/h/Library/Application Support/Ensemblr Next/daemon.sock".into(),
        };

        assert_eq!(forbidden(&places, Path::new("/h")), None);
    }
}
