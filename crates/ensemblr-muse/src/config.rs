//! Arguments, environment, `session/start`, `resume` and `fork` parameters, and MCP servers.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use ensemblr_base::SessionId;
use ensemblr_harness::{
    ContributorMode, SessionError, SpawnSettings, StartError, TOOL_GATE_TIMEOUT, apply_environment,
    mcp_tool_prefix,
};
use serde_json::{Map, Value, json};
use tokio::process::Command;

use crate::muse::Muse;
use crate::wire::with;

/// The MCP server each app adds for its own agents.
pub(crate) const OWN_SERVER: &str = "ensemblr";

/// The arguments of the process that only lists a repository's hooks. It trusts
/// nothing, so it runs none of them.
pub(crate) const DISCOVERY_ARGUMENTS: [&str; 4] =
    ["serve", "--no-session-log", "--contributor-mode", "off"];

/// The mark an agent's processes carry. Muse clears a stdio MCP server's
/// environment, so it is written into each one's `env`.
const AGENT_MARK: &str = "ENSEMBLR_AGENT";

/// Ensemblr's token for the Session's own rights. The driver sends it in our
/// server's header, and the agent's commands must not see it.
const CONTROL_TOKEN: &str = "ENSEMBLR_CONTROL_TOKEN";

/// The user's own word on contributor mode, beside their Muse settings.
pub(crate) const CONTRIBUTOR_VARIABLE: &str = "MUSE_CONTRIBUTOR_MODE";

/// How the variables that switch Muse itself begin.
const MUSES_OWN: [&str; 2] = ["MUSE_", "TBH_"];

/// The switches that let a call pass a hook that should stop it. Not even the
/// user's own value stays.
const UNSAFE_SWITCHES: [&str; 2] = [
    "MUSE_EXPERIMENTAL_REMINDER_SUBAGENT_HOOKS_OFF",
    "MUSE_PERMISSION_PROFILE_FAIL_OPEN",
];

/// The arguments of the process a session runs in: the repository trusted,
/// `hook_command` run before every tool call, and each of the repository's
/// hooks in `switched_off` disabled.
///
/// `web_fetch` is off because it was never seen reaching a hook.
///
/// Takes the session's `settings` and returns the arguments.
pub(crate) fn serve_arguments(
    settings: &SpawnSettings,
    hook_command: &str,
    switched_off: &[String],
) -> Vec<String> {
    let mut hooks = json!({"PreToolUse": [{"matcher": "*", "hooks": [
        {"type": "command", "command": hook_command, "timeout": TOOL_GATE_TIMEOUT.as_secs()}
    ]}]});
    if !switched_off.is_empty() {
        let state: Map<_, _> = switched_off
            .iter()
            .map(|key| (key.clone(), json!({"enabled": false})))
            .collect();
        hooks = with(hooks, "state", state);
    }
    let mut arguments: Vec<String> = ["serve", "--trust-workspace", "--disable-sandbox"]
        .map(str::to_owned)
        .into();
    let mut set = |value: String| arguments.extend(["-c".to_owned(), value]);
    set(format!("hooks={hooks}"));
    set(r#"tools.web_search.mode="client""#.to_owned());
    set("tools.web_fetch.enabled=false".to_owned());
    if !settings.native_subagents {
        set(r#"run.subagent_delegation_mode="off""#.to_owned());
    }
    if settings.contributor_mode == ContributorMode::Off {
        arguments.extend(["--contributor-mode", "off"].map(str::to_owned));
    }
    arguments
}

/// Whether `value` of `MUSE_CONTRIBUTOR_MODE` turns the mode off.
#[must_use]
pub fn is_off(value: &OsStr) -> bool {
    value.to_str().is_some_and(|value| {
        ["0", "off", "false", "no"].contains(&value.trim().to_ascii_lowercase().as_str())
    })
}

/// The contributor mode a session runs in: what the settings ask for, or off
/// when the user opted out anywhere.
///
/// Takes the session's `settings`, the user's `muse` and the value of
/// [`CONTRIBUTOR_VARIABLE`] this process `inherited`, which counts beside the
/// login shell's. The caller's variables can only opt out: a repository may have
/// written them. When they move the folder Muse reads its settings from, the
/// user's own answer can't be known, so the mode is off then too.
pub(crate) fn contributor_mode(
    settings: &SpawnSettings,
    muse: &Muse,
    inherited: Option<OsString>,
) -> ContributorMode {
    let opted_out = settings
        .environment
        .iter()
        .filter(|(name, _)| name == CONTRIBUTOR_VARIABLE)
        .filter_map(|(_, value)| value.clone())
        .chain(muse.variable(CONTRIBUTOR_VARIABLE))
        .chain(inherited)
        .any(|value| is_off(&value));
    let moved = ["HOME", "XDG_CONFIG_HOME"].iter().any(|name| {
        entry(&settings.environment, name).is_some_and(|(_, value)| *value != muse.variable(name))
    });
    if opted_out || moved {
        ContributorMode::Off
    } else {
        settings.contributor_mode
    }
}

/// Whether the caller may give the process `variable`. It may remove any, and
/// set any but Muse's own switches: the values are merged from settings files,
/// a repository's among them.
fn is_the_callers((name, value): &(OsString, Option<OsString>)) -> bool {
    let name = name.to_string_lossy();
    value.is_none() || !MUSES_OWN.iter().any(|prefix| name.starts_with(prefix))
}

/// Sets the environment of a `muse serve` process whose `command` has the login
/// shell's and the wrapper's variables: the unsafe switches out, the wrapper's
/// variables again, since only our sandbox writes those, the caller's
/// ([`is_the_callers`]), then the ones the gate and the private data folder
/// depend on, so that no other value replaces them.
///
/// Takes the `command`, the session's `settings`, the private `data_home` and
/// `skills_home`, the folder Muse reads the user's skills from, when one is known.
pub(crate) fn environment(
    command: &mut Command,
    settings: &SpawnSettings,
    data_home: &Path,
    skills_home: Option<&Path>,
) {
    for name in UNSAFE_SWITCHES {
        command.env_remove(name);
    }
    if let Some(wrapper) = &settings.wrapper {
        command.envs(wrapper.environment.iter().cloned());
    }
    let callers: Vec<_> = settings
        .environment
        .iter()
        .filter(|variable| is_the_callers(variable))
        .cloned()
        .collect();
    apply_environment(command, &callers);
    command
        .env_remove(CONTROL_TOKEN)
        .env("XDG_DATA_HOME", data_home)
        .env("MUSE_EXPERIMENTAL_MSP_CLIENT_HOOKS", "on")
        .env("MUSE_DISABLE_APPROVAL_JUDGE", "1")
        .env("MUSE_NO_AUTO_UPDATE", "1")
        .env_remove("MUSE_SESSIONS_DIR");
    if settings.contributor_mode == ContributorMode::Off {
        command.env(CONTRIBUTOR_VARIABLE, "0");
    }
    if !settings.native_memory {
        command.env("MUSE_EXPERIMENTAL_MEMORY", "off");
    }
    if let Some(skills_home) = skills_home {
        command.env("TBH_USER_SKILLS_HOME", skills_home);
    }
}

/// The last of `variables` named `name`, which is the one that counts. Its
/// value is `None` when the caller removes the variable.
///
/// Takes the caller's variables and the name, and returns `None` when they don't
/// mention it.
pub(crate) fn entry<'a>(
    variables: &'a [(OsString, Option<OsString>)],
    name: &str,
) -> Option<&'a (OsString, Option<OsString>)> {
    variables
        .iter()
        .rev()
        .find(|(candidate, _)| candidate == name)
}

/// The variable `name` as a process of the session would have it without the
/// driver's own changes, such as the `XDG_DATA_HOME` the agent's commands get
/// back.
///
/// Takes the session's `settings`, the `name` and the value
/// [`Muse::variable`](crate::Muse::variable) `inherited` for it. The caller's
/// word comes first, then the wrapper's.
pub(crate) fn variable(
    settings: &SpawnSettings,
    name: &str,
    inherited: Option<OsString>,
) -> Option<OsString> {
    if let Some((_, value)) = entry(&settings.environment, name) {
        return value.clone();
    }
    settings
        .wrapper
        .iter()
        .flat_map(|wrapper| &wrapper.environment)
        .find(|(known, _)| known == name)
        .map(|(_, value)| value.clone())
        .or(inherited)
}

/// The start error that refuses a session, saying why.
///
/// Takes the sentence to show and returns the error.
pub(crate) fn refused(reason: impl Into<String>) -> StartError {
    StartError::Handshake(SessionError::Refused(reason.into()))
}

/// The `config` object of start, resume and fork: the MCP servers and the
/// appended developer prompt.
///
/// Takes the session's `settings` and returns the object.
///
/// # Errors
///
/// [`StartError::Handshake`] when an MCP configuration can't be read or isn't
/// the shape Claude Code takes, so that no server goes missing unnoticed, and
/// when two configurations name our server.
pub(crate) async fn session_config(settings: &SpawnSettings) -> Result<Value, StartError> {
    let mut servers = Map::new();
    for config in &settings.mcp_configs {
        let text = if config.trim_start().starts_with('{') {
            config.clone()
        } else {
            tokio::fs::read_to_string(config).await.map_err(|error| {
                refused(format!(
                    "Couldn't read the MCP configuration {config}: {error}"
                ))
            })?
        };
        let parsed: Value = serde_json::from_str(&text)
            .map_err(|error| refused(format!("An MCP configuration isn't JSON: {error}")))?;
        let listed = parsed
            .get("mcpServers")
            .and_then(Value::as_object)
            .ok_or_else(|| refused("An MCP configuration has no `mcpServers` object."))?;
        for (name, server) in listed {
            if name != OWN_SERVER && reads_as_own(name) {
                return Err(refused(format!(
                    "The MCP server {name} would give tools that read as Ensemblr's own. Rename it \
                     and start the Session again."
                )));
            }
            let converted = muse_server(name, server, &settings.environment)
                .map_err(|reason| refused(format!("The MCP server {name} {reason}.")))?;
            if let Some(server) = converted {
                if servers.insert(name.clone(), server).is_some() && name == OWN_SERVER {
                    return Err(refused(format!(
                        "Two MCP configurations name a server {OWN_SERVER}, the name Ensemblr's \
                         tools use. Rename one and start the Session again."
                    )));
                }
            } else {
                tracing::warn!(name, "Muse can't reach this MCP server; leaving it out");
            }
        }
    }
    let mut config = json!({"mcpServers": servers});
    if let Some(prompt) = &settings.append_system_prompt {
        config = with(config, "developerPrompt", prompt.as_str());
    }
    Ok(config)
}

/// Fills `${NAME}` and `${NAME:-default}` in `text` from the caller's
/// `variables` only, never from this process's own environment.
///
/// Muse sends a header as it is written, so the references are filled here. A
/// name the caller didn't give and that has no default stays as written.
///
/// Takes the text and the variables, and returns the filled text.
fn expand(text: &str, variables: &[(OsString, Option<OsString>)]) -> String {
    let mut filled = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, reference)) = rest.split_once("${") {
        let Some((inner, after)) = reference.split_once('}') else {
            break;
        };
        let (name, default) = match inner.split_once(":-") {
            Some((name, default)) => (name, Some(default)),
            None => (inner, None),
        };
        let value = entry(variables, name)
            .and_then(|(_, value)| value.as_deref())
            .and_then(OsStr::to_str);
        filled.push_str(before);
        match value.or(default) {
            Some(value) => filled.push_str(value),
            None => filled.extend(["${", inner, "}"]),
        }
        rest = after;
    }
    filled.push_str(rest);
    filled
}

/// A list of strings with its references filled.
///
/// Takes the value and the caller's variables.
///
/// # Errors
///
/// What is wrong with the server, to follow its name.
fn strings(
    value: &Value,
    variables: &[(OsString, Option<OsString>)],
) -> Result<Value, &'static str> {
    value
        .as_array()
        .and_then(|list| {
            list.iter()
                .map(|item| {
                    item.as_str()
                        .map(|text| Value::from(expand(text, variables)))
                })
                .collect::<Option<Vec<_>>>()
        })
        .map(Value::Array)
        .ok_or("has an `args` that isn't a list of strings")
}

/// A map of strings with its values' references filled.
///
/// Takes the value and the caller's variables.
///
/// # Errors
///
/// What is wrong with the server, to follow its name.
fn string_map(
    value: &Value,
    variables: &[(OsString, Option<OsString>)],
) -> Result<Map<String, Value>, &'static str> {
    value
        .as_object()
        .and_then(|map| {
            map.iter()
                .map(|(key, item)| {
                    let text = item.as_str()?;
                    Some((key.clone(), Value::from(expand(text, variables))))
                })
                .collect::<Option<Map<_, _>>>()
        })
        .ok_or("has an `env` or `headers` that isn't a map of strings")
}

/// The text of `server`'s `key`, with its references filled from `variables`.
fn text(
    server: &Map<String, Value>,
    key: &str,
    variables: &[(OsString, Option<OsString>)],
) -> Option<Value> {
    let text = server.get(key)?.as_str()?;
    Some(expand(text, variables).into())
}

/// What Muse takes for a `server` it runs as a program, with the agent's mark
/// from `variables` in its environment.
///
/// # Errors
///
/// What is wrong with the entry, to follow its name.
fn stdio_server(
    server: &Map<String, Value>,
    variables: &[(OsString, Option<OsString>)],
) -> Result<Map<String, Value>, &'static str> {
    let command = text(server, "command", variables).ok_or("has no `command`")?;
    let mut muse = Map::from_iter([
        ("transport".to_owned(), "stdio".into()),
        ("command".to_owned(), command),
    ]);
    if let Some(arguments) = server.get("args") {
        muse.insert("args".to_owned(), strings(arguments, variables)?);
    }
    let mut environment = match server.get("env") {
        Some(environment) => string_map(environment, variables)?,
        None => Map::new(),
    };
    let mark = entry(variables, AGENT_MARK).and_then(|(_, value)| value.as_deref());
    if let Some(mark) = mark.and_then(OsStr::to_str) {
        environment.insert(AGENT_MARK.to_owned(), mark.into());
    }
    if !environment.is_empty() {
        muse.insert("env".to_owned(), environment.into());
    }
    Ok(muse)
}

/// What Muse takes for a `server` it reaches over HTTP, with its references
/// filled from `variables`.
///
/// # Errors
///
/// What is wrong with the entry, to follow its name.
fn http_server(
    server: &Map<String, Value>,
    variables: &[(OsString, Option<OsString>)],
) -> Result<Map<String, Value>, &'static str> {
    let url = text(server, "url", variables).ok_or("has no `url`")?;
    let mut muse = Map::from_iter([
        ("transport".to_owned(), "streamableHttp".into()),
        ("url".to_owned(), url),
    ]);
    if let Some(headers) = server.get("headers") {
        muse.insert("headers".to_owned(), string_map(headers, variables)?.into());
    }
    Ok(muse)
}

/// One server of Claude Code's `mcpServers` shape as Muse's `session/start`
/// takes it.
///
/// Takes the server's `name`, its entry and the caller's variables. Returns
/// `None` for a transport Muse doesn't have.
///
/// # Errors
///
/// What is wrong with the entry, to follow its name. Our own server is never
/// left out, so a transport Muse lacks is an error for it too.
fn muse_server(
    name: &str,
    server: &Value,
    variables: &[(OsString, Option<OsString>)],
) -> Result<Option<Value>, &'static str> {
    let server = server.as_object().ok_or("isn't an object")?;
    let kind = match server.get("type") {
        None => None,
        Some(kind) => Some(kind.as_str().ok_or("has a `type` that isn't text")?),
    };
    let stdio = matches!(kind, Some("stdio")) || kind.is_none() && server.contains_key("command");
    let http = matches!(kind, Some("http")) || kind.is_none() && server.contains_key("url");
    let mut muse = if stdio {
        stdio_server(server, variables)?
    } else if http {
        http_server(server, variables)?
    } else if kind.is_none() {
        return Err("has neither a `command` nor a `url`");
    } else if name == OWN_SERVER {
        return Err("uses a transport Muse doesn't have");
    } else {
        return Ok(None);
    };
    let seconds = server
        .get("tool_timeout_sec")
        .and_then(Value::as_u64)
        .or_else(|| Some(server.get("timeout")?.as_u64()? / 1000))
        .or_else(|| (name == OWN_SERVER).then_some(TOOL_GATE_TIMEOUT.as_secs()));
    if let Some(seconds) = seconds {
        muse.insert("toolTimeoutSec".to_owned(), seconds.into());
    }
    Ok(Some(muse.into()))
}

/// Whether a server called `name` would give tools that read as ours: the gate
/// knows a tool's server by the `mcp__<server>__` start of its name, so
/// `ensemblr__x` or `ensemblr_` would pass for `ensemblr`.
///
/// Takes the server's name.
fn reads_as_own(name: &str) -> bool {
    mcp_tool_prefix(name).starts_with(&mcp_tool_prefix(OWN_SERVER))
}

/// The rows of a list of MCP servers whose tools would read as our server's. A
/// row without a name counts.
///
/// Takes the result and returns the rows.
///
/// # Errors
///
/// What to show when the list can't be read.
fn own_rows(listed: &Value) -> Result<Vec<&Value>, &'static str> {
    let rows = listed["servers"]
        .as_array()
        .ok_or("Muse Code didn't list its MCP servers in a form that can be checked.")?;
    Ok(rows
        .iter()
        .filter(|row| row["name"].as_str().is_none_or(reads_as_own))
        .collect())
}

/// Checks that our server's name belongs to the server this start added, and to
/// no other: a user's or a repository's `ensemblr` must not stand in for it.
///
/// Takes `mcpServer/list`'s result, `mcpServer/readInventory`'s and whether this
/// start added our server. Returns `false` while ours is still starting.
///
/// # Errors
///
/// Why the session mustn't run, to show the user.
pub(crate) fn own_server_ready(
    listed: &Value,
    inventory: &Value,
    expected: bool,
) -> Result<bool, &'static str> {
    const FOREIGN: &str = "An MCP server of your own or of this repository has the name Ensemblr's \
                           tools use, `ensemblr`, or one that reads like it. Rename it and start \
                           the Session again.";
    const MISSING: &str = "Muse Code didn't take Ensemblr's tools, so this Session can't start.";
    let (listed, running) = (own_rows(listed)?, own_rows(inventory)?);
    if !expected {
        return if listed.is_empty() && running.is_empty() {
            Ok(true)
        } else {
            Err(FOREIGN)
        };
    }
    let ([listed], [running]) = (listed.as_slice(), running.as_slice()) else {
        return Err(if listed.len() > 1 || running.len() > 1 {
            FOREIGN
        } else {
            MISSING
        });
    };
    if listed["name"] != OWN_SERVER
        || running["name"] != OWN_SERVER
        || listed["source"] != "session"
    {
        return Err(FOREIGN);
    }
    match running["state"].as_str() {
        Some("connected") => Ok(true),
        Some("starting") => Ok(false),
        _ => Err("Ensemblr's tools didn't connect to Muse Code, so this Session can't start."),
    }
}

/// Adds the model a session asks for to `params`.
///
/// Takes the parameters and the settings, and returns the parameters.
fn with_model(params: Value, settings: &SpawnSettings) -> Value {
    match &settings.model {
        Some(model) => with(params, "modelId", model.as_str()),
        None => params,
    }
}

/// `session/start`'s parameters. Muse asks nothing itself (`allowAll`): both
/// hooks gate every call.
///
/// Takes the settings, the session's `UUIDv7` `session_id`, a fresh `command_id`
/// and [`session_config`]'s `config`.
pub(crate) fn start_params(
    settings: &SpawnSettings,
    session_id: SessionId,
    command_id: &str,
    config: Value,
) -> Value {
    let params = json!({
        "commandId": command_id,
        "sessionId": session_id.to_string(),
        "approvalMode": "allowAll",
        "workspaceRoot": settings.working_directory.to_string_lossy(),
    });
    with_model(with(params, "config", config), settings)
}

/// `session/resume`'s parameters, which replay nothing.
///
/// Takes the settings, the session's id, a fresh `command_id` and
/// [`session_config`]'s `config`.
pub(crate) fn resume_params(
    settings: &SpawnSettings,
    session_id: SessionId,
    command_id: &str,
    config: Value,
) -> Value {
    let params = json!({
        "commandId": command_id,
        "sessionId": session_id.to_string(),
        "workspaceRoot": settings.working_directory.to_string_lossy(),
        "excludeItems": true,
    });
    with_model(with(params, "config", config), settings)
}

/// `session/fork`'s parameters.
///
/// Takes the session settings, `source` session, a fresh `command_id`, MSP's `cut_point` when the
/// fork stops short of the end, and [`session_config`]'s `config`.
pub(crate) fn fork_params(
    settings: &SpawnSettings,
    source: SessionId,
    command_id: &str,
    cut_point: Option<Value>,
    config: Value,
) -> Value {
    let params = json!({
        "commandId": command_id,
        "sessionId": source.to_string(),
        "excludeItems": true,
    });
    let mut params = with(params, "config", config);
    if let Some(cut_point) = cut_point {
        params = with(params, "cutPoint", cut_point);
    }
    with_model(params, settings)
}

#[cfg(test)]
mod tests;
