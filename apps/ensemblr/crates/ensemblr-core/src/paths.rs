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
use std::path::{Path, PathBuf};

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
/// # Errors
///
/// [`PlacesError::Relative`] for a relative path, [`PlacesError::Unset`]
/// for a missing variable a default needs.
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn resolve(env: &Env, platform: Platform) -> Result<Places, PlacesError> {
    let _ = (env, platform);
    unimplemented!()
}

/// The first of `places` that is, or is under, a place Ensemblr Next must
/// never touch: `~/Ensemblr`, `~/.config/ensemblr`,
/// `~/.local/share/ensemblr`, `~/Library/Application Support/Ensemblr`, or
/// any of Concierge's. Compared by component, so `~/Ensemblr-next` is not
/// flagged. The daemon refuses to start on `Some`.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn forbidden(places: &Places, home: &Path) -> Option<PathBuf> {
    let _ = (places, home);
    unimplemented!()
}
