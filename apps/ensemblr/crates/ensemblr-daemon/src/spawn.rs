//! The way the daemon starts its own processes (ADR 0106): git, gh, and a
//! Workspace's archive script. Nothing else calls `Command::new`. The
//! other way is the terminal service (`crate::terminals`, phase 9), which
//! starts everything a person or a script watches in a PTY, with an
//! environment of its own that has none of [`QUIET`].
//!
//! Every child loses every inherited `ENSEMBLR_*` variable, Ensemblr 0.2's
//! control token among them, gets the daemon's `PATH`, and can't stop to
//! ask for a password. The rest of the environment passes through, because
//! commands such as `nix develop` need it. A Workspace's processes get
//! `ensemblr_core::env::workspace_env` on top.

use std::ffi::OsStr;
use std::process::Stdio;

use ensemblr_core::env::is_inherited_ensemblr;
use tokio::process::Command;

use crate::config::Config;

/// What every child gets so that it never prompts or decorates its output.
/// The terminals' environment takes them out again.
pub(crate) const QUIET: [(&str, &str); 5] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
    ("GH_PROMPT_DISABLED", "1"),
    ("GH_NO_UPDATE_NOTIFIER", "1"),
    ("NO_COLOR", "1"),
];

/// The shell program a repository's scripts run in. Its `-c` argument is
/// [`EVAL`], always: the command comes in as `$1`.
const SHELL: &str = "sh";

/// What the shell runs: its first positional parameter, as a script.
const EVAL: &str = "eval \"$1\"";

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

/// A command that runs `script`, a repository's own setup or archive
/// command, through the shell, in a process group of its own so that
/// [`kill_group`] ends everything it started.
pub(crate) fn script(config: &Config, script: &str) -> Command {
    let mut command = command(config, SHELL);
    command
        .args(["-c", EVAL, SHELL])
        .arg(script)
        .process_group(0);
    command
}

/// Ends the process group `leader` leads, which [`script`] made. A group
/// that has gone already is no error.
pub(crate) fn kill_group(leader: u32) {
    let Some(pid) = i32::try_from(leader)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return;
    };
    if let Err(error) = rustix::process::kill_process_group(pid, rustix::process::Signal::TERM)
        && error != rustix::io::Errno::SRCH
    {
        tracing::warn!(%error, leader, "couldn't end a script's process group");
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use ensemblr_core::paths::Places;

    use super::{command, script};
    use crate::config::Config;

    fn config() -> Config {
        Config {
            path: "/nowhere/bin".into(),
            ..Config::new(Places::under(&PathBuf::from("/nowhere")))
        }
    }

    #[test]
    fn a_child_loses_every_inherited_ensemblr_variable() {
        let command = command(&config(), "true");
        let envs: Vec<_> = command.as_std().get_envs().collect();

        for (name, _) in std::env::vars_os()
            .filter(|(name, _)| name.as_encoded_bytes().starts_with(b"ENSEMBLR_"))
        {
            assert!(
                envs.contains(&(name.as_os_str(), None)),
                "{name:?} is passed on"
            );
        }
        assert!(envs.contains(&(OsStr::new("PATH"), Some(OsStr::new("/nowhere/bin")))));
        assert!(envs.contains(&(OsStr::new("GIT_TERMINAL_PROMPT"), Some(OsStr::new("0")))));
    }

    #[tokio::test]
    async fn a_script_runs_its_command_as_the_shells_first_argument() {
        let output = script(
            &Config::new(Places::under(&PathBuf::from("/nowhere"))),
            "printf '%s' \"$0\"; printf ' %s' it ran",
        )
        .output()
        .await
        .unwrap();

        assert!(output.status.success());
        assert_eq!(output.stdout, b"sh it ran");
    }
}
