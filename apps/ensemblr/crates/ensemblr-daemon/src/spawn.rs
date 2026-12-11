//! The way the daemon starts its own processes (ADR 0106): git, gh, and a
//! Workspace's archive script. Nothing else calls `Command::new`. The
//! other way is the terminal service (`crate::terminals`, phase 9), which
//! starts everything a person or a script watches in a PTY, with an
//! environment of its own that has none of [`QUIET`].
//!
//! Every child loses every inherited `ENSEMBLR_*` variable, Ensemblr 0.2's
//! control token among them, gets the daemon's `PATH`, the login shell's SSH
//! agent and, for [`command`] only, the login shell's forge variables
//! ([`adopt_login_environment`], ADR 0240), and can't stop to ask for a
//! password. The rest of the environment passes through, because commands
//! such as `nix develop` need it. A Workspace's processes get
//! `ensemblr_core::env::workspace_env` on top.

use std::ffi::{OsStr, OsString};
use std::process::Stdio;

use ensemblr_core::env::is_scrubbed;
use tokio::process::Command;

use crate::config::{Config, EnvChanges, FORGE_VARIABLES};

/// What every child gets so that it never prompts or decorates its output.
/// The terminals' environment takes them out again.
pub(crate) const QUIET: [(&str, &str); 8] = [
    ("GIT_TERMINAL_PROMPT", "0"),
    ("GCM_INTERACTIVE", "never"),
    ("GH_PROMPT_DISABLED", "1"),
    ("GH_NO_UPDATE_NOTIFIER", "1"),
    ("GLAB_NO_PROMPT", "1"),
    ("GLAB_CHECK_UPDATE", "false"),
    ("GLAB_SEND_TELEMETRY", "false"),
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

/// Builds `program` with `config`'s process settings and one frozen forge
/// environment. Each forge takes its entire family from the login shell when
/// that shell names any of its variables, otherwise from the inherited snapshot.
/// Returns the unstarted command; missing variables are explicitly removed.
pub(crate) fn command(config: &Config, program: impl AsRef<OsStr>) -> Command {
    let mut command = base_command(config, program);
    let inherited = std::env::vars_os().collect::<Vec<_>>();
    for (name, value) in forge_environment(config, &inherited) {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
    command
}

/// Resolves `config`'s forge families against `inherited` without mixing sources.
/// Returns every tracked variable, with absence represented by `None`.
fn forge_environment(config: &Config, inherited: &[(OsString, OsString)]) -> EnvChanges {
    let mut login = Vec::new();
    config
        .login
        .for_each(|name, value| login.push((OsString::from(name), OsString::from(value))));
    FORGE_VARIABLES
        .iter()
        .map(|&name| {
            let github = name.starts_with("GH_") || name.starts_with("GITHUB_");
            let source = if login.iter().any(|(key, _)| {
                let key = key.to_string_lossy();
                (key.starts_with("GH_") || key.starts_with("GITHUB_")) == github
            }) {
                &login
            } else {
                inherited
            };
            let value = source
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
                .filter(|value| !value.is_empty());
            (OsString::from(name), value)
        })
        .collect()
}

/// Reads `name` only from `command`'s frozen overrides, returning nonempty text.
/// Never consults the live login store or inherited process environment.
pub(crate) fn forge_value(command: &Command, name: &str) -> Option<String> {
    command
        .as_std()
        .get_envs()
        .find(|(key, _)| *key == name)
        .and_then(|(_, value)| value)
        .and_then(OsStr::to_str)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

/// Parses `value` as an HTTP authority, dropping its path, case and default port.
/// Returns `None` for malformed hosts, credentials, query strings or fragments.
pub(crate) fn forge_authority(value: &str) -> Option<String> {
    let value = value.trim();
    let address = if value.contains("://") {
        value.to_owned()
    } else {
        format!("https://{value}")
    };
    let url = url::Url::parse(&address).ok()?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    Some(match url.port() {
        Some(port) if port != 443 => format!("{host}:{port}"),
        _ => host,
    })
}

/// Removes `tokens` from `command` unless `target` matches the authority in its
/// frozen `host_variable`, or `default_host`. `config` is retained for callers;
/// it is never reread. Returns nothing and never logs credentials.
pub(crate) fn scope_forge_tokens(
    _config: &Config,
    command: &mut Command,
    target: Option<&str>,
    host_variable: &str,
    default_host: &str,
    tokens: &[&str],
) {
    let origin = forge_value(command, host_variable).unwrap_or_else(|| default_host.to_owned());
    let origin = forge_authority(&origin);
    let target = target.and_then(forge_authority);
    if origin.is_none() || target.is_none() || origin != target {
        for token in tokens {
            command.env_remove(token);
        }
    }
}

/// [`command`] without the login shell's forge variables: what runs code
/// the daemon doesn't own, a repository's archive script or a queued job.
/// A forge token must not reach it (ADR 0240); the daemon's own inherited
/// environment does, as before.
pub(crate) fn base_command(config: &Config, program: impl AsRef<OsStr>) -> Command {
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

/// Asks the user's login shell, once, which SSH agent it uses and which
/// forge variables it sets (ADR 0240), and hands them to every child
/// [`command`] starts from then on. The daemon inherits the desktop
/// session's agent, which can be another: on NixOS with gpg-agent's SSH
/// support, gpg-agent's, which asks for a key's passphrase each time its
/// cache runs out while the shell's agent holds the key unlocked. The
/// Sessions and the terminals already run with the shell's; Ensemblr 0.2
/// ran its own git and gh with it too. A value the shell sets wins over the
/// inherited one; one it doesn't set leaves the inherited one alone. A
/// shell that won't answer changes nothing.
///
/// shortcut: the SSH agent is taken from the first read only, so an agent
/// restarted on another socket counts from the next start; the forge
/// variables follow [`refresh_login_environment`].
///
/// # Arguments
///
/// * `config` - The daemon's configuration, whose stores this fills.
pub(crate) async fn adopt_login_environment(config: &Config) {
    refresh_login_environment(config).await;
}

/// Reads the login shell again, unless one read started within
/// [`crate::config::LOGIN_REREAD`]: then it is a cheap no-op. Setup's Check
/// again and the like call it so that a token the user just exported is
/// used.
///
/// # Arguments
///
/// * `config` - The daemon's configuration, whose forge variables this
///   replaces when the shell answers.
pub(crate) async fn refresh_login_environment(config: &Config) {
    if config.login.begin_read(tokio::time::Instant::now()) {
        take_login_environment(config).await;
    }
}

/// One read of the login shell: the SSH agent (first read only) and the
/// forge variables, logged by name only.
async fn take_login_environment(config: &Config) {
    let environment = config.login.read().await;
    let agent = ssh_agent(&environment);
    if config.ssh_agent.get().is_none() {
        if let Some((_, Some(socket))) = agent.first() {
            tracing::info!(socket = %socket.display(), "git and gh use the login shell's SSH agent");
        } else {
            tracing::info!("the login shell names no SSH agent; git and gh keep the daemon's");
        }
        let _first = config.ssh_agent.set(agent);
    }
    config.login.adopt(&environment);
    tracing::info!(
        forge_variables = ?config.login.names(),
        "the forge CLIs use these variables of the login shell"
    );
}

/// Which forge variables are set, for the diagnostics bundle: by the login
/// shell, or inherited from the daemon's own environment. Never a value.
///
/// # Arguments
///
/// * `config` - The daemon's configuration.
///
/// # Returns
///
/// Each of ADR 0240's variables, in its order, with whether it is set.
pub(crate) fn forge_variable_names_set(config: &Config) -> Vec<(&'static str, bool)> {
    let from_shell = config.login.names();
    FORGE_VARIABLES
        .iter()
        .map(|&name| {
            let set = from_shell.contains(&name)
                || std::env::var_os(name).is_some_and(|value| !value.is_empty());
            (name, set)
        })
        .collect()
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
/// [`kill_group`] ends everything it started. It gets no forge variable of
/// the login shell ([`base_command`]).
pub(crate) fn script(config: &Config, script: &str) -> Command {
    let mut command = base_command(config, SHELL);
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

    use std::ffi::OsString;
    use std::time::Duration;

    use super::{
        QUIET, base_command, command, forge_variable_names_set, refresh_login_environment, script,
        ssh_agent,
    };
    use crate::config::{Config, EnvChanges, LOGIN_REREAD, LoginEnvironment};

    fn config() -> Config {
        Config {
            path: "/nowhere/bin".into(),
            ..Config::new(Places::under(&PathBuf::from("/nowhere")))
        }
    }

    /// Login host-only variables must not relabel an inherited token from another source.
    #[test]
    fn login_host_only_cannot_borrow_an_inherited_token() {
        let config = login_config(&[("GITLAB_URI", "https://corp.example")]);
        let environment = super::forge_environment(
            &config,
            &shell(&[
                ("GITLAB_TOKEN", "fake-inherited"),
                ("GITLAB_HOST", "gitlab.com"),
            ]),
        );
        assert!(environment.contains(&(OsString::from("GITLAB_TOKEN"), None)));
        assert!(environment.contains(&(OsString::from("GITLAB_HOST"), None)));
        assert!(environment.contains(&(
            OsString::from("GITLAB_URI"),
            Some(OsString::from("https://corp.example"))
        )));
    }

    /// A refresh after construction cannot lend an old token to the new authority.
    #[test]
    fn token_scoping_uses_the_commands_frozen_environment() {
        let config = login_config(&[("GITLAB_HOST", "old.example"), ("GITLAB_TOKEN", "fake-old")]);
        let mut child = command(&config, "glab");
        config.login.adopt(&shell(&[
            ("GITLAB_HOST", "new.example"),
            ("GITLAB_TOKEN", "fake-new"),
        ]));
        crate::glab::scope_tokens(&config, &mut child, Some("new.example"));
        assert!(
            child
                .as_std()
                .get_envs()
                .any(|(name, value)| name == "GITLAB_TOKEN" && value.is_none())
        );
        let mut original = command(
            &login_config(&[("GITLAB_HOST", "old.example"), ("GITLAB_TOKEN", "fake-old")]),
            "glab",
        );
        crate::glab::scope_tokens(&config, &mut original, Some("old.example"));
        assert!(
            original.as_std().get_envs().any(
                |(name, value)| name == "GITLAB_TOKEN" && value == Some(OsStr::new("fake-old"))
            )
        );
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

    /// A config whose login shell sets `pairs`.
    fn login_config(pairs: &[(&str, &str)]) -> Config {
        Config {
            login: LoginEnvironment::fixed(shell(pairs)),
            ..config()
        }
    }

    /// `pairs` as a login shell's environment.
    fn shell(pairs: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        pairs
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect()
    }

    /// A command freezes login forge families and explicitly removes absent variables.
    #[test]
    fn a_child_gets_the_forge_variables_the_login_shell_sets_and_no_others() {
        let config = login_config(&[
            ("GITLAB_TOKEN", "glpat-secret-1"),
            ("GH_TOKEN", "ghp-secret-2"),
            ("GITLAB_HOST", ""),
            ("UNRELATED", "x"),
        ]);

        let command = command(&config, "glab");
        let envs: Vec<_> = command.as_std().get_envs().collect();

        assert!(envs.contains(&(
            OsStr::new("GITLAB_TOKEN"),
            Some(OsStr::new("glpat-secret-1"))
        )));
        assert!(envs.contains(&(OsStr::new("GH_TOKEN"), Some(OsStr::new("ghp-secret-2")))));
        for removed in ["GITLAB_HOST", "GITHUB_TOKEN"] {
            assert!(envs.contains(&(OsStr::new(removed), None)));
        }
        assert!(!envs.iter().any(|(name, _)| *name == "UNRELATED"));
    }

    #[test]
    fn a_script_and_a_queued_job_get_no_forge_variable_of_the_login_shell() {
        let config = login_config(&[("GITLAB_TOKEN", "glpat-secret-1"), ("GH_TOKEN", "ghp-2")]);
        let from_login = |command: &tokio::process::Command| {
            command
                .as_std()
                .get_envs()
                .any(|(name, value)| name == "GITLAB_TOKEN" && value.is_some())
                || command
                    .as_std()
                    .get_envs()
                    .any(|(name, value)| name == "GH_TOKEN" && value.is_some())
        };

        assert!(from_login(&command(&config, "gh")));
        assert!(!from_login(&base_command(&config, "nice")));
        assert!(!from_login(&script(&config, "true")));
    }

    #[test]
    fn the_quiet_variables_silence_glab_too() {
        for pair in [
            ("GLAB_NO_PROMPT", "1"),
            ("GLAB_CHECK_UPDATE", "false"),
            ("GLAB_SEND_TELEMETRY", "false"),
        ] {
            assert!(QUIET.contains(&pair), "{pair:?} is missing");
        }
    }

    /// Diagnostics expose variable presence without exposing credential values.
    #[test]
    fn the_diagnostics_list_names_and_never_values() {
        let config = login_config(&[("GITLAB_TOKEN", "glpat-secret-1")]);

        let listed = forge_variable_names_set(&config);

        assert_eq!(listed.len(), 18);
        assert!(listed.contains(&("GITLAB_TOKEN", true)));
        assert!(!format!("{listed:?}").contains("glpat-secret-1"));
        assert!(!format!("{config:?}").contains("glpat-secret-1"));
    }

    #[tokio::test(start_paused = true)]
    async fn two_refreshes_inside_the_window_read_the_login_shell_once() {
        let config = login_config(&[("GITLAB_TOKEN", "glpat-secret-1")]);
        let before = config.login.reads();

        refresh_login_environment(&config).await;
        refresh_login_environment(&config).await;
        tokio::time::advance(LOGIN_REREAD.saturating_sub(Duration::from_secs(1))).await;
        refresh_login_environment(&config).await;

        assert_eq!(config.login.reads() - before, 1);

        tokio::time::advance(Duration::from_secs(2)).await;
        refresh_login_environment(&config).await;

        assert_eq!(config.login.reads() - before, 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_refresh_takes_a_new_token_and_a_failed_read_keeps_it() {
        let config = login_config(&[("GITLAB_TOKEN", "glpat-old")]);
        let token = |config: &Config| {
            let mut found = None;
            config.login.for_each(|name, value| {
                if name == "GITLAB_TOKEN" {
                    found = Some(value.to_owned());
                }
            });
            found
        };

        config
            .login
            .set_fixed(shell(&[("GITLAB_TOKEN", "glpat-new")]));
        tokio::time::advance(LOGIN_REREAD).await;
        refresh_login_environment(&config).await;
        assert_eq!(token(&config).as_deref(), Some("glpat-new"));

        config.login.set_fixed(Vec::new());
        tokio::time::advance(LOGIN_REREAD).await;
        refresh_login_environment(&config).await;
        assert_eq!(token(&config).as_deref(), Some("glpat-new"));

        config.login.set_fixed(shell(&[("PATH", "/bin")]));
        tokio::time::advance(LOGIN_REREAD).await;
        refresh_login_environment(&config).await;
        assert_eq!(token(&config), None);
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
