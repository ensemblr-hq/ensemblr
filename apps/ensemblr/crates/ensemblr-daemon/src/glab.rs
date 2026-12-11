//! The daemon's calls to `glab` (phase 27; ADR 0239, 0240): `api --include`
//! for every GitLab read and write, and `auth status` for the hosts it is
//! signed in to. Every call starts through `spawn::command`, so it gets the
//! login shell's forge variables; no token is ever logged, and `glab` never
//! prompts (`GLAB_NO_PROMPT`).

use std::time::Duration;

use ensemblr_core::setup::TokenSource;
use ensemblr_protocol::{Failure, GlabCommand};
use serde_json::Value;

use crate::config::Config;
use crate::forge::api::{ApiAnswer, parse_include};
use crate::spawn;

/// How long a read may take before it is stopped.
const GLAB_PATIENCE: Duration = Duration::from_secs(45);

/// How long a write may take before it is stopped.
const GLAB_WRITE_PATIENCE: Duration = Duration::from_mins(2);

/// The variables that hold a GitLab token, in the order `glab` prefers
/// them.
const GITLAB_TOKEN_VARIABLES: [&str; 3] = ["GITLAB_TOKEN", "GITLAB_ACCESS_TOKEN", "OAUTH_TOKEN"];

/// The host aliases glab documents across versions, in precedence order.
const GITLAB_HOST_VARIABLES: [&str; 4] = ["GITLAB_HOST", "GITLAB_URI", "GITLAB_URL", "GL_HOST"];

/// Restricts `command`'s environment tokens to `target` using its frozen snapshot.
/// `config` is retained for callers, never reread. Conflicting aliases, API
/// authorities or insecure protocols remove tokens. Allowed tokens pin the API
/// authority and HTTPS so stored `api_host` aliases cannot redirect them. No
/// cross-authority API alias is implicitly trusted; stored credentials stay glab's.
pub(crate) fn scope_tokens(
    _config: &Config,
    command: &mut tokio::process::Command,
    target: Option<&str>,
) {
    let authority = environment_authority(command);
    let target = target.and_then(spawn::forge_authority);
    if authority.is_none() || target.is_none() || authority != target {
        for token in GITLAB_TOKEN_VARIABLES {
            command.env_remove(token);
        }
    } else if GITLAB_TOKEN_VARIABLES
        .iter()
        .any(|name| spawn::forge_value(command, name).is_some())
    {
        let api_host = spawn::forge_value(command, "GITLAB_API_HOST")
            .unwrap_or_else(|| target.unwrap_or_default());
        command
            .env("GITLAB_API_HOST", api_host)
            .env("GLAB_API_PROTOCOL", "https")
            .env("API_PROTOCOL", "https")
            .env("GITLAB_API_PROTOCOL", "https");
    }
}

/// Resolves `command`'s token authority with glab's default and alias precedence.
/// Returns no authority when aliases disagree, the API points elsewhere or any
/// explicit API protocol permits plaintext. Reads only the frozen command.
fn environment_authority(command: &tokio::process::Command) -> Option<String> {
    let mut hosts = GITLAB_HOST_VARIABLES
        .iter()
        .filter_map(|name| spawn::forge_value(command, name));
    let host = hosts.next().unwrap_or_else(|| "gitlab.com".into());
    let authority = spawn::forge_authority(&host)?;
    if hosts.any(|host| spawn::forge_authority(&host).as_ref() != Some(&authority)) {
        return None;
    }
    if spawn::forge_value(command, "GITLAB_API_HOST")
        .is_some_and(|host| spawn::forge_authority(&host).as_ref() != Some(&authority))
    {
        return None;
    }
    if ["GLAB_API_PROTOCOL", "API_PROTOCOL", "GITLAB_API_PROTOCOL"]
        .iter()
        .filter_map(|name| spawn::forge_value(command, name))
        .any(|protocol| !protocol.eq_ignore_ascii_case("https"))
    {
        return None;
    }
    Some(authority)
}

/// Scopes `command` for `target` after resolving glab's effective per-host API
/// configuration under that exact environment. With `config`'s executable, probes
/// run without tokens. Failure withholds tokens; success pins the checked endpoint
/// to prevent a config-file change between validation and the authenticated call.
pub(crate) async fn scope_api_tokens(
    config: &Config,
    command: &mut tokio::process::Command,
    target: Option<&str>,
) {
    if let Some(host) = target
        && environment_authority(command) == spawn::forge_authority(host)
        && GITLAB_TOKEN_VARIABLES
            .iter()
            .any(|name| spawn::forge_value(command, name).is_some())
    {
        let api_host = api_setting(config, command, host, "api_host").await;
        let protocol = api_setting(config, command, host, "api_protocol").await;
        match (api_host, protocol) {
            (Some(api_host), Some(protocol)) => {
                command
                    .env("GITLAB_API_HOST", api_host)
                    .env("GLAB_API_PROTOCOL", protocol);
            }
            _ => {
                for token in GITLAB_TOKEN_VARIABLES {
                    command.env_remove(token);
                }
            }
        }
    }
    scope_tokens(config, command, target);
}

/// Reads per-`host` `key` with `config`'s glab, cloning only `snapshot`'s frozen
/// overrides onto a fresh probe and withholding all forge credentials. Returns
/// successful output with unset values defaulting to `host` or HTTPS, or no
/// value on failure, malformed text or timeout.
async fn api_setting(
    config: &Config,
    snapshot: &tokio::process::Command,
    host: &str,
    key: &str,
) -> Option<String> {
    let mut probe = spawn::base_command(config, &config.glab);
    for (name, value) in snapshot.as_std().get_envs() {
        match value {
            Some(value) => probe.env(name, value),
            None => probe.env_remove(name),
        };
    }
    for token in GITLAB_TOKEN_VARIABLES.into_iter().chain([
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
    ]) {
        probe.env_remove(token);
    }
    probe.args(["config", "get", key, "--host", host]);
    let output = tokio::time::timeout(GLAB_PATIENCE, probe.output())
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    Some(if value.is_empty() {
        match key {
            "api_host" => host.to_owned(),
            "api_protocol" => "https".to_owned(),
            _ => value,
        }
    } else {
        value
    })
}

/// A GitLab host `glab` is signed in to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GlabHost {
    /// The host, `gitlab.com`, without a scheme.
    pub(crate) host: String,
    /// The user's login on it, when `glab` said.
    pub(crate) user: Option<String>,
    /// Where `glab` got the token.
    pub(crate) source: TokenSource,
}

/// How a `glab` call ended.
struct Ran {
    /// Its exit status; `None` when a signal or the deadline ended it.
    status: Option<i32>,
    /// What it printed.
    stdout: Vec<u8>,
    /// What it printed on its error output.
    stderr: Vec<u8>,
}

/// Runs `glab args` through [`spawn::command`], giving up after
/// `patience`, returning its output and exit status.
///
/// # Arguments
///
/// * `config` - The daemon's configuration.
/// * `args` - The arguments, passed one by one, never through a shell.
/// * `patience` - The deadline for this invocation.
///
/// # Errors
///
/// `GlabUnavailable` when `glab` can't be started.
async fn run(config: &Config, args: &[String], patience: Duration) -> Result<Ran, Failure> {
    let mut command = spawn::command(config, &config.glab);
    scope_api_tokens(
        config,
        &mut command,
        args.windows(2)
            .find(|pair| pair[0] == "--hostname")
            .map(|pair| pair[1].as_str()),
    )
    .await;
    let args = host_arguments(&mut command, args);
    command.args(args);
    match tokio::time::timeout(patience, command.output()).await {
        Ok(Ok(output)) => Ok(Ran {
            status: output.status.code(),
            stdout: output.stdout,
            stderr: output.stderr,
        }),
        Ok(Err(error)) => {
            tracing::warn!(%error, glab = %config.glab.display(), "couldn't start glab");
            Err(Failure::GlabUnavailable)
        }
        Err(_) => {
            tracing::warn!(?patience, "glab ran out of time");
            Ok(Ran {
                status: None,
                stdout: Vec::new(),
                stderr: Vec::new(),
            })
        }
    }
}

/// Selects a port-bearing host through `command`'s environment instead of the
/// unsupported hostname flag. Returns `args` with that flag pair removed;
/// ordinary hosts keep their explicit flag. Token scoping must happen first.
pub(crate) fn host_arguments(
    command: &mut tokio::process::Command,
    args: &[String],
) -> Vec<String> {
    let mut result = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--hostname" {
            if let Some(host) = args.next() {
                if host.contains(':') {
                    command.env("GITLAB_HOST", host);
                } else {
                    result.extend([arg.clone(), host.clone()]);
                }
            }
        } else {
            result.push(arg.clone());
        }
    }
    result
}

/// Calls GitLab's REST API through `glab api --include` (ADR 0241), with
/// `If-None-Match` when `etag` is given. The status is read from the answer
/// whatever the exit code, so the caller classifies by
/// [`ApiAnswer::status`].
///
/// # Arguments
///
/// * `config` - The daemon's configuration.
/// * `host` - The GitLab host, `gitlab.com`.
/// * `method` - The HTTP method.
/// * `path` - The API path, such as `projects/42/merge_requests/7`.
/// * `fields` - String fields, sent as `-f key=value`.
/// * `etag` - The `ETag` of the last answer, sent as `If-None-Match`.
///
/// # Returns
///
/// The answer, whatever its status.
///
/// # Errors
///
/// `GlabUnavailable` when `glab` can't be started; `GlabFailed` with
/// `GlabCommand::Api` and the exit status when the output has no status
/// line (a timeout, a signed-out `glab`, a network failure).
pub(crate) async fn api(
    config: &Config,
    host: &str,
    method: &str,
    path: &str,
    fields: &[(&str, &str)],
    etag: Option<&str>,
) -> Result<ApiAnswer, Failure> {
    let patience = if method.eq_ignore_ascii_case("GET") {
        GLAB_PATIENCE
    } else {
        GLAB_WRITE_PATIENCE
    };
    let ran = run(
        config,
        &api_arguments(host, method, path, fields, etag),
        patience,
    )
    .await?;
    parse_include(&ran.stdout).ok_or(Failure::GlabFailed {
        command: GlabCommand::Api,
        status: ran.status,
    })
}

/// The arguments of one `glab api` call.
///
/// # Arguments
///
/// As [`api`], less the configuration.
///
/// # Returns
///
/// The arguments after the program's name, in the order `glab` reads them.
fn api_arguments(
    host: &str,
    method: &str,
    path: &str,
    fields: &[(&str, &str)],
    etag: Option<&str>,
) -> Vec<String> {
    let mut args: Vec<String> = ["api", "--include", "--hostname", host, "--method", method]
        .map(str::to_owned)
        .into();
    if let Some(etag) = etag {
        args.extend(["-H".to_owned(), format!("If-None-Match: {etag}")]);
    }
    for (key, value) in fields {
        args.extend(["-f".to_owned(), format!("{key}={value}")]);
    }
    args.push(path.to_owned());
    args
}

/// Clones the validated GitLab `repository` into `destination`, streaming
/// progress to `log`. Uses `config`'s glab and the repository's explicit host.
/// Returns when git finishes; refuses option-like or malformed operands and
/// returns typed startup or clone failures without logging CLI output.
pub(crate) async fn repo_clone(
    config: &Config,
    repository: &str,
    destination: &std::path::Path,
    log: crate::gh::CloneLog<'_>,
) -> Result<(), Failure> {
    let (host, path) = ensemblr_core::project_key::authority_and_path(repository)
        .filter(|_| !repository.starts_with('-'))
        .ok_or_else(|| Failure::InvalidRequest {
            field: "repository".into(),
        })?;
    log(crate::gh::progress::line(
        &format!(
            "GITLAB_HOST={host} glab repo clone {path} {} -- --progress",
            destination.display()
        ),
        false,
    ));
    let mut command = spawn::command(config, &config.glab);
    scope_api_tokens(config, &mut command, Some(&host)).await;
    for token in [
        "GH_TOKEN",
        "GITHUB_TOKEN",
        "GH_ENTERPRISE_TOKEN",
        "GITHUB_ENTERPRISE_TOKEN",
    ] {
        command.env_remove(token);
    }
    crate::gh::clone_helper_environment(
        config,
        &mut command,
        &crate::gh::CredentialHelper {
            forge: ensemblr_core::forge::Forge::Gitlab,
            host: host.clone(),
        },
    );
    command
        .env("GIT_ALLOW_PROTOCOL", crate::gh::ALLOWED_PROTOCOLS)
        .env("GITLAB_HOST", host)
        .args(["repo", "clone", &path]);
    command
        .arg(destination)
        .args(["--", "--progress"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let mut child = command.spawn().map_err(|_| Failure::GlabUnavailable)?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (status, (), ()) = tokio::join!(
        child.wait(),
        crate::gh::pump(stdout, log),
        crate::gh::pump(stderr, log)
    );
    let status = status.map_err(|_| Failure::Internal)?;
    if status.success() {
        Ok(())
    } else {
        Err(Failure::GlabFailed {
            command: GlabCommand::RepoClone,
            status: status.code(),
        })
    }
}

/// The hosts `glab` is signed in to: those `glab auth status --all` lists,
/// and the one `GITLAB_HOST` names in the login shell. A failure of `glab`
/// or output that isn't understood gives the hosts the login shell names,
/// logged without any token.
///
/// # Arguments
///
/// * `config` - The daemon's configuration.
///
/// # Returns
///
/// Each host once, `glab`'s own entries first.
pub(crate) async fn auth_status_hosts(config: &Config) -> Vec<GlabHost> {
    let args = ["auth", "status", "--all", "--output", "json"].map(str::to_owned);
    let mut hosts = match run(config, &args, GLAB_PATIENCE).await {
        Ok(ran) => {
            let mut hosts = parse_auth_status(&ran.stdout);
            if hosts.is_empty() {
                hosts = parse_auth_status(&ran.stderr);
            }
            if hosts.is_empty() {
                tracing::info!(status = ?ran.status, "glab auth status listed no host");
            }
            hosts
        }
        Err(_) => Vec::new(),
    };
    for mut host in environment_hosts(config) {
        if matches!(host.source, TokenSource::Environment { .. }) {
            host.user = api(config, &host.host, "GET", "user", &[], None)
                .await
                .ok()
                .filter(ApiAnswer::ok)
                .and_then(|answer| serde_json::from_slice::<Value>(&answer.body).ok())
                .and_then(|user| {
                    user.get("username")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                });
        }
        if let Some(known) = hosts.iter_mut().find(|known| known.host == host.host) {
            if matches!(host.source, TokenSource::Environment { .. }) {
                *known = host;
            }
        } else {
            hosts.push(host);
        }
    }
    hosts
}

/// Discovers the environment account from `config` using the same snapshot and
/// authority parser as command scoping. Returns at most one host, with the first
/// glab token variable as its source; conflicting overrides produce no account.
fn environment_hosts(config: &Config) -> Vec<GlabHost> {
    let command = spawn::command(config, &config.glab);
    let Some(host) = environment_authority(&command) else {
        return Vec::new();
    };
    let token = GITLAB_TOKEN_VARIABLES
        .iter()
        .find(|name| spawn::forge_value(&command, name).is_some());
    let explicit = GITLAB_HOST_VARIABLES
        .iter()
        .any(|name| spawn::forge_value(&command, name).is_some());
    if token.is_none() && !explicit {
        return Vec::new();
    }
    host_from_environment(&host, token.copied())
        .into_iter()
        .collect()
}

/// Parses `value` as a normalized host and labels it with `token_variable`, if
/// present. Returns no account for malformed authorities; never returns a token.
fn host_from_environment(value: &str, token_variable: Option<&str>) -> Option<GlabHost> {
    let host = spawn::forge_authority(value)?;
    let source = token_variable.map_or(TokenSource::Stored, |variable| TokenSource::Environment {
        variable: variable.to_owned(),
    });
    Some(GlabHost {
        host,
        user: None,
        source,
    })
}

/// Reads what `glab auth status --all --output json` printed, as far as it
/// is understood: an entry is an object with a `host` (or `hostname`), or
/// one under a key that names its host; entries sit in an array, under
/// `hosts`, or directly in the document. Unknown fields are ignored.
///
/// # Arguments
///
/// * `bytes` - The output.
///
/// # Returns
///
/// Each host once, in the order listed; empty when `bytes` isn't JSON.
fn parse_auth_status(bytes: &[u8]) -> Vec<GlabHost> {
    let Ok(document) = serde_json::from_slice::<Value>(bytes) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    collect_hosts(&document, None, &mut found);
    let mut hosts: Vec<GlabHost> = Vec::new();
    for host in found {
        if !hosts.iter().any(|known| known.host == host.host) {
            hosts.push(host);
        }
    }
    hosts
}

/// Walks `value` for host entries, pushing each onto `found`.
///
/// # Arguments
///
/// * `value` - The JSON to walk.
/// * `hint` - The key `value` sits under, which names its host when the
///   entry doesn't.
/// * `found` - Where entries go.
fn collect_hosts(value: &Value, hint: Option<&str>, found: &mut Vec<GlabHost>) {
    match value {
        Value::Array(items) => items
            .iter()
            .for_each(|item| collect_hosts(item, hint, found)),
        Value::Object(map) => {
            if let Some(entry) = host_entry(map, hint) {
                found.push(entry);
                return;
            }
            if map.contains_key("host") || map.contains_key("hostname") || map.contains_key("state")
            {
                return;
            }
            for (key, child) in map {
                let named = !matches!(key.as_str(), "hosts" | "accounts");
                collect_hosts(child, named.then_some(key.as_str()), found);
            }
        }
        _ => {}
    }
}

/// `map` as a host entry, when it is one.
///
/// # Arguments
///
/// * `map` - A JSON object.
/// * `hint` - The key it sits under.
///
/// # Returns
///
/// The host, with the user and token source it names.
fn host_entry(map: &serde_json::Map<String, Value>, hint: Option<&str>) -> Option<GlabHost> {
    let text = |names: &[&str]| {
        names
            .iter()
            .find_map(|name| map.get(*name).and_then(Value::as_str))
            .filter(|text| !text.is_empty())
    };
    if text(&["state"]).is_some_and(|state| state != "success") {
        return None;
    }
    let host = text(&["host", "hostname"]).or_else(|| {
        hint.filter(|_| {
            ["user", "username", "token_source", "state", "active"]
                .iter()
                .any(|name| map.contains_key(*name))
        })
    })?;
    let source = text(&["token_source", "source"])
        .filter(|source| is_variable_name(source))
        .map_or(TokenSource::Stored, |variable| TokenSource::Environment {
            variable: variable.to_owned(),
        });
    Some(GlabHost {
        host: host.to_owned(),
        user: text(&["user", "username", "login"]).map(str::to_owned),
        source,
    })
}

/// Whether `text` looks like an environment variable's name, such as
/// `GITLAB_TOKEN`: upper-case letters, digits and underscores.
fn is_variable_name(text: &str) -> bool {
    text.contains('_')
        && text
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    use ensemblr_core::paths::Places;
    use ensemblr_core::setup::TokenSource;
    use ensemblr_protocol::{Failure, GlabCommand};

    use super::{
        GlabHost, api, api_arguments, auth_status_hosts, host_from_environment, parse_auth_status,
    };
    use crate::config::Config;

    /// The fake `glab` the daemon's tests share.
    const FAKE_GLAB: &str = include_str!("../tests/support/fake-glab");

    /// Writes `script` as an executable at `program`, which sits in a `bin`
    /// folder beside the `glab` state folder the fake keeps its files in.
    fn install(program: &Path, script: &str) {
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(program, script).unwrap();
        fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// A config whose `glab` is the fake in `temp`, and whose login shell
    /// sets `login`.
    fn fake_config(temp: &Path, login: &[(&str, &str)]) -> Config {
        let glab = temp.join("bin/glab");
        install(
            &glab,
            &format!(
                "{}\n{FAKE_GLAB}",
                r#"#!/bin/sh
if [ "$1 $2 $3" = 'config get api_host' ]; then printf '%s\n' "${GITLAB_API_HOST-}"; exit 0; fi
if [ "$1 $2 $3" = 'config get api_protocol' ]; then printf '%s\n' "${GLAB_API_PROTOCOL-}"; exit 0; fi"#
            ),
        );
        fs::create_dir_all(temp.join("glab/api/GET")).unwrap();
        let environment = login
            .iter()
            .map(|(name, value)| ((*name).into(), (*value).into()))
            .collect();
        Config {
            glab,
            ..Config::new(Places::under(&temp.join("dirs")))
        }
        .with_login_environment(environment)
    }

    /// Verifies fake API processes receive tokens only on the login token's authority.
    #[tokio::test]
    async fn api_tokens_never_cross_authorities() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(
            temp.path(),
            &[
                ("GITLAB_HOST", "gitlab.com"),
                ("GITLAB_TOKEN", "fake-token"),
                ("GITLAB_ACCESS_TOKEN", "fake-access"),
                ("OAUTH_TOKEN", "fake-oauth"),
            ],
        );
        let _answer = api(&config, "other.example", "GET", "user", &[], None).await;
        let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
        for name in super::GITLAB_TOKEN_VARIABLES {
            assert!(!names.lines().any(|line| line == name), "{name} leaked");
        }
        let _answer = api(&config, "GITLAB.COM", "GET", "user", &[], None).await;
        let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
        assert!(names.lines().any(|line| line == "GITLAB_TOKEN"));
        let args = ["auth", "status", "--all", "--output", "json"].map(str::to_owned);
        let _hosts = super::run(&config, &args, super::GLAB_PATIENCE).await;
        let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
        assert!(!names.lines().any(|line| line == "GITLAB_TOKEN"));
    }

    /// Alias hosts share normalization in discovery and execution; public calls lose private tokens.
    #[tokio::test]
    async fn uri_alias_tokens_follow_their_authority_and_discovery() {
        for alias in ["GITLAB_URI", "GITLAB_URL", "GL_HOST"] {
            let temp = tempfile::tempdir().unwrap();
            let config = fake_config(
                temp.path(),
                &[
                    (alias, "https://CORP.example:443/gitlab"),
                    ("GITLAB_TOKEN", "fake-corp"),
                ],
            );
            assert_eq!(super::environment_hosts(&config)[0].host, "corp.example");
            let _answer = api(&config, "gitlab.com", "GET", "user", &[], None).await;
            assert!(
                !fs::read_to_string(temp.path().join("glab/env"))
                    .unwrap()
                    .lines()
                    .any(|name| name == "GITLAB_TOKEN")
            );
            let _answer = api(&config, "corp.example", "GET", "user", &[], None).await;
            assert!(
                fs::read_to_string(temp.path().join("glab/env"))
                    .unwrap()
                    .lines()
                    .any(|name| name == "GITLAB_TOKEN")
            );
        }
    }

    /// Disagreeing aliases and API endpoints cannot forward a token in either direction.
    #[tokio::test]
    async fn conflicting_host_and_api_overrides_withhold_tokens() {
        for pairs in [
            vec![
                ("GITLAB_HOST", "corp.example"),
                ("GITLAB_URI", "other.example"),
            ],
            vec![("GITLAB_HOST", "corp.example"), ("GL_HOST", "gitlab.com")],
            vec![
                ("GITLAB_HOST", "corp.example"),
                ("GITLAB_API_HOST", "gitlab.com"),
            ],
            vec![
                ("GITLAB_HOST", "gitlab.com"),
                ("GITLAB_API_HOST", "corp.example"),
            ],
        ] {
            let temp = tempfile::tempdir().unwrap();
            let mut login = pairs;
            login.push(("GITLAB_TOKEN", "fake-token"));
            let config = fake_config(temp.path(), &login);
            assert_eq!(super::environment_hosts(&config), []);
            for target in ["gitlab.com", "corp.example", "other.example"] {
                let _answer = api(&config, target, "GET", "user", &[], None).await;
                assert!(
                    !fs::read_to_string(temp.path().join("glab/env"))
                        .unwrap()
                        .lines()
                        .any(|name| name == "GITLAB_TOKEN")
                );
            }
        }
    }

    /// Effective config aliases are checked before tokens are added, and accepted paths survive.
    #[tokio::test]
    async fn configured_api_authority_is_checked_and_subfolders_survive() {
        for (api_host, allowed) in [("other.example", false), ("corp.example/gitlab", true)] {
            let temp = tempfile::tempdir().unwrap();
            let config = fake_config(
                temp.path(),
                &[
                    ("GITLAB_HOST", "corp.example"),
                    ("GITLAB_TOKEN", "fake-token"),
                ],
            );
            install(
                &config.glab,
                &format!(
                    r#"#!/bin/sh
if [ "$1 $2 $3" = 'config get api_host' ]; then printf '%s\n' '{api_host}'; exit 0; fi
if [ "$1 $2 $3" = 'config get api_protocol' ]; then printf '%s\n' https; exit 0; fi
printf 'HTTP/2 200 OK\r\n\r\n%s|%s' "${{GITLAB_TOKEN-unset}}" "${{GITLAB_API_HOST-configured}}"
"#
                ),
            );
            let answer = api(&config, "corp.example", "GET", "user", &[], None)
                .await
                .unwrap();
            let body = String::from_utf8(answer.body).unwrap();
            assert_eq!(
                body,
                if allowed {
                    "fake-token|corp.example/gitlab"
                } else {
                    "unset|other.example"
                }
            );
        }
    }

    /// Clones a nested URL using the configured protocol on its explicit authority.
    #[tokio::test]
    async fn clone_uses_path_and_preserves_host_port() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(temp.path(), &[]);
        let destination = temp.path().join("clone");
        let _result = super::repo_clone(
            &config,
            "https://gitlab.example.com:8443/group/sub/project",
            &destination,
            &|_| {},
        )
        .await;
        assert_eq!(
            fs::read_to_string(temp.path().join("glab/log")).unwrap(),
            format!(
                "repo clone group/sub/project {} -- --progress\n",
                destination.display()
            )
        );
        assert_eq!(
            fs::read_to_string(temp.path().join("glab/clone-host")).unwrap(),
            "gitlab.example.com:8443\n"
        );
    }

    /// Unconfigured self-managed hosts keep environment tokens and ports through API and clone.
    #[tokio::test]
    async fn unset_api_host_preserves_self_managed_tokens_and_port() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(
            temp.path(),
            &[
                ("GITLAB_HOST", "corp.example:8443"),
                ("GITLAB_TOKEN", "synthetic"),
            ],
        );
        let _answer = api(&config, "corp.example:8443", "GET", "user", &[], None).await;
        assert!(
            fs::read_to_string(temp.path().join("glab/env"))
                .unwrap()
                .lines()
                .any(|name| name == "GITLAB_TOKEN")
        );
        assert!(
            !fs::read_to_string(temp.path().join("glab/log"))
                .unwrap()
                .contains("--hostname")
        );
        assert_eq!(
            fs::read_to_string(temp.path().join("glab/clone-host"))
                .unwrap()
                .trim(),
            "corp.example:8443"
        );
        let _cloned = super::repo_clone(
            &config,
            "https://corp.example:8443/group/repo",
            &temp.path().join("clone"),
            &|_| {},
        )
        .await;
        assert!(
            fs::read_to_string(temp.path().join("glab/env"))
                .unwrap()
                .lines()
                .any(|name| name == "GITLAB_TOKEN")
        );
        let helper = fs::read_to_string(temp.path().join("glab/clone-config")).unwrap();
        assert!(helper.starts_with("2\ncredential.https://corp.example:8443.helper\n\ncredential.https://corp.example:8443.helper\n!"));
        assert!(helper.contains(" auth git-credential"));
    }

    /// A host entry with a user and a stored token.
    fn stored(host: &str, user: &str) -> GlabHost {
        GlabHost {
            host: host.to_owned(),
            user: Some(user.to_owned()),
            source: TokenSource::Stored,
        }
    }

    #[test]
    fn a_hosts_map_of_entry_lists_gives_each_host_with_its_user() {
        let json = br#"{"hosts":{"gitlab.com":[{"state":"success","active":true,"token_source":"keyring","user":"ann","extra":1}],
            "git.example.org":[{"state":"success","user":"bob","token_source":"GITLAB_TOKEN"}]}}"#;

        let hosts = parse_auth_status(json);

        assert_eq!(
            hosts,
            vec![
                stored("gitlab.com", "ann"),
                GlabHost {
                    host: "git.example.org".into(),
                    user: Some("bob".into()),
                    source: TokenSource::Environment {
                        variable: "GITLAB_TOKEN".into()
                    },
                },
            ]
        );
    }

    /// Verifies the observed host array excludes failed accounts.
    #[test]
    fn the_real_glab_shape_excludes_failed_accounts() {
        let json = br#"{"hosts":[{"host":"gitlab.com","state":"success","user":"ann","token_source":"environment","git_protocol":"ssh"},{"host":"git.corp","state":"error","error":"401"}]}"#;
        assert_eq!(parse_auth_status(json), vec![stored("gitlab.com", "ann")]);
    }

    /// Verifies a successful default host reports the adopted token source.
    #[tokio::test]
    async fn an_environment_token_defaults_to_gitlab_com_and_names_its_source() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(temp.path(), &[("GITLAB_TOKEN", "glpat-secret")]);
        fs::write(
            temp.path().join("glab/api/GET/user.json"),
            r#"{"username":"ann"}"#,
        )
        .unwrap();
        fs::write(
            temp.path().join("glab/auth-status.json"),
            r#"{"hosts":[{"host":"gitlab.com","state":"success","user":"ann","token_source":"environment"}]}"#,
        ).unwrap();
        let hosts = auth_status_hosts(&config).await;
        assert_eq!(hosts.len(), 1);
        assert_eq!(hosts[0].user.as_deref(), Some("ann"));
        assert_eq!(
            hosts[0].source,
            TokenSource::Environment {
                variable: "GITLAB_TOKEN".into()
            }
        );
    }

    #[test]
    fn a_list_of_entries_that_name_their_host_parses() {
        let json = br#"[{"host":"gitlab.com","user":"ann"},{"hostname":"gl.corp","username":"bob"},
            {"host":"gitlab.com","user":"again"}]"#;

        assert_eq!(
            parse_auth_status(json),
            vec![stored("gitlab.com", "ann"), stored("gl.corp", "bob")]
        );
    }

    #[test]
    fn output_that_is_not_json_or_has_no_hosts_gives_an_empty_list() {
        assert_eq!(
            parse_auth_status(b"gitlab.com\n  Logged in as ann").len(),
            0
        );
        assert_eq!(parse_auth_status(b"").len(), 0);
        assert_eq!(parse_auth_status(br#"{"hosts":{}}"#).len(), 0);
        assert_eq!(
            parse_auth_status(br#"{"version":"1.0","count":2}"#).len(),
            0
        );
    }

    #[test]
    fn gitlab_host_names_a_plain_host_with_or_without_a_scheme() {
        let plain = host_from_environment("gl.corp", None).unwrap();

        assert_eq!(plain.host, "gl.corp");
        assert_eq!(plain.user, None);
        assert_eq!(plain.source, TokenSource::Stored);
        assert_eq!(
            host_from_environment(" https://gl.corp/ ", Some("GITLAB_TOKEN"))
                .unwrap()
                .source,
            TokenSource::Environment {
                variable: "GITLAB_TOKEN".into()
            }
        );
        assert_eq!(host_from_environment("", None), None);
        assert_eq!(host_from_environment("https://", None), None);
    }

    #[test]
    fn an_api_call_passes_fields_and_the_etag_as_separate_arguments() {
        let args = api_arguments(
            "gl.corp",
            "POST",
            "projects/1/merge_requests",
            &[("title", "a; rm -rf /"), ("source_branch", "work")],
            Some("W/\"abc\""),
        );

        assert_eq!(
            args,
            [
                "api",
                "--include",
                "--hostname",
                "gl.corp",
                "--method",
                "POST",
                "-H",
                "If-None-Match: W/\"abc\"",
                "-f",
                "title=a; rm -rf /",
                "-f",
                "source_branch=work",
                "projects/1/merge_requests",
            ]
        );
    }

    #[tokio::test]
    async fn an_api_call_gets_status_etag_rate_and_body_and_sends_the_login_variables() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(
            temp.path(),
            &[
                ("GITLAB_HOST", "gl.corp"),
                ("GITLAB_TOKEN", "glpat-secret-1"),
                ("GH_TOKEN", "ghp-secret-2"),
            ],
        );
        let state = temp.path().join("glab/api/GET");
        fs::write(
            state.join("projects_7_merge_requests.json"),
            "[{\"iid\":3}]",
        )
        .unwrap();
        fs::write(state.join("projects_7_merge_requests.etag"), "W/\"e1\"").unwrap();
        fs::write(
            state.join("projects_7_merge_requests.headers"),
            "RateLimit-Limit: 600\nRateLimit-Remaining: 599\n",
        )
        .unwrap();

        let fresh = api(
            &config,
            "gl.corp",
            "GET",
            "projects/7/merge_requests?state=opened",
            &[],
            None,
        )
        .await
        .unwrap();
        let unchanged = api(
            &config,
            "gl.corp",
            "GET",
            "projects/7/merge_requests",
            &[("title", "x y")],
            Some("W/\"e1\""),
        )
        .await
        .unwrap();

        assert!(fresh.ok());
        assert_eq!(fresh.etag.as_deref(), Some("W/\"e1\""));
        assert_eq!(fresh.rate.remaining, Some(599));
        assert_eq!(fresh.body, b"[{\"iid\":3}]\n");
        assert_eq!(unchanged.status, 304);
        assert_eq!(unchanged.body.len(), 0);
        let names = fs::read_to_string(temp.path().join("glab/env")).unwrap();
        assert!(names.lines().any(|name| name == "GH_TOKEN"));
        assert!(names.lines().any(|name| name == "GITLAB_TOKEN"));
        let log = fs::read_to_string(temp.path().join("glab/log")).unwrap();
        assert!(log.contains(
            "api --include --hostname gl.corp --method GET projects/7/merge_requests?state=opened"
        ));
        assert!(log.contains("-H If-None-Match: W/\"e1\" -f title=x y projects/7/merge_requests"));
        assert!(!format!("{names}{log}").contains("secret"));
    }

    #[tokio::test]
    async fn an_api_call_without_a_status_line_or_a_program_is_a_typed_failure() {
        let temp = tempfile::tempdir().unwrap();
        let mut config = fake_config(temp.path(), &[]);
        let broken = temp.path().join("bin/broken");
        install(&broken, "#!/bin/sh\necho 'network is down' >&2\nexit 4\n");
        config.glab = broken;

        let silent = api(&config, "gl.corp", "GET", "user", &[], None).await;
        config.glab = temp.path().join("bin/missing");
        let missing = api(&config, "gl.corp", "GET", "user", &[], None).await;

        assert_eq!(
            silent,
            Err(Failure::GlabFailed {
                command: GlabCommand::Api,
                status: Some(4)
            })
        );
        assert_eq!(missing, Err(Failure::GlabUnavailable));
    }

    #[tokio::test]
    async fn a_missing_resource_answers_404_as_a_normal_answer() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(temp.path(), &[]);

        let answer = api(&config, "gl.corp", "GET", "projects/9", &[], None)
            .await
            .unwrap();

        assert_eq!(answer.status, 404);
        assert_eq!(answer.body, b"{\"message\":\"404 Not Found\"}\n");
    }

    #[tokio::test]
    async fn the_signed_in_hosts_are_glabs_list_plus_the_login_shells_gitlab_host() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(
            temp.path(),
            &[
                ("GITLAB_HOST", "https://git.corp/"),
                ("GITLAB_ACCESS_TOKEN", "glpat-secret-3"),
            ],
        );
        fs::write(
            temp.path().join("glab/auth-status.json"),
            r#"{"hosts":{"gitlab.com":[{"state":"success","user":"ann","token_source":"keyring"}]}}"#,
        )
        .unwrap();

        let hosts = auth_status_hosts(&config).await;

        assert_eq!(
            hosts,
            vec![
                stored("gitlab.com", "ann"),
                GlabHost {
                    host: "git.corp".into(),
                    user: None,
                    source: TokenSource::Environment {
                        variable: "GITLAB_ACCESS_TOKEN".into()
                    },
                },
            ]
        );
    }

    #[tokio::test]
    async fn a_signed_out_glab_lists_no_host() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(temp.path(), &[]);

        assert_eq!(auth_status_hosts(&config).await.len(), 0);
    }
    /// The caller's deadline stops a hung CLI and returns the timeout outcome.
    #[tokio::test]
    async fn a_call_uses_its_supplied_patience() {
        let temp = tempfile::tempdir().unwrap();
        let config = fake_config(temp.path(), &[]);
        install(&config.glab, "#!/bin/sh\nexec sleep 5\n");
        let ran = super::run(&config, &[], std::time::Duration::from_millis(10))
            .await
            .unwrap();
        assert_eq!(ran.status, None);
        assert_eq!(ran.stdout, [] as [u8; 0]);
    }
}
