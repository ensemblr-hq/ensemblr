//! The way the daemon starts its own processes (ADR 0106): git, gh, and a
//! Workspace's archive script. Nothing else calls `Command::new`. The
//! other way is the terminal service (`crate::terminals`, phase 9), which
//! starts everything a person or a script watches in a PTY, with an
//! environment of its own that has none of [`QUIET`].
//!
//! Every child loses every inherited `ENSEMBLR_*` variable, Ensemblr 0.2's
//! control token among them, gets the daemon's `PATH` and the login
//! shell's SSH agent ([`adopt_login_agent`]), and can't stop to ask for a
//! password. The rest of the environment passes through, because commands
//! such as `nix develop` need it. A Workspace's processes get
//! `ensemblr_core::env::workspace_env` on top.

use std::ffi::{OsStr, OsString};
use std::process::Stdio;

use ensemblr_core::env::is_scrubbed;
use tokio::process::Command;

use crate::config::{Config, EnvChanges};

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

/// The variables that say which SSH agent `ssh` asks for keys: its socket
/// first.
const SSH_AGENT: [&str; 2] = ["SSH_AUTH_SOCK", "SSH_AGENT_PID"];

/// A command for `program` with the daemon's environment: no inherited
/// `ENSEMBLR_*` or AppImage runtime variables, `config`'s `PATH`, its SSH agent once known, [`QUIET`],
/// nothing on standard input, and killed when dropped.
pub(crate) fn command(config: &Config, program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    std::env::vars_os()
        .filter(|(name, _)| is_scrubbed(name))
        .for_each(|(name, _)| {
            command.env_remove(name);
        });
    for (name, value) in config.ssh_agent.get().into_iter().flatten() {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    command
        .env("PATH", &config.path)
        .envs(QUIET)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    command
}

/// Asks the user's login shell which SSH agent it uses, and hands that one
/// to every child [`command`] starts from then on. The daemon inherits the
/// desktop session's agent, which can be another: on NixOS with gpg-agent's
/// SSH support, gpg-agent's, which asks for a key's passphrase each time
/// its cache runs out while the shell's agent holds the key unlocked. The
/// Sessions and the terminals already run with the shell's; Ensemblr 0.2
/// ran its own git and gh with it too.
///
/// shortcut: asked once per daemon run, so an agent restarted on another
/// socket counts from the next start.
pub(crate) async fn adopt_login_agent(config: &Config) {
    let agent = ssh_agent(&ensemblr_harness::user_login_environment().await);
    if let Some((_, Some(socket))) = agent.first() {
        tracing::info!(socket = %socket.display(), "git and gh use the login shell's SSH agent");
    } else {
        tracing::info!("the login shell names no SSH agent; git and gh keep the daemon's");
    }
    let _first = config.ssh_agent.set(agent);
}

/// The SSH agent `environment` names, as variables to set or remove so that
/// the socket and the process never disagree; nothing when it names no
/// socket.
fn ssh_agent(environment: &[(OsString, OsString)]) -> EnvChanges {
    let value = |wanted: &str| {
        environment
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.clone())
            .filter(|value| !value.is_empty())
    };
    if value(SSH_AGENT[0]).is_none() {
        return Vec::new();
    }
    SSH_AGENT
        .iter()
        .map(|&name| (OsString::from(name), value(name)))
        .collect()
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
    signal_group(leader, rustix::process::Signal::TERM);
}

/// Sends `signal` to the process group `leader` leads. A group that has
/// gone already is no error.
pub(crate) fn signal_group(leader: u32, signal: rustix::process::Signal) {
    let Some(pid) = i32::try_from(leader)
        .ok()
        .and_then(rustix::process::Pid::from_raw)
    else {
        return;
    };
    if let Err(error) = rustix::process::kill_process_group(pid, signal)
        && error != rustix::io::Errno::SRCH
    {
        tracing::warn!(%error, leader, ?signal, "couldn't signal a script's process group");
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;
    use std::path::PathBuf;

    use ensemblr_core::paths::Places;

    use super::{command, script, ssh_agent};
    use crate::config::{Config, EnvChanges};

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

    #[test]
    fn a_child_uses_the_login_shells_ssh_agent_once_it_is_known() {
        let config = config();
        let before = command(&config, "git");
        config
            .ssh_agent
            .set(ssh_agent(&[("SSH_AUTH_SOCK".into(), "/agent.sock".into())]))
            .unwrap();
        let after = command(&config, "git");
        let envs: Vec<_> = after.as_std().get_envs().collect();

        assert!(
            !before
                .as_std()
                .get_envs()
                .any(|(name, _)| name == "SSH_AUTH_SOCK")
        );
        assert!(envs.contains(&(OsStr::new("SSH_AUTH_SOCK"), Some(OsStr::new("/agent.sock")))));
        // The daemon's own agent process isn't the shell's socket's.
        assert!(envs.contains(&(OsStr::new("SSH_AGENT_PID"), None)));
    }

    #[test]
    fn a_login_shell_without_an_agent_socket_changes_nothing() {
        let environment = [
            ("SSH_AUTH_SOCK".into(), "".into()),
            ("SSH_AGENT_PID".into(), "42".into()),
        ];

        assert_eq!(ssh_agent(&environment), EnvChanges::new());
        assert_eq!(ssh_agent(&[]), EnvChanges::new());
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
