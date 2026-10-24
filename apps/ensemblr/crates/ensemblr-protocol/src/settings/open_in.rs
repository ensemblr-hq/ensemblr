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
