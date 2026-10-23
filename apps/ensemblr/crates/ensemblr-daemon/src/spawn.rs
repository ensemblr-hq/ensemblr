//! The one way the daemon starts a process (ADR 0106). Nothing else calls
//! `Command::new`.
//!
//! Every child loses every inherited `ENSEMBLR_*` variable, Ensemblr 0.2's
//! control token among them, gets the daemon's `PATH`, and can't stop to
//! ask for a password. The rest of the environment passes through, because
//! setup commands such as `nix develop` need it. A Workspace's processes
//! get `ensemblr_core::env::workspace_env` on top.
#![expect(dead_code, reason = "step 0: gh, git and setup call it")]

use std::ffi::OsStr;
use std::process::Stdio;

use ensemblr_core::env::is_inherited_ensemblr;
use tokio::process::Command;

use crate::config::Config;

/// What every child gets so that it never prompts or decorates its output.
const QUIET: [(&str, &str); 5] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
    ("GH_PROMPT_DISABLED", "1"),
    ("GH_NO_UPDATE_NOTIFIER", "1"),
    ("NO_COLOR", "1"),
];

/// A command for `program` with the daemon's environment: no inherited
/// `ENSEMBLR_*`, `config`'s `PATH`, [`QUIET`], nothing on standard input,
/// and killed when dropped.
pub(crate) fn command(config: &Config, program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    std::env::vars_os()
        .filter(|(name, _)| is_inherited_ensemblr(name))
        .for_each(|(name, _)| {
            command.env_remove(name);
        });
    command
        .env("PATH", &config.path)
        .envs(QUIET)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    command
}
