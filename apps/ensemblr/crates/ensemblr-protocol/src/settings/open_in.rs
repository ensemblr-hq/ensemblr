//! Open in's targets (phase 15 §1.12; Ensemblr 0.2 ADR 0028).

use std::path::PathBuf;

use ensemblr_core::desktop_entry::TargetKind;
use serde::{Deserialize, Serialize};

/// An editor, terminal or file manager a Workspace's folder can open in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenTarget {
    /// Its id: the desktop file's id on Linux, `code.desktop` say.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is.
    pub kind: TargetKind,
    /// Its icon, a PNG or an SVG, when one was found.
    pub icon: Option<PathBuf>,
    /// It has an SSH mode, so it can open a folder on another Machine: VS
    /// Code, VS Code Insiders, Cursor and Zed (ADR 0193).
    #[serde(default)]
    pub ssh: bool,
}

/// A folder on another Machine, for an editor's SSH mode to open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteFolder {
    /// The host, as the app reaches it.
    pub host: String,
    /// The user to log in as.
    pub user: Option<String>,
    /// The port, when it isn't 22.
    pub port: Option<u16>,
    /// The folder's absolute path there.
    pub path: String,
}

/// What a launched program needs from the app's session: the daemon may
/// run without it, under systemd.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchEnv {
    /// `XDG_ACTIVATION_TOKEN`, so the compositor lets it take focus.
    pub activation_token: Option<String>,
    /// `WAYLAND_DISPLAY`, `DISPLAY` and the like, as the app has them.
    pub display: Vec<(String, String)>,
}
