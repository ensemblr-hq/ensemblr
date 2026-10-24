//! The environment of the processes the daemon starts (ADR 0106, 0107).
//!
//! Nothing trusts an inherited `ENSEMBLR_*` variable: Ensemblr 0.2 sets
//! them in every terminal, the control server's token among them. The
//! daemon removes them all from every child ([`is_inherited_ensemblr`]) and
//! gives a Workspace's processes its own ([`workspace_env`]).

use std::ffi::{OsStr, OsString};
use std::path::Path;

/// The Workspace's name.
pub const WORKSPACE_NAME: &str = "ENSEMBLR_WORKSPACE_NAME";
/// The Workspace's worktree.
pub const WORKSPACE_PATH: &str = "ENSEMBLR_WORKSPACE_PATH";
/// The root.
pub const ROOT_PATH: &str = "ENSEMBLR_ROOT_PATH";
/// The Workspace's Base branch. Unset when none is known.
pub const DEFAULT_BRANCH: &str = "ENSEMBLR_DEFAULT_BRANCH";
/// The Workspace's port.
pub const PORT: &str = "ENSEMBLR_PORT";

/// `1` turns the fake Harness on in the daemon (phase 5). Unset, as in a
/// release build's default config, a `fake/…` model is refused with
/// `harness_unavailable`. The daemon reads the five below only with it on.
pub const FAKE_HARNESS: &str = "ENSEMBLR_NEXT_FAKE_HARNESS";
/// The absolute directory of the fake's `*.jsonl` scripts. Required with
/// [`FAKE_HARNESS`]; a missing or unparseable one stops the daemon from
/// starting, naming the file and line.
pub const FAKE_SCRIPTS: &str = "ENSEMBLR_NEXT_FAKE_SCRIPTS";
/// How much faster than real time the fake plays, above 0: `2` halves
/// every duration. Default 1.
pub const FAKE_RATE: &str = "ENSEMBLR_NEXT_FAKE_RATE";
/// The seed of the fake's generated text and timing. Default 1.
pub const FAKE_SEED: &str = "ENSEMBLR_NEXT_FAKE_SEED";
/// Every how many deltas the fake appends a latency stamp, `[[t:N]]`.
/// Unset: none.
pub const FAKE_STAMP_EVERY: &str = "ENSEMBLR_NEXT_FAKE_STAMP_EVERY";
/// The bench's slow mode: milliseconds every fake event waits, behind one
/// lock for the whole daemon. Unset: none.
pub const FAKE_STALL_MS: &str = "ENSEMBLR_NEXT_FAKE_STALL_MS";

/// `0` keeps the daemon from looking for Claude Code, Codex and Pi (phase
/// 6): the tests that start its binary set it, so they never run the
/// user's own agents. Unset or anything else, it looks for them.
pub const HARNESSES: &str = "ENSEMBLR_NEXT_HARNESSES";

/// Whether `name` is an `ENSEMBLR_*` variable, `ENSEMBLR_NEXT_*` and
/// `ENSEMBLR_CONTROL_*` included. The daemon removes every one of them from
/// every process it starts.
#[must_use]
pub fn is_inherited_ensemblr(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b"ENSEMBLR_")
}

/// Whether `name` is one of Ensemblr Next's own `ENSEMBLR_NEXT_*`
/// variables. Only a client starting the daemon passes these on, so the
/// daemon finds the same places it does.
#[must_use]
pub fn is_ours(name: &OsStr) -> bool {
    name.as_encoded_bytes().starts_with(b"ENSEMBLR_NEXT_")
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
