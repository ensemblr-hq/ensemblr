//! Reading Claude Code's answer to the `mcp_status` control request.
//!
//! Shapes were checked against Claude Code 2.1.296 in a live session. The
//! answer is read leniently: a status or a transport this crate doesn't
//! know is kept as [`McpServerState::Other`] or [`McpServerConfig::Other`],
//! and a missing field takes its default. A server's `headers` are never
//! read, because they hold the bearer tokens it signs in with.

use concierge_harness::{McpServerConfig, McpServerState, McpServerStatus, McpTool};
use serde_json::{Map, Value};

/// The servers in the payload of a successful `mcp_status` answer,
/// `{"mcpServers": [...]}`, in Claude Code's order. An entry without a name
/// is left out.
pub(crate) fn servers(payload: &Value) -> Vec<McpServerStatus> {
    payload
        .get("mcpServers")
        .and_then(Value::as_array)
        .map(|servers| servers.iter().filter_map(server).collect())
        .unwrap_or_default()
}

fn server(server: &Value) -> Option<McpServerStatus> {
    let fields = server.as_object()?;
    Some(McpServerStatus {
        name: text(fields, "name")?,
        state: state(
            fields
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ),
        error: text(fields, "error"),
        error_code: text(fields, "errorCode"),
        scope: text(fields, "scope"),
        source: text(fields, "source"),
        config: config(fields.get("config")),
        tools: fields
            .get("tools")
            .and_then(Value::as_array)
            .map(|tools| tools.iter().filter_map(tool).collect())
            .unwrap_or_default(),
    })
}

fn state(word: &str) -> McpServerState {
    match word {
        "connected" => McpServerState::Connected,
        "failed" => McpServerState::Failed,
        "needs-auth" => McpServerState::NeedsAuth,
        "pending" => McpServerState::Pending,
        "disabled" => McpServerState::Disabled,
        other => McpServerState::Other(other.to_owned()),
    }
}

fn config(config: Option<&Value>) -> McpServerConfig {
    let Some(config) = config.and_then(Value::as_object) else {
        return McpServerConfig::Other { kind: None };
    };
    let kind = config.get("type").and_then(Value::as_str);
    let url = text(config, "url");
    match (kind, url) {
        // Claude Code leaves `type` out of a stdio server it read
        // from a file that leaves it out.
        (Some("stdio") | None, _) if config.contains_key("command") => McpServerConfig::Stdio {
            command: text(config, "command").unwrap_or_default(),
            args: config
                .get("args")
                .and_then(Value::as_array)
                .map(|args| {
                    args.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            env: environment(config),
        },
        (Some("http"), Some(url)) => McpServerConfig::Http { url },
        (Some("sse" | "sse-ide"), Some(url)) => McpServerConfig::Sse { url },
        (Some("ws" | "ws-ide"), Some(url)) => McpServerConfig::WebSocket { url },
        (Some("claudeai-proxy"), url) => McpServerConfig::ClaudeAiProxy { url },
        (kind, _) => McpServerConfig::Other {
            kind: kind.map(str::to_owned),
        },
    }
}

/// The environment a stdio server's configuration gives it, in name
/// order, whatever order the answer lists it in.
fn environment(config: &Map<String, Value>) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = config
        .get("env")
        .and_then(Value::as_object)
        .map(|env| {
            env.iter()
                .filter_map(|(name, value)| {
                    value.as_str().map(|value| (name.clone(), value.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default();
    env.sort();
    env
}

fn tool(tool: &Value) -> Option<McpTool> {
    let tool = tool.as_object()?;
    let annotations = tool.get("annotations").and_then(Value::as_object);
    let flag = |name: &str| {
        annotations
            .and_then(|annotations| annotations.get(name))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    };
    Some(McpTool {
        name: text(tool, "name")?,
        description: text(tool, "description"),
        read_only: flag("readOnly"),
        destructive: flag("destructive"),
    })
}

fn text(fields: &Map<String, Value>, key: &str) -> Option<String> {
    fields.get(key).and_then(Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use concierge_harness::{McpServerConfig, McpServerState, McpTool};
    use serde_json::json;

    use super::servers;

    #[test]
    fn a_status_answer_reads_every_transport_and_never_the_headers() {
        let payload = json!({"mcpServers": [
            {"name": "plugin:context-mode:context-mode", "status": "connected", "scope": "dynamic",
             "source": "plugin", "config": {"type": "stdio", "command": "node",
             "args": ["/home/u/start.mjs"], "env": {"B": "2", "A": "1"}},
             "tools": [{"name": "ctx_execute", "description": "Runs code",
                        "annotations": {"readOnly": false, "destructive": true}},
                       {"name": "ctx_search", "annotations": {"readOnly": true}}]},
            {"name": "plugin:hm:mailspring", "status": "needs-auth",
             "config": {"type": "http", "url": "http://127.0.0.1:2587/mcp",
                        "headers": {"Authorization": "Bearer secret"}}},
            {"name": "plugin:hm:n8n-mcp", "status": "failed", "error": "502",
             "errorCode": "APPROVAL_REQUIRED",
             "config": {"type": "sse", "url": "https://n8n.example.com/sse"}},
            {"name": "claude.ai Slack", "status": "connected", "scope": "claudeai",
             "source": "claudeai",
             "config": {"type": "claudeai-proxy", "url": "https://mcp.slack.com/mcp", "id": "x"}},
            {"name": "plugin:hm:playwright", "status": "pending", "source": "dynamic", "config": {}},
            {"name": "odd", "status": "sleeping", "config": {"type": "carrier-pigeon"}},
            {"status": "connected"}
        ]});
        let servers = servers(&payload);
        assert_eq!(servers.len(), 6);
        assert_eq!(servers[0].state, McpServerState::Connected);
        assert_eq!(servers[0].source.as_deref(), Some("plugin"));
        assert_eq!(
            servers[0].config,
            McpServerConfig::Stdio {
                command: "node".to_owned(),
                args: vec!["/home/u/start.mjs".to_owned()],
                env: vec![
                    ("A".to_owned(), "1".to_owned()),
                    ("B".to_owned(), "2".to_owned())
                ],
            }
        );
        assert_eq!(
            servers[0].tools[0],
            McpTool {
                name: "ctx_execute".to_owned(),
                description: Some("Runs code".to_owned()),
                read_only: false,
                destructive: true,
            }
        );
        assert!(servers[0].tools[1].read_only);
        assert_eq!(servers[1].state, McpServerState::NeedsAuth);
        assert_eq!(
            servers[1].config,
            McpServerConfig::Http {
                url: "http://127.0.0.1:2587/mcp".to_owned()
            }
        );
        assert!(!format!("{:?}", servers[1]).contains("secret"));
        assert_eq!(servers[2].error.as_deref(), Some("502"));
        assert_eq!(servers[2].error_code.as_deref(), Some("APPROVAL_REQUIRED"));
        assert_eq!(servers[1].error_code, None);
        assert!(matches!(servers[2].config, McpServerConfig::Sse { .. }));
        assert_eq!(
            servers[3].config,
            McpServerConfig::ClaudeAiProxy {
                url: Some("https://mcp.slack.com/mcp".to_owned())
            }
        );
        assert_eq!(servers[4].config, McpServerConfig::Other { kind: None });
        assert_eq!(
            servers[5].state,
            McpServerState::Other("sleeping".to_owned())
        );
        assert_eq!(
            servers[5].config,
            McpServerConfig::Other {
                kind: Some("carrier-pigeon".to_owned())
            }
        );
    }

    #[test]
    fn an_answer_without_servers_reads_as_none() {
        assert_eq!(servers(&json!({})), Vec::new());
        assert_eq!(servers(&json!({"mcpServers": "no"})), Vec::new());
    }
}
