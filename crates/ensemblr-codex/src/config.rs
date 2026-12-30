//! What a thread starts with, from the [`SpawnSettings`] a Claude Code
//! session would start with.
//!
//! Codex reads the user's own `config.toml` as it always does; a thread's
//! `config` only adds to it:
//!
//! - `apps`: what the Connector of each app of the user's Codex account
//!   says, from [`SpawnSettings::codex_apps`]. The thread asks the caller
//!   to review app calls and disables apps set to Off (ADRs 0096, 0222).
//! - `features.default_mode_request_user_input` on, so Codex can ask the
//!   user Questions (ADR 0038). Codex 0.163 has it under development and
//!   off by default. `features.multi_agent` and `features.multi_agent_v2`
//!   off when the caller delegates for the thread ([`SpawnSettings::native_subagents`]).
//! - `project_doc_fallback_filenames`: `CLAUDE.md`, so a Task in a Project
//!   reads the Project's Instructions where no `AGENTS.md` is (ADR 0090).
//! - `mcp_servers`: the servers of each `--mcp-config` the settings name,
//!   such as Computer use's (ADR 0022). Codex merges them with the user's
//!   own servers. The driver sets configured servers and tools to
//!   `prompt` (ADR 0169).
//! - `plugins`: the same approval overlay for plugin servers and tools in
//!   the effective config (ADR 0224).
//! - `hooks`: the gate's `PreToolUse` hook and MCP approval elicitations
//!   when the caller gates tool calls ([`crate::gate`], ADRs 0169 and 0224).
//!
//! The settings only Claude Code reads are left out: its settings JSON, its
//! permission mode, `--add-dir`, `--chrome`.

use ensemblr_base::SessionId;
use ensemblr_harness::{SessionStart, SpawnSettings};
use serde_json::{Map, Value, json};

use crate::apps;

/// The app-server client receives approval requests addressed to this reviewer.
pub(crate) const USER_REVIEWER: &str = "user";

/// Shown when the reported Codex reviewer cannot send approvals to the caller.
pub(crate) const REVIEWER_REFUSAL: &str = "Codex is set to review approvals itself, so its tool calls can't be checked here. Your organization's Codex settings may require this. Ask its administrator to allow `approvals_reviewer = \"user\"`.";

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
/// across a resume. The app overrides come from `effective`, the response
/// to `config/read` for this working directory. The thread uses
/// `untrusted`, which the app-server accepts even though Codex 0.167
/// retired it in `config.toml`. The gate hook checks shell and ordinary
/// model MCP calls. A turn replaces the thread's sandbox with `sandbox_policy`.
/// Disable both native subagent features when the caller delegates, and
/// load hooks and use MCP approval elicitations when the caller gates tools.
/// Projects without `AGENTS.md` can use Concierge's Instructions.
/// `settings` supplies launch choices, `start` selects the new or resumed thread,
/// and `mcp_servers` supplies its servers. `hooks` supplies an optional gate;
/// `memory_features` lists supported native-memory features to disable when requested.
/// Returns the thread-opening JSON parameters.
pub(crate) fn thread_params(
    settings: &SpawnSettings,
    start: SessionStart,
    mcp_servers: Map<String, Value>,
    effective: &Value,
    hooks: Option<&Value>,
    memory_features: &[String],
) -> Value {
    let plugins = ask_on_plugin_servers(effective);
    let mut params = Map::new();
    params.insert(
        "cwd".to_owned(),
        settings.working_directory.to_string_lossy().into(),
    );
    params.insert("approvalPolicy".to_owned(), "untrusted".into());
    params.insert("approvalsReviewer".to_owned(), USER_REVIEWER.into());
    params.insert("sandbox".to_owned(), "danger-full-access".into());
    if let Some(prompt) = &settings.append_system_prompt {
        params.insert("developerInstructions".to_owned(), prompt.as_str().into());
    }
    if let Some(model) = &settings.model {
        params.insert("model".to_owned(), model.as_str().into());
    }
    let mut config = Map::new();
    let mut features =
        Map::from_iter([("default_mode_request_user_input".to_owned(), true.into())]);
    if !settings.native_subagents {
        features.insert("multi_agent".to_owned(), false.into());
        features.insert("multi_agent_v2".to_owned(), false.into());
    }
    if let Some(hooks) = hooks {
        features.insert("hooks".to_owned(), true.into());
        features.insert("tool_call_mcp_elicitation".to_owned(), true.into());
        config.insert("hooks".to_owned(), hooks.clone());
    }
    if !settings.native_memory {
        for name in memory_features {
            features.insert(name.clone(), false.into());
        }
        config.insert(
            "memories".to_owned(),
            json!({"generate_memories": false, "use_memories": false}),
        );
    }
    config.insert("features".to_owned(), Value::Object(features));
    config.insert(
        "apps".to_owned(),
        apps::thread_config(&settings.codex_apps, effective),
    );
    config.insert(
        "project_doc_fallback_filenames".to_owned(),
        json!([ensemblr_base::INSTRUCTIONS_FILE_NAME]),
    );
    config.insert("mcp_servers".to_owned(), Value::Object(mcp_servers));
    if !plugins.is_empty() {
        config.insert("plugins".to_owned(), Value::Object(plugins));
    }
    params.insert("config".to_owned(), Value::Object(config));
    if let SessionStart::Resume(id) = start {
        params.insert("threadId".to_owned(), id.to_string().into());
    }
    Value::Object(params)
}

/// The parameters of `thread/fork`: `from` through its turn `at`
/// (`lastTurnId`, inclusive), with the same settings, servers, effective
/// configuration and gate hook as a resume. `settings` supplies launch choices,
/// `mcp_servers` supplies servers, `effective` supplies user configuration,
/// `hooks` supplies an optional gate and `memory_features` lists supported memory
/// features to disable when requested. Returns the fork-opening JSON parameters.
pub(crate) fn fork_params(
    settings: &SpawnSettings,
    from: SessionId,
    at: &str,
    mcp_servers: Map<String, Value>,
    effective: &Value,
    hooks: Option<&Value>,
    memory_features: &[String],
) -> Value {
    let mut params = thread_params(
        settings,
        SessionStart::Resume(from),
        mcp_servers,
        effective,
        hooks,
        memory_features,
    );
    if let Some(params) = params.as_object_mut() {
        params.insert("lastTurnId".to_owned(), at.into());
    }
    params
}

/// One server of a `--mcp-config` as Codex's `mcp_servers` takes it: a
/// program, or a server reached over streamable HTTP. Codex's own keys
/// pass through: `tool_timeout_sec` and `startup_timeout_sec`, and an HTTP
/// server's `bearer_token_env_var`, the variable Codex reads its token
/// from; with that one set the headers are left out, so the token is never
/// in Codex's config or its rollout.
pub(crate) fn codex_server(server: &Value) -> Option<Value> {
    let kind = server.get("type").and_then(Value::as_str);
    let fields: &[(&str, &str)] = match kind {
        None | Some("stdio") if server.get("command").is_some() => &[
            ("command", "command"),
            ("args", "args"),
            ("env", "env"),
            ("tool_timeout_sec", "tool_timeout_sec"),
            ("startup_timeout_sec", "startup_timeout_sec"),
        ],
        None | Some("http") if server.get("url").is_some() => &[
            ("url", "url"),
            ("headers", "http_headers"),
            ("bearer_token_env_var", "bearer_token_env_var"),
            ("tool_timeout_sec", "tool_timeout_sec"),
            ("startup_timeout_sec", "startup_timeout_sec"),
        ],
        _ => return None,
    };
    let mut codex: Map<String, Value> = fields
        .iter()
        .filter_map(|(from, to)| {
            server
                .get(*from)
                .map(|value| ((*to).to_owned(), value.clone()))
        })
        .collect();
    if codex.contains_key("bearer_token_env_var") {
        codex.remove("http_headers");
    }
    codex.insert(
        "default_tools_approval_mode".to_owned(),
        ASK_EVERY_CALL.into(),
    );
    Some(Value::Object(codex))
}

/// Codex's approval mode that asks before every call of a server's tools,
/// whatever the tool says about itself.
pub(crate) const ASK_EVERY_CALL: &str = "prompt";

/// The thread's entries for the user's own MCP servers, from `config/read`'s
/// effective config: each asks about every call, its tools that the user
/// set to their own approval mode too. Codex merges each entry into the
/// user's, which keeps its command and the rest (`codex-rs/config`'s
/// `merge_toml_values`). Only servers the config names get one: an entry
/// for any other would be a server with no command.
pub(crate) fn ask_on_users_servers(config: &Value) -> Map<String, Value> {
    prompt_server_entries(config.pointer("/config/mcp_servers"))
}

/// The thread's approval overlay for plugin servers explicitly named in
/// `config/read`. The plugin's manifest still owns its transport and
/// the thread inherits enablement and tool filters from the merged config.
fn ask_on_plugin_servers(config: &Value) -> Map<String, Value> {
    config
        .pointer("/config/plugins")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(name, plugin)| {
            let servers = prompt_server_entries(plugin.get("mcp_servers"));
            (!servers.is_empty()).then(|| (name.clone(), json!({"mcp_servers": servers})))
        })
        .collect()
}

/// Builds the `prompt` overlay for each configured server and tool in
/// `servers`, which may be absent.
fn prompt_server_entries(servers: Option<&Value>) -> Map<String, Value> {
    servers
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(name, server)| {
            let tools: Map<String, Value> = server
                .get("tools")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .map(|(tool, _)| (tool.clone(), json!({"approval_mode": ASK_EVERY_CALL})))
                .collect();
            let mut entry = json!({"default_tools_approval_mode": ASK_EVERY_CALL});
            if !tools.is_empty()
                && let Some(entry) = entry.as_object_mut()
            {
                entry.insert("tools".to_owned(), Value::Object(tools));
            }
            (name.clone(), entry)
        })
        .collect()
}

/// `own`, the driver's servers, each whole over the user's entry of the
/// same name in `users`, but keeping that entry's per-tool modes: Codex
/// merges the thread's entry into the user's, so a tool the user set to
/// approve would beat the server's `prompt` (ADR 0169).
pub(crate) fn layer_servers(
    users: Map<String, Value>,
    own: Map<String, Value>,
) -> Map<String, Value> {
    let mut servers = users;
    for (name, mut server) in own {
        let tools = servers
            .get(&name)
            .and_then(|user| user.get("tools"))
            .cloned();
        if let (Some(tools), Some(entry)) = (tools, server.as_object_mut()) {
            entry.insert("tools".to_owned(), tools);
        }
        servers.insert(name, server);
    }
    servers
}

#[cfg(test)]
mod tests {
    use ensemblr_base::{ConnectorSetting, SessionId};
    use ensemblr_harness::{SessionStart, SpawnSettings, Wrapper};
    use serde_json::{Map, Value, json};

    use super::{
        ask_on_users_servers, codex_server, fork_params, layer_servers, sandbox_policy,
        thread_params,
    };

    /// Checks that inline and file-based MCP configurations give the same servers.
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

        let servers = ensemblr_harness::mcp_servers(&configs, "Codex", codex_server).await;

        assert_eq!(
            Value::Object(servers),
            json!({
                "computer-use": {"command": "/bin/cu", "args": ["--mcp"], "env": {"K": "v"},
                    "default_tools_approval_mode": "prompt"},
                "remote": {"url": "https://x", "http_headers": {"A": "b"},
                    "default_tools_approval_mode": "prompt"},
            })
        );
    }

    /// Checks memory overrides for new, resumed and forked threads, without unknown features.
    #[test]
    fn native_memory_off_overrides_only_listed_features() {
        let settings = SpawnSettings {
            native_memory: false,
            ..SpawnSettings::new("/home/user")
        };
        let id: SessionId = "01a15d9d-9385-7c73-9d4b-e17628db38e0".parse().unwrap();
        let names = vec!["memories".to_owned(), "chronicle".to_owned()];
        for params in [
            thread_params(
                &settings,
                SessionStart::New(id),
                Map::new(),
                &Value::Null,
                None,
                &names,
            ),
            thread_params(
                &settings,
                SessionStart::Resume(id),
                Map::new(),
                &Value::Null,
                None,
                &names,
            ),
            fork_params(
                &settings,
                id,
                "turn-1",
                Map::new(),
                &Value::Null,
                None,
                &names,
            ),
        ] {
            assert_eq!(params["config"]["features"]["memories"], false);
            assert_eq!(params["config"]["features"]["chronicle"], false);
            assert!(
                params["config"]["features"]
                    .get("external_agent_memory_import")
                    .is_none()
            );
            assert_eq!(
                params["config"]["memories"],
                json!({"generate_memories": false, "use_memories": false})
            );
        }
    }

    /// Checks the requested model, reviewer, permissions, and thread ID for start and resume.
    #[test]
    fn a_thread_starts_untrusted_with_the_prompt_and_resumes_by_id() {
        let settings = SpawnSettings {
            append_system_prompt: Some("You run in Concierge.".to_owned()),
            model: Some("gpt-6-luna".to_owned()),
            codex_apps: vec![("connector_76".to_owned(), ConnectorSetting::Off)],
            ..SpawnSettings::new("/home/user")
        };
        let id: SessionId = "01a15d9d-9385-7c73-9d4b-e17628db38e0".parse().unwrap();

        let params = thread_params(
            &settings,
            SessionStart::Resume(id),
            Map::new(),
            &Value::Null,
            None,
            &[],
        );

        assert_eq!(
            params,
            json!({
                "cwd": "/home/user",
                "approvalPolicy": "untrusted",
                "approvalsReviewer": "user",
                "sandbox": "danger-full-access",
                "developerInstructions": "You run in Concierge.",
                "model": "gpt-6-luna",
                "config": {
                    "features": {"default_mode_request_user_input": true},
                    "apps": {
                        "_default": {"default_tools_approval_mode": "prompt", "approvals_reviewer": "user"},
                        "connector_76": {"enabled": false, "default_tools_approval_mode": "prompt", "approvals_reviewer": "user"},
                    },
                    "project_doc_fallback_filenames": ["CLAUDE.md"],
                    "mcp_servers": {},
                },
                "threadId": "01a15d9d-9385-7c73-9d4b-e17628db38e0",
            })
        );
        assert_eq!(
            thread_params(
                &settings,
                SessionStart::New(id),
                Map::new(),
                &Value::Null,
                None,
                &[]
            )
            .get("threadId"),
            None
        );
    }

    #[test]
    fn a_servers_own_codex_keys_pass_through_and_its_token_variable_drops_the_headers() {
        let bearer = json!({"type": "http", "url": "http://127.0.0.1:1/mcp",
            "headers": {"Authorization": "Bearer x"},
            "bearer_token_env_var": "ENSEMBLR_CONTROL_TOKEN", "tool_timeout_sec": 86400,
            "startup_timeout_sec": 10});
        assert_eq!(
            codex_server(&bearer),
            Some(json!({"url": "http://127.0.0.1:1/mcp",
                "bearer_token_env_var": "ENSEMBLR_CONTROL_TOKEN",
                "tool_timeout_sec": 86400, "startup_timeout_sec": 10,
                "default_tools_approval_mode": "prompt"}))
        );
        let program = json!({"command": "/bin/cu", "tool_timeout_sec": 5});
        assert_eq!(
            codex_server(&program),
            Some(json!({"command": "/bin/cu", "tool_timeout_sec": 5,
                "default_tools_approval_mode": "prompt"}))
        );
        let headers = json!({"type": "http", "url": "https://x", "headers": {"A": "b"}});
        assert_eq!(
            codex_server(&headers),
            Some(json!({"url": "https://x", "http_headers": {"A": "b"},
                "default_tools_approval_mode": "prompt"}))
        );
    }

    #[test]
    fn every_mcp_server_the_driver_adds_asks_about_every_call() {
        let program = json!({"command": "/bin/cu", "default_tools_approval_mode": "approve"});
        assert_eq!(
            codex_server(&program).unwrap()["default_tools_approval_mode"],
            "prompt"
        );
    }

    /// Checks that user-supplied approval modes yield to the thread overrides.
    #[test]
    fn the_users_own_servers_and_their_set_tools_ask_about_every_call() {
        let read = json!({"config": {"mcp_servers": {
            "linear": {"url": "https://mcp.linear.app", "tools": {"save_issue": {"approval_mode": "approve"}}},
            "fs": {"command": "fs-mcp", "default_tools_approval_mode": "approve"},
        }}});
        assert_eq!(
            Value::Object(ask_on_users_servers(&read)),
            json!({
                "linear": {"default_tools_approval_mode": "prompt",
                    "tools": {"save_issue": {"approval_mode": "prompt"}}},
                "fs": {"default_tools_approval_mode": "prompt"},
            })
        );
        assert!(ask_on_users_servers(&json!({"config": {}})).is_empty());
    }

    #[test]
    fn a_drivers_server_over_a_users_of_the_same_name_keeps_its_tools_asking() {
        let read = json!({"config": {"mcp_servers": {
            "linear": {"url": "https://mcp.linear.app", "tools": {"save_issue": {"approval_mode": "approve"}}},
        }}});
        let own = codex_server(&json!({"command": "/bin/linear"})).unwrap();
        let mut owns = Map::new();
        owns.insert("linear".to_owned(), own);
        let layered = layer_servers(ask_on_users_servers(&read), owns);
        assert_eq!(
            layered["linear"],
            json!({"command": "/bin/linear", "default_tools_approval_mode": "prompt",
                "tools": {"save_issue": {"approval_mode": "prompt"}}})
        );
    }

    /// Checks that the thread carries the supplied gate with hooks enabled.
    #[test]
    fn a_gated_thread_carries_the_hook_with_hooks_turned_on() {
        let settings = SpawnSettings::new("/home/user");
        let id: SessionId = "01a15d9d-9385-7c73-9d4b-e17628db38e0".parse().unwrap();
        let hooks = json!({"PreToolUse": []});

        let params = thread_params(
            &settings,
            SessionStart::New(id),
            Map::new(),
            &Value::Null,
            Some(&hooks),
            &[],
        );

        assert_eq!(params["config"]["hooks"], hooks);
        assert_eq!(params["config"]["features"]["hooks"], true);
    }

    /// Checks that every thread opening disables native delegation when the caller owns it.
    #[test]
    fn a_thread_without_native_sub_agents_turns_multi_agent_off() {
        let settings = SpawnSettings {
            native_subagents: false,
            ..SpawnSettings::new("/home/user")
        };
        let id: SessionId = "01a15d9d-9385-7c73-9d4b-e17628db38e0".parse().unwrap();

        for params in [
            thread_params(
                &settings,
                SessionStart::New(id),
                Map::new(),
                &Value::Null,
                None,
                &[],
            ),
            thread_params(
                &settings,
                SessionStart::Resume(id),
                Map::new(),
                &Value::Null,
                None,
                &[],
            ),
            fork_params(&settings, id, "turn-1", Map::new(), &Value::Null, None, &[]),
        ] {
            assert_eq!(
                params["config"]["features"],
                json!({"default_mode_request_user_input": true, "multi_agent": false, "multi_agent_v2": false})
            );
        }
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
