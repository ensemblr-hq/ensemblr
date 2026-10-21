//! What a thread starts with, from the [`SpawnSettings`] a Claude Code
//! session would start with.
//!
//! Codex reads the user's own `config.toml` as it always does; a thread's
//! `config` only adds to it:
//!
//! - `features.apps` off: Codex's built-in `codex_apps` server reaches
//!   the connectors of the user's Codex account, which no Connector of
//!   Concierge's decides (ADR 0056).
//! - `features.default_mode_request_user_input` on, so Codex can ask the
//!   user Questions (ADR 0038). Codex 0.163 has it under development and
//!   off by default.
//! - `mcp_servers`: the servers of each `--mcp-config` the settings name,
//!   such as Computer use's (ADR 0022). Codex 0.163 adds them to the
//!   user's own `[mcp_servers]`, which stay (checked live).
//!
//! The settings only Claude Code reads are left out: its settings JSON, its
//! permission mode, `--add-dir`, `--chrome`.

use concierge_harness::{SessionStart, SpawnSettings};
use serde_json::{Map, Value, json};

/// The `sandboxPolicy` each turn runs with. Below Full access the daemon's
/// OS sandbox already holds Codex, and Codex's own couldn't nest inside
/// it, so Codex is told an external one bounds it (ADR 0004).
pub(crate) fn sandbox_policy(settings: &SpawnSettings) -> Value {
    if settings.wrapper.is_some() {
        json!({"type": "externalSandbox", "networkAccess": "enabled"})
    } else {
        json!({"type": "dangerFullAccess"})
    }
}

/// The parameters of `thread/start`, or of `thread/resume` for a resumed
/// session: Codex keeps neither the approval policy nor the instructions
/// across a resume.
pub(crate) fn thread_params(
    settings: &SpawnSettings,
    start: SessionStart,
    mcp_servers: Map<String, Value>,
) -> Value {
    let mut params = Map::new();
    params.insert(
        "cwd".to_owned(),
        settings.working_directory.to_string_lossy().into(),
    );
    // Every command and edit comes to Concierge, which decides by the
    // Task's Approval mode.
    params.insert("approvalPolicy".to_owned(), "untrusted".into());
    // Turns replace it with `sandbox_policy`; `externalSandbox` is only
    // a turn's.
    params.insert("sandbox".to_owned(), "danger-full-access".into());
    if let Some(prompt) = &settings.append_system_prompt {
        params.insert("developerInstructions".to_owned(), prompt.as_str().into());
    }
    if let Some(model) = &settings.model {
        params.insert("model".to_owned(), model.as_str().into());
    }
    let mut config = Map::new();
    config.insert(
        "features".to_owned(),
        json!({"apps": false, "default_mode_request_user_input": true}),
    );
    config.insert("mcp_servers".to_owned(), Value::Object(mcp_servers));
    params.insert("config".to_owned(), Value::Object(config));
    if let SessionStart::Resume(id) = start {
        params.insert("threadId".to_owned(), id.to_string().into());
    }
    Value::Object(params)
}

/// The MCP servers of `configs`, each Claude Code's `--mcp-config`: the
/// JSON `{"mcpServers": {...}}` itself, or the path of a file holding it.
/// Codex takes a program's `command`, `args` and `env`, and an HTTP
/// server's `url` and `http_headers`. One it can't take, or a file that
/// can't be read, is left out with a warning.
pub(crate) async fn mcp_servers(configs: &[String]) -> Map<String, Value> {
    let mut servers = Map::new();
    for config in configs {
        let text = if config.trim_start().starts_with('{') {
            config.clone()
        } else {
            match tokio::fs::read_to_string(config).await {
                Ok(text) => text,
                Err(error) => {
                    tracing::warn!(%error, path = config, "couldn't read an MCP configuration");
                    continue;
                }
            }
        };
        let Ok(parsed) = serde_json::from_str::<Value>(&text) else {
            tracing::warn!("an MCP configuration isn't JSON; leaving it out");
            continue;
        };
        let listed = parsed.get("mcpServers").and_then(Value::as_object);
        for (name, server) in listed.into_iter().flatten() {
            if let Some(server) = codex_server(server) {
                servers.insert(name.clone(), server);
            } else {
                tracing::warn!(name, "Codex can't reach this MCP server; leaving it out");
            }
        }
    }
    servers
}

/// One server of a `--mcp-config` as Codex's `mcp_servers` takes it: a
/// program, or a server reached over streamable HTTP.
fn codex_server(server: &Value) -> Option<Value> {
    let kind = server.get("type").and_then(Value::as_str);
    let fields: &[(&str, &str)] = match kind {
        None | Some("stdio") if server.get("command").is_some() => {
            &[("command", "command"), ("args", "args"), ("env", "env")]
        }
        None | Some("http") if server.get("url").is_some() => {
            &[("url", "url"), ("headers", "http_headers")]
        }
        _ => return None,
    };
    let codex: Map<String, Value> = fields
        .iter()
        .filter_map(|(from, to)| {
            server
                .get(*from)
                .map(|value| ((*to).to_owned(), value.clone()))
        })
        .collect();
    Some(Value::Object(codex))
}

#[cfg(test)]
mod tests {
    use concierge_core::SessionId;
    use concierge_harness::{SessionStart, SpawnSettings, Wrapper};
    use serde_json::{Map, json};

    use super::{mcp_servers, sandbox_policy, thread_params};

    #[tokio::test]
    async fn mcp_configurations_become_codex_servers_from_json_or_a_file() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("mcp.json");
        std::fs::write(
            &file,
            r#"{"mcpServers":{"remote":{"type":"http","url":"https://x","headers":{"A":"b"}},
                "old":{"type":"sse","url":"https://y"}}}"#,
        )
        .unwrap();
        let configs = [
            r#"{"mcpServers":{"computer-use":{"command":"/bin/cu","args":["--mcp"],"env":{"K":"v"}}}}"#
                .to_owned(),
            file.to_string_lossy().into_owned(),
            "/nowhere/mcp.json".to_owned(),
        ];

        let servers = mcp_servers(&configs).await;

        assert_eq!(
            serde_json::Value::Object(servers),
            json!({
                "computer-use": {"command": "/bin/cu", "args": ["--mcp"], "env": {"K": "v"}},
                "remote": {"url": "https://x", "http_headers": {"A": "b"}},
            })
        );
    }

    #[test]
    fn a_thread_starts_untrusted_with_the_prompt_and_resumes_by_id() {
        let settings = SpawnSettings {
            append_system_prompt: Some("You run in Concierge.".to_owned()),
            model: Some("gpt-6-luna".to_owned()),
            ..SpawnSettings::new("/home/user")
        };
        let id: SessionId = "01a15d9d-9385-7c73-9d4b-e17628db38e0".parse().unwrap();

        let params = thread_params(&settings, SessionStart::Resume(id), Map::new());

        assert_eq!(
            params,
            json!({
                "cwd": "/home/user",
                "approvalPolicy": "untrusted",
                "sandbox": "danger-full-access",
                "developerInstructions": "You run in Concierge.",
                "model": "gpt-6-luna",
                "config": {
                    "features": {"apps": false, "default_mode_request_user_input": true},
                    "mcp_servers": {},
                },
                "threadId": "01a15d9d-9385-7c73-9d4b-e17628db38e0",
            })
        );
        assert_eq!(
            thread_params(&settings, SessionStart::New(id), Map::new()).get("threadId"),
            None
        );
    }

    #[test]
    fn only_a_sandboxed_task_tells_codex_an_external_sandbox_holds_it() {
        let mut settings = SpawnSettings::new("/home/user");
        assert_eq!(
            sandbox_policy(&settings),
            json!({"type": "dangerFullAccess"})
        );

        settings.wrapper = Some(Wrapper {
            program: "/usr/bin/bwrap".into(),
            arguments: Vec::new(),
            environment: Vec::new(),
        });
        assert_eq!(
            sandbox_policy(&settings),
            json!({"type": "externalSandbox", "networkAccess": "enabled"})
        );
    }
}
