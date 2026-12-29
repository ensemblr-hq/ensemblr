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

/// The variables that hold a GitHub token, which only `gh` for its own host
/// may get (ADR 0240).
pub(crate) const GITHUB_TOKEN_VARIABLES: [&str; 4] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
];

/// The host aliases glab documents across versions, in precedence order.
const GITLAB_HOST_VARIABLES: [&str; 4] = ["GITLAB_HOST", "GITLAB_URI", "GITLAB_URL", "GL_HOST"];

/// Restricts `command`'s environment tokens to `target` using its frozen snapshot.
/// Conflicting aliases, API
/// authorities or insecure protocols remove tokens. Allowed tokens pin the API
/// authority and HTTPS so stored `api_host` aliases cannot redirect them. No
/// cross-authority API alias is implicitly trusted; stored credentials stay glab's.
pub(crate) fn scope_tokens(command: &mut tokio::process::Command, target: Option<&str>) {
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
        let api_host = api_setting(config, command, host, "api_host", host).await;
        let protocol = api_setting(config, command, host, "api_protocol", "https").await;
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
    scope_tokens(command, target);
}

/// Reads per-`host` `key` with `config`'s glab, cloning only `snapshot`'s frozen
/// overrides onto a fresh probe and withholding all forge credentials. Returns
/// successful output, `fallback` for an unset value, or no value on failure,
/// malformed text or timeout.
async fn api_setting(
    config: &Config,
    snapshot: &tokio::process::Command,
    host: &str,
    key: &str,
    fallback: &str,
) -> Option<String> {
    let mut probe = spawn::base_command(config, &config.glab);
    for (name, value) in snapshot.as_std().get_envs() {
        match value {
            Some(value) => probe.env(name, value),
            None => probe.env_remove(name),
        };
    }
    for token in GITLAB_TOKEN_VARIABLES
        .into_iter()
        .chain(GITHUB_TOKEN_VARIABLES)
    {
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
        fallback.to_owned()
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
/// * `input` - What goes on its standard input; `None` leaves it closed.
///
/// # Errors
///
/// `GlabUnavailable` when `glab` can't be started.
async fn run(
    config: &Config,
    args: &[String],
    patience: Duration,
    input: Option<Vec<u8>>,
) -> Result<Ran, Failure> {
    let mut command = spawn::command(config, &config.glab);
    scope_api_tokens(
        config,
        &mut command,
        args.windows(2).find_map(|pair| match pair {
            [flag, host] if flag == "--hostname" => Some(host.as_str()),
            _ => None,
        }),
    )
    .await;
    let args = host_arguments(&mut command, args);
    command.args(args);
    let ran = async {
        match input {
            Some(input) => crate::git::cli::fed(command, input).await,
            None => command.output().await,
        }
    };
    match tokio::time::timeout(patience, ran).await {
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
        None,
    )
    .await?;
    parse_include(&ran.stdout).ok_or(Failure::GlabFailed {
        command: GlabCommand::Api,
        status: ran.status,
    })
}

/// Calls GitLab's REST API as [`api`] does, with the JSON `body` on `glab`'s
/// standard input, never in its arguments, and says it is JSON: `glab` doesn't
/// for a body it reads there.
///
/// # Arguments
///
/// As [`api`], with `body` the request body.
///
/// # Errors
///
/// As [`api`].
pub(crate) async fn api_fed(
    config: &Config,
    host: &str,
    method: &str,
    path: &str,
    body: Vec<u8>,
) -> Result<ApiAnswer, Failure> {
    let mut args = api_arguments(host, method, path, &[], None);
    let at = args.len().saturating_sub(1);
    let json = ["-H", "Content-Type: application/json", "--input", "-"];
    args.splice(at..at, json.map(str::to_owned));
    let ran = run(config, &args, GLAB_WRITE_PATIENCE, Some(body)).await?;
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
    for token in GITHUB_TOKEN_VARIABLES {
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
    let mut hosts = match run(config, &args, GLAB_PATIENCE, None).await {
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
            host.user = fresh_login(config, &host.host).await;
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
    let source = token.map_or(TokenSource::Stored, |variable| TokenSource::Environment {
        variable: (*variable).to_owned(),
    });
    vec![GlabHost {
        host,
        user: None,
        source,
    }]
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

/// Reads the current username on `host`; failure and empty replies confer no ownership.
pub(crate) async fn fresh_login(config: &Config, host: &str) -> Option<String> {
    api(config, host, "GET", "user", &[], None)
        .await
        .ok()
        .filter(ApiAnswer::ok)
        .and_then(|answer| serde_json::from_slice::<Value>(&answer.body).ok())
        .and_then(|user| {
            user.get("username")
                .and_then(Value::as_str)
                .map(str::to_owned)
        })
        .filter(|login| !login.is_empty())
}

#[cfg(test)]
mod tests;
