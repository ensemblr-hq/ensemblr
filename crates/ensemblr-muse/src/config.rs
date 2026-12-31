//! Arguments, environment, `session/start`, `resume` and `fork` parameters, and MCP servers.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ensemblr_base::SessionId;
use ensemblr_harness::{
    ContributorMode, SessionError, SpawnSettings, StartError, TOOL_GATE_TIMEOUT, apply_environment,
    mcp_tool_prefix,
};
use serde_json::{Map, Value, json};
use tokio::process::Command;

/// The MCP server each app adds for its own agents.
pub(crate) const OWN_SERVER: &str = "ensemblr";

/// The arguments of the process that only lists a repository's hooks. It trusts
/// nothing, so it runs none of them.
pub(crate) const DISCOVERY_ARGUMENTS: [&str; 4] =
    ["serve", "--no-session-log", "--contributor-mode", "off"];

/// The mark an agent's processes carry. Muse clears a stdio MCP server's
/// environment, so it is written into each one's `env`.
const AGENT_MARK: &str = "ENSEMBLR_AGENT";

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
        hooks["state"] = switched_off
            .iter()
            .map(|key| (key.clone(), json!({"enabled": false})))
            .collect::<Map<_, _>>()
            .into();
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

/// Sets the environment of a `muse serve` process: the caller's variables, then
/// the ones the gate and the private data folder depend on, so that no caller's
/// value replaces them.
///
/// Takes the `command`, the session's `settings`, the private `data_home` and,
/// when the session has skills of its own, the merged `skills_home`.
pub(crate) fn environment(
    command: &mut Command,
    settings: &SpawnSettings,
    data_home: &Path,
    skills_home: Option<&Path>,
) {
    apply_environment(command, &settings.environment);
    command
        .env("XDG_DATA_HOME", data_home)
        .env("MUSE_EXPERIMENTAL_MSP_CLIENT_HOOKS", "on")
        .env("MUSE_DISABLE_APPROVAL_JUDGE", "1")
        .env("MUSE_NO_AUTO_UPDATE", "1")
        .env_remove("MUSE_SESSIONS_DIR");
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

/// The user's own `XDG_DATA_HOME`, which the agent's commands get back.
///
/// Takes the session's `settings` and the value this process `inherited`, and
/// returns what a command would have seen without the private folder.
pub(crate) fn user_data_home(
    settings: &SpawnSettings,
    inherited: Option<OsString>,
) -> Option<OsString> {
    if let Some((_, value)) = entry(&settings.environment, "XDG_DATA_HOME") {
        return value.clone();
    }
    settings
        .wrapper
        .iter()
        .flat_map(|wrapper| &wrapper.environment)
        .find(|(name, _)| name == "XDG_DATA_HOME")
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
        config["developerPrompt"] = prompt.as_str().into();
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
    while let Some(start) = rest.find("${") {
        let Some(length) = rest[start..].find('}') else {
            break;
        };
        let reference = &rest[start..=start + length];
        let inner = &reference[2..reference.len() - 1];
        let (name, default) = match inner.split_once(":-") {
            Some((name, default)) => (name, Some(default)),
            None => (inner, None),
        };
        let value = entry(variables, name)
            .and_then(|(_, value)| value.as_deref())
            .and_then(OsStr::to_str);
        filled.push_str(&rest[..start]);
        filled.push_str(value.or(default).unwrap_or(reference));
        rest = &rest[start + reference.len()..];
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
    let text = |key: &str| {
        server
            .get(key)
            .and_then(Value::as_str)
            .map(|text| Value::from(expand(text, variables)))
    };
    let stdio = matches!(kind, Some("stdio")) || kind.is_none() && server.contains_key("command");
    let mut muse = Map::new();
    if stdio {
        muse.insert("transport".to_owned(), "stdio".into());
        muse.insert(
            "command".to_owned(),
            text("command").ok_or("has no `command`")?,
        );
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
    } else if matches!(kind, Some("http")) || kind.is_none() && server.contains_key("url") {
        muse.insert("transport".to_owned(), "streamableHttp".into());
        muse.insert("url".to_owned(), text("url").ok_or("has no `url`")?);
        if let Some(headers) = server.get("headers") {
            muse.insert("headers".to_owned(), string_map(headers, variables)?.into());
        }
    } else if kind.is_none() {
        return Err("has neither a `command` nor a `url`");
    } else if name == OWN_SERVER {
        return Err("uses a transport Muse doesn't have");
    } else {
        return Ok(None);
    }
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

/// Adds [`session_config`]'s `config` to `params`.
///
/// Takes both and returns the parameters.
fn with_config(mut params: Value, config: Value) -> Value {
    params["config"] = config;
    params
}

/// Adds the model a session asks for to `params`.
///
/// Takes the parameters and the settings, and returns the parameters.
fn with_model(mut params: Value, settings: &SpawnSettings) -> Value {
    if let Some(model) = &settings.model {
        params["modelId"] = model.as_str().into();
    }
    params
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
    with_model(with_config(params, config), settings)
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
    with_model(with_config(params, config), settings)
}

/// `session/fork`'s parameters.
///
/// Takes the `source` session, a fresh `command_id`, MSP's `cut_point` when the
/// fork stops short of the end, and [`session_config`]'s `config`.
pub(crate) fn fork_params(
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
    let mut params = with_config(params, config);
    if let Some(cut_point) = cut_point {
        params["cutPoint"] = cut_point;
    }
    params
}

/// The skill folders inside `folder`, by name. A folder that isn't there has
/// none.
///
/// Takes the folder and returns each skill's name and path.
///
/// # Errors
///
/// Why the folder couldn't be read.
async fn skills_in(folder: &Path) -> io::Result<Vec<(OsString, PathBuf)>> {
    let mut entries = match tokio::fs::read_dir(folder).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut skills = Vec::new();
    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();
        if tokio::fs::metadata(&path)
            .await
            .is_ok_and(|found| found.is_dir())
        {
            skills.push((entry.file_name(), path));
        }
    }
    Ok(skills)
}

/// Links the user's skills and the session's into one folder under `parent`,
/// for `TBH_USER_SKILLS_HOME`, which replaces only `~/.agents/skills`.
///
/// The folder is named after what it links, so sessions with the same skills
/// share it and none reads one half built.
///
/// Takes the `user`'s skills folder, the session's skill `roots` and `parent`,
/// and returns the folder. The first of a name wins, the user's before all.
///
/// # Errors
///
/// Why a folder couldn't be read or the links made.
pub(crate) async fn merged_skills(
    user: Option<&Path>,
    roots: &[PathBuf],
    parent: &Path,
) -> io::Result<PathBuf> {
    static BUILDS: AtomicU64 = AtomicU64::new(0);
    let mut skills = BTreeMap::new();
    for folder in user.into_iter().chain(roots.iter().map(PathBuf::as_path)) {
        for (name, path) in skills_in(folder).await? {
            skills.entry(name).or_insert(path);
        }
    }
    let mut hasher = DefaultHasher::new();
    skills.hash(&mut hasher);
    let merged = parent.join(format!("{:016x}", hasher.finish()));
    if tokio::fs::try_exists(&merged).await? {
        return Ok(merged);
    }
    let build = merged.with_extension(format!(
        "part{}-{}",
        std::process::id(),
        BUILDS.fetch_add(1, Ordering::Relaxed)
    ));
    tokio::fs::create_dir_all(&build).await?;
    for (name, path) in &skills {
        tokio::fs::symlink(path, build.join(name)).await?;
    }
    if let Err(error) = tokio::fs::rename(&build, &merged).await {
        tokio::fs::remove_dir_all(&build).await?;
        if !tokio::fs::try_exists(&merged).await? {
            return Err(error);
        }
    }
    Ok(merged)
}

#[cfg(test)]
mod tests;
