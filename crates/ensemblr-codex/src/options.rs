//! What Codex offers and reports, as Claude Code's shapes: its models from
//! `model/list`, and its MCP servers from `mcpServerStatus/list`.

use concierge_core::ThinkingLevel;
use concierge_harness::{
    McpServerConfig, McpServerState, McpServerStatus, McpTool, ModelOption, SessionOptions,
};
use serde_json::{Map, Value};

use crate::apps;

/// Where [`ModelOption::thinking_levels`] reads a model's levels.
const EFFORT_LEVELS_KEY: &str = "supportedEffortLevels";

/// The models in `model/list`'s answer that aren't hidden, and which of
/// them is Codex's default. Their efforts are the ones Concierge has a
/// [`ThinkingLevel`] for; `ultra`, `minimal` and `none` are left out.
/// Codex has no slash commands to list.
///
/// shortcut: only the first page is read; follow `nextCursor` if Codex
/// ever lists more models than fit one.
pub(crate) fn models(answer: &Value) -> (SessionOptions, Option<String>) {
    let listed = answer
        .get("data")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut default = None;
    let mut models = Vec::new();
    for model in listed {
        let Some(id) = model.get("id").and_then(Value::as_str) else {
            continue;
        };
        if model.get("hidden").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if model.get("isDefault").and_then(Value::as_bool) == Some(true) {
            default = Some(id.to_owned());
        }
        let levels: Vec<Value> = model
            .get("supportedReasoningEfforts")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|effort| effort.get("reasoningEffort").and_then(Value::as_str))
            .filter(|word| ThinkingLevel::from_word(word).is_some())
            .map(Value::from)
            .collect();
        let mut extra = Map::new();
        extra.insert(EFFORT_LEVELS_KEY.to_owned(), Value::Array(levels));
        for field in ["defaultReasoningEffort", "isDefault"] {
            if let Some(value) = model.get(field) {
                extra.insert(field.to_owned(), value.clone());
            }
        }
        models.push(ModelOption {
            value: id.to_owned(),
            display_name: text(model, "displayName").unwrap_or_else(|| id.to_owned()),
            description: text(model, "description").unwrap_or_default(),
            extra,
        });
    }
    let options = SessionOptions {
        models,
        commands: Vec::new(),
    };
    (options, default)
}

/// The servers in `mcpServerStatus/list`'s answer, in its order, with
/// Codex's `codex_apps` as one server per app of the user's account
/// ([`apps::split`]). Codex says how each is reached only as an HTTP
/// origin.
pub(crate) fn mcp_status(answer: &Value) -> Vec<McpServerStatus> {
    answer
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .flat_map(|server| {
            let Some(name) = text(server, "name") else {
                return Vec::new();
            };
            let status = McpServerStatus {
                name,
                state: state(server.get("runtimeStatus").and_then(Value::as_str)),
                error: text(server, "toolsError"),
                error_code: None,
                scope: None,
                source: None,
                config: match text(server, "httpOrigin") {
                    Some(url) => McpServerConfig::Http { url },
                    None => McpServerConfig::Other { kind: None },
                },
                tools: tools(server.get("tools")),
            };
            if status.name == apps::SERVER {
                apps::split(server, status)
            } else {
                vec![status]
            }
        })
        .collect()
}

fn state(status: Option<&str>) -> McpServerState {
    match status {
        Some("connected") => McpServerState::Connected,
        Some("failed" | "cancelled") => McpServerState::Failed,
        Some("authenticationRequired") => McpServerState::NeedsAuth,
        Some("starting" | "notStarted") | None => McpServerState::Pending,
        Some("disabled") => McpServerState::Disabled,
        Some(other) => McpServerState::Other(other.to_owned()),
    }
}

/// The tools of a server, which Codex keys by name.
fn tools(tools: Option<&Value>) -> Vec<McpTool> {
    tools
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(key, value)| tool(key, value))
        .collect()
}

/// The tool Codex keys `key`.
pub(crate) fn tool(key: &str, tool: &Value) -> McpTool {
    let flag = |name: &str| {
        tool.pointer(&format!("/annotations/{name}"))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    McpTool {
        name: text(tool, "name").unwrap_or_else(|| key.to_owned()),
        description: text(tool, "description"),
        read_only: flag("readOnlyHint"),
        destructive: flag("destructiveHint"),
    }
}

fn text(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use concierge_core::ThinkingLevel;
    use concierge_harness::{McpServerConfig, McpServerState};
    use serde_json::json;

    use super::{mcp_status, models};

    #[test]
    fn models_offer_the_thinking_levels_concierge_knows() {
        let answer = json!({"data": [
            {"id": "gpt-6.1-sol", "displayName": "GPT-6.1-Sol", "description": "Workhorse.",
             "isDefault": true, "hidden": false, "defaultReasoningEffort": "low",
             "supportedReasoningEfforts": [{"reasoningEffort": "low"}, {"reasoningEffort": "max"},
                                           {"reasoningEffort": "ultra"}]},
            {"id": "secret", "hidden": true},
            {"id": "gpt-6-luna", "supportedReasoningEfforts": [{"reasoningEffort": "minimal"}]},
        ], "nextCursor": null});

        let (options, default) = models(&answer);

        assert_eq!(default.as_deref(), Some("gpt-6.1-sol"));
        let values: Vec<&str> = options.models.iter().map(|m| m.value.as_str()).collect();
        assert_eq!(values, ["gpt-6.1-sol", "gpt-6-luna"]);
        assert_eq!(options.models[0].display_name, "GPT-6.1-Sol");
        assert_eq!(
            options.models[0].thinking_levels(),
            Some(vec![ThinkingLevel::Low, ThinkingLevel::Max])
        );
        assert_eq!(options.models[1].thinking_levels(), Some(Vec::new()));
        assert_eq!(options.commands, []);
    }

    #[test]
    fn mcp_servers_report_their_state_and_tools() {
        let answer = json!({"data": [
            {"name": "echo", "runtimeStatus": "connected", "httpOrigin": null,
             "tools": {"echo": {"name": "echo", "description": "Echo text back",
                                "annotations": {"readOnlyHint": true}}}},
            {"name": "broken", "runtimeStatus": "failed", "toolsError": "exited"},
            {"name": "remote", "runtimeStatus": "authenticationRequired",
             "httpOrigin": "https://mcp.example.com"},
        ]});

        let servers = mcp_status(&answer);

        assert_eq!(servers.len(), 3);
        assert_eq!(servers[0].state, McpServerState::Connected);
        assert_eq!(servers[0].tools[0].name, "echo");
        assert!(servers[0].tools[0].read_only);
        assert_eq!(servers[1].state, McpServerState::Failed);
        assert_eq!(servers[1].error.as_deref(), Some("exited"));
        assert_eq!(servers[2].state, McpServerState::NeedsAuth);
        assert_eq!(
            servers[2].config,
            McpServerConfig::Http {
                url: "https://mcp.example.com".to_owned()
            }
        );
    }
}
