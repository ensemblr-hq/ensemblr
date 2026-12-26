//! The environment of the processes the daemon starts (ADR 0106, 0107).
//!
//! Nothing trusts an inherited `ENSEMBLR_*` variable: Ensemblr 0.2 sets
//! them in every terminal, the control server's token among them. The
//! daemon removes them all from every child ([`is_inherited_ensemblr`]) and
//! gives a Workspace's processes its own ([`workspace_env`]).

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::product::Channel;

/// The Workspace's name.
pub const WORKSPACE_NAME: &str = "ENSEMBLR_WORKSPACE_NAME";
/// The Workspace's worktree.
pub const WORKSPACE_PATH: &str = "ENSEMBLR_WORKSPACE_PATH";
/// The root.
pub const ROOT_PATH: &str = "ENSEMBLR_ROOT_PATH";
/// The root worktree's folder, set only for a process in a Child worktree,
/// whose [`WORKSPACE_PATH`] then names the child (ADR 0205).
pub const ROOT_WORKTREE: &str = "ENSEMBLR_ROOT_WORKTREE";
/// The Workspace's Base branch. Unset when none is known.
pub const DEFAULT_BRANCH: &str = "ENSEMBLR_DEFAULT_BRANCH";
/// The Workspace's port.
pub const PORT: &str = "ENSEMBLR_PORT";

/// `1` turns the fake Harness on in the daemon (phase 5). Unset, as in a
/// release build's default config, a `fake/…` model is refused with
/// `harness_unavailable`. The daemon reads the five below only with it on.
pub const FAKE_HARNESS: &str = "ENSEMBLR_FAKE_HARNESS";
/// The absolute directory of the fake's `*.jsonl` scripts. Required with
/// [`FAKE_HARNESS`]; a missing or unparseable one stops the daemon from
/// starting, naming the file and line.
pub const FAKE_SCRIPTS: &str = "ENSEMBLR_FAKE_SCRIPTS";
/// How much faster than real time the fake plays, above 0: `2` halves
/// every duration. Default 1.
pub const FAKE_RATE: &str = "ENSEMBLR_FAKE_RATE";
/// The seed of the fake's generated text and timing. Default 1.
pub const FAKE_SEED: &str = "ENSEMBLR_FAKE_SEED";
/// Every how many deltas the fake appends a latency stamp, `[[t:N]]`.
/// Unset: none.
pub const FAKE_STAMP_EVERY: &str = "ENSEMBLR_FAKE_STAMP_EVERY";
/// The bench's slow mode: milliseconds every fake event waits, behind one
/// lock for the whole daemon. Unset: none.
pub const FAKE_STALL_MS: &str = "ENSEMBLR_FAKE_STALL_MS";

/// `0` keeps the daemon from looking for Claude Code, Codex and Pi (phase
/// 6): the tests that start its binary set it, so they never run the
/// user's own agents. Unset or anything else, it looks for them.
pub const HARNESSES: &str = "ENSEMBLR_HARNESSES";

/// The session variables a program launched for the user takes from the
/// session that asked, which a daemon under systemd may lack. The app and the
/// CLI send these, and the daemon passes on nothing else they send.
pub const DISPLAY_VARIABLES: [&str; 6] = [
    "WAYLAND_DISPLAY",
    "DISPLAY",
    "XDG_SESSION_TYPE",
    "XDG_CURRENT_DESKTOP",
    "DBUS_SESSION_BUS_ADDRESS",
    "DESKTOP_STARTUP_ID",
];

/// Whether `name` is an `ENSEMBLR_*` variable, the overrides of
/// [`crate::product::ProductEnvironment`] and `ENSEMBLR_CONTROL_*` included.
/// The daemon removes every one of them from every process it starts, and
/// then adds the Workspace variables the process needs: it never exports an
/// override.
#[must_use]
pub fn is_inherited_ensemblr(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b"ENSEMBLR_")
}

/// Whether the daemon removes `name`, as inherited, from every process it
/// starts: an `ENSEMBLR_*` variable ([`is_inherited_ensemblr`]) or what the
/// AppImage runtime leaves behind ([`crate::appimage::is_leaked`]). Only the
/// daemon uses this one; a client starting the daemon keeps `APPIMAGE` and
/// `APPDIR` in its environment.
#[must_use]
pub fn is_scrubbed(name: &OsStr) -> bool {
    is_inherited_ensemblr(name) || crate::appimage::is_leaked(name)
}

/// Whether `name` is one of the overrides of
/// [`crate::product::ProductEnvironment`]. Only a client starting the daemon
/// passes these on, so the daemon finds the same places it does.
#[must_use]
pub fn is_ours(name: &OsStr, channel: Channel) -> bool {
    channel
        .spec()
        .environment
        .variables()
        .iter()
        .any(|variable| name == OsStr::new(variable))
}

/// What a Workspace's processes are told about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceVars<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its worktree.
    pub path: &'a Path,
    /// The root.
    pub root: &'a Path,
    /// Its Base branch, if one is known.
    pub default_branch: Option<&'a str>,
    /// Its port.
    pub port: u16,
}

/// The reserved variables for `vars`, in a fixed order.
/// [`DEFAULT_BRANCH`] is left out when no Base branch is known.
#[must_use]
pub fn workspace_env(vars: &WorkspaceVars<'_>) -> Vec<(&'static str, OsString)> {
    let mut env = vec![
        (WORKSPACE_NAME, OsString::from(vars.name)),
        (WORKSPACE_PATH, vars.path.as_os_str().to_owned()),
        (ROOT_PATH, vars.root.as_os_str().to_owned()),
    ];
    if let Some(branch) = vars.default_branch {
        env.push((DEFAULT_BRANCH, OsString::from(branch)));
    }
    env.push((PORT, OsString::from(vars.port.to_string())));
    env
}

/// Reserved variables given to Workspaces, control clients and SSH's askpass.
/// No override of
/// [`crate::product::ProductEnvironment`] shares a name with one.
#[must_use]
pub const fn workspace_variables() -> [&'static str; 9] {
    [
        WORKSPACE_NAME,
        WORKSPACE_PATH,
        ROOT_PATH,
        ROOT_WORKTREE,
        DEFAULT_BRANCH,
        PORT,
        "ENSEMBLR_CONTROL_URL",
        "ENSEMBLR_CONTROL_TOKEN",
        "ENSEMBLR_ASKPASS",
    ]
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use super::{is_inherited_ensemblr, is_ours, is_scrubbed, workspace_variables};
    use crate::product::Channel;

    #[test]
    fn the_client_allowlist_is_exact() {
        assert!(is_ours(OsStr::new("ENSEMBLR_ROOT"), Channel::Release));
        assert!(is_ours(OsStr::new("ENSEMBLR_HARNESSES"), Channel::Release));
        assert!(is_ours(
            OsStr::new("ENSEMBLR_KEYRING_SERVICE"),
            Channel::Release
        ));
        for denied in [
            "ENSEMBLR_ROOT_PATH",
            "ENSEMBLR_CONTROL_TOKEN",
            "ENSEMBLR_UPDATE_POLICY",
            "ENSEMBLR_CHANNEL",
            "ENSEMBLR_ROOT_EXTRA",
            "ENSEMBLR_ROOT_OLD",
            "ENSEMBLR_NEXT_ROOT",
        ] {
            assert!(!is_ours(OsStr::new(denied), Channel::Release), "{denied}");
            assert!(is_inherited_ensemblr(OsStr::new(denied)), "{denied}");
        }
    }

    #[test]
    fn no_override_is_a_workspace_variable() {
        let overrides = Channel::Release.spec().environment.variables();

        for workspace in workspace_variables() {
            assert!(
                !overrides.contains(&workspace),
                "{workspace} is both an override and a Workspace variable"
            );
        }
    }

    #[test]
    fn every_override_is_scrubbed_from_daemon_children() {
        for name in Channel::Release.spec().environment.variables() {
            assert!(is_inherited_ensemblr(OsStr::new(name)), "{name}");
        }
    }

    #[test]
    fn every_ensemblr_variable_is_scrubbed_from_daemon_children() {
        assert!(is_inherited_ensemblr(OsStr::new(
            "ENSEMBLR_ANY_FUTURE_VALUE"
        )));
        assert!(!is_inherited_ensemblr(OsStr::new("NOT_ENSEMBLR_ROOT")));
    }

    #[test]
    fn the_daemon_scrubs_the_appimage_runtimes_variables_too() {
        for name in ["ARGV0", "APPIMAGE", "ENSEMBLR_ROOT_PATH"] {
            assert!(is_scrubbed(OsStr::new(name)), "{name}");
        }
        assert!(!is_scrubbed(OsStr::new("HOME")));
        assert!(!is_inherited_ensemblr(OsStr::new("ARGV0")));
    }
}
