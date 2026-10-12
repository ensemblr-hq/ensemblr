//! What Claude Code says about the MCP servers it loaded: the answer to
//! the `mcp_status` control request, and the prefix it gives each server's
//! tools.
//!
//! Shapes were checked against Claude Code 2.1.296 in a live session. The
//! answer is read leniently: a status or a transport this crate doesn't
//! know is kept as [`McpServerState::Other`] or [`McpServerConfig::Other`],
//! and a missing field takes its default. A server's `headers` are never
//! read, because they hold the bearer tokens it signs in with.

use serde_json::{Map, Value};

/// One MCP server, as Claude Code reports it in its answer to
/// `mcp_status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerStatus {
    /// Its name, as Claude Code has it: `plugin:hm:mailspring`,
    /// `claude.ai Slack`, `linear`.
    pub name: String,
    /// Whether it connected.
    pub state: McpServerState,
    /// Why it didn't, in Claude Code's words.
    pub error: Option<String>,
    /// Claude Code's code for why it didn't, when it has one:
    /// `APPROVAL_REQUIRED` for a project's server the user hasn't approved,
    /// `POLICY_BLOCKED` for one a managed policy blocks, and others. New
    /// codes come with new Claude Code versions.
    pub error_code: Option<String>,
    /// The scope its definition comes from: `user`, `project`, `local`,
    /// `dynamic`, `claudeai`, `managed`, `enterprise`.
    pub scope: Option<String>,
    /// Where its definition comes from: `plugin`, `user`, `project`,
    /// `local`, `dynamic` (`--mcp-config`), `claudeai`, `sdk`.
    pub source: Option<String>,
    /// How Claude Code reaches it.
    pub config: McpServerConfig,
    /// The tools it offered, in its order. Empty when it didn't connect.
    pub tools: Vec<McpTool>,
}

/// Whether an MCP server connected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServerState {
    /// It connected and offered its tools.
    Connected,
    /// It didn't start or didn't answer.
    Failed,
    /// It needs the user to sign in first.
    NeedsAuth,
    /// It is still starting.
    Pending,
    /// The user turned it off in Claude Code.
    Disabled,
    /// A status this crate doesn't know, as Claude Code words it.
    Other(String),
}

impl McpServerState {
    fn from_word(word: &str) -> Self {
        match word {
            "connected" => Self::Connected,
            "failed" => Self::Failed,
            "needs-auth" => Self::NeedsAuth,
            "pending" => Self::Pending,
            "disabled" => Self::Disabled,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// How Claude Code reaches an MCP server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpServerConfig {
    /// A program it starts and talks to over standard input and output.
    Stdio {
        /// The program.
        command: String,
        /// Its arguments.
        args: Vec<String>,
        /// The environment the configuration gives it, in name order.
        env: Vec<(String, String)>,
    },
    /// A server it reaches over streamable HTTP.
    Http {
        /// Its URL.
        url: String,
    },
    /// A server it reaches over server-sent events.
    Sse {
        /// Its URL.
        url: String,
    },
    /// A server it reaches over a WebSocket.
    WebSocket {
        /// Its URL.
        url: String,
    },
    /// A connector claude.ai provides, reached through Anthropic's API.
    ClaudeAiProxy {
        /// The URL claude.ai reaches it at, when Claude Code says.
        url: Option<String>,
    },
    /// A transport this crate doesn't know, or no configuration at all.
    Other {
        /// The transport, as Claude Code names it, if it names one.
        kind: Option<String>,
    },
}

impl McpServerConfig {
    fn from_value(config: Option<&Value>) -> Self {
        let Some(config) = config.and_then(Value::as_object) else {
            return Self::Other { kind: None };
        };
        let kind = config.get("type").and_then(Value::as_str);
        let url = text(config, "url");
        match (kind, url) {
            // Claude Code leaves `type` out of a stdio server it read
            // from a file that leaves it out.
            (Some("stdio") | None, _) if config.contains_key("command") => Self::Stdio {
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
            (Some("http"), Some(url)) => Self::Http { url },
            (Some("sse" | "sse-ide"), Some(url)) => Self::Sse { url },
            (Some("ws" | "ws-ide"), Some(url)) => Self::WebSocket { url },
            (Some("claudeai-proxy"), url) => Self::ClaudeAiProxy { url },
            (kind, _) => Self::Other {
                kind: kind.map(str::to_owned),
            },
        }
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

/// A tool an MCP server offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpTool {
    /// Its name, without Claude Code's `mcp__<server>__` prefix.
    pub name: String,
    /// What it does, in the server's words.
    pub description: Option<String>,
    /// Whether the server says it only reads.
    pub read_only: bool,
    /// Whether the server says it may destroy something.
    pub destructive: bool,
}

impl McpTool {
    fn from_value(tool: &Value) -> Option<Self> {
        let tool = tool.as_object()?;
        let annotations = tool.get("annotations").and_then(Value::as_object);
        let flag = |name: &str| {
            annotations
                .and_then(|annotations| annotations.get(name))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        Some(Self {
            name: text(tool, "name")?,
            description: text(tool, "description"),
            read_only: flag("readOnly"),
            destructive: flag("destructive"),
        })
    }
}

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
        state: McpServerState::from_word(
            fields
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        ),
        error: text(fields, "error"),
        error_code: text(fields, "errorCode"),
        scope: text(fields, "scope"),
        source: text(fields, "source"),
        config: McpServerConfig::from_value(fields.get("config")),
        tools: fields
            .get("tools")
            .and_then(Value::as_array)
            .map(|tools| tools.iter().filter_map(McpTool::from_value).collect())
            .unwrap_or_default(),
    })
}

fn text(fields: &Map<String, Value>, key: &str) -> Option<String> {
    fields.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// The prefix Claude Code gives the tools of the MCP server called
/// `server`: `mcp__plugin_hm_mailspring__` for `plugin:hm:mailspring`.
///
/// Claude Code replaces every character that isn't an ASCII letter, a
/// digit, `_` or `-` with `_`. For a connector claude.ai provides it then
/// also collapses each run of `_` into one and trims them from both ends,
/// so `claude.ai Google Calendar` becomes `claude_ai_Google_Calendar`. A
/// permission rule of the prefix without its trailing `__` matches every
/// tool the server offers.
///
/// Claude Code's replace works on JavaScript's UTF-16 code units, so a
/// character outside the Basic Multilingual Plane, such as an emoji,
/// becomes two `_`.
#[must_use]
pub fn mcp_tool_prefix(server: &str) -> String {
    let mut normalized = String::with_capacity(server.len());
    for character in server.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '_' | '-') {
            normalized.push(character);
        } else {
            normalized.extend(std::iter::repeat_n('_', character.len_utf16()));
        }
    }
    if !server.starts_with("claude.ai ") {
        return format!("mcp__{normalized}__");
    }
    let mut collapsed = String::with_capacity(normalized.len());
    for character in normalized.chars() {
        if !(character == '_' && collapsed.ends_with('_')) {
            collapsed.push(character);
        }
    }
    format!("mcp__{}__", collapsed.trim_matches('_'))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{McpServerConfig, McpServerState, McpTool, mcp_tool_prefix, servers};

    #[test]
    fn a_tools_prefix_replaces_what_claude_code_replaces() {
        assert_eq!(
            mcp_tool_prefix("plugin:hm:mailspring"),
            "mcp__plugin_hm_mailspring__"
        );
        assert_eq!(mcp_tool_prefix("linear-app_2"), "mcp__linear-app_2__");
        assert_eq!(mcp_tool_prefix("a  b"), "mcp__a__b__");
    }

    #[test]
    fn a_character_outside_the_basic_plane_becomes_two_underscores() {
        assert_eq!(mcp_tool_prefix("mail📬box"), "mcp__mail__box__");
        assert_eq!(mcp_tool_prefix("café"), "mcp__caf___");
        assert_eq!(
            mcp_tool_prefix("claude.ai 📬 Mail"),
            "mcp__claude_ai_Mail__"
        );
    }

    #[test]
    fn a_claude_ai_prefix_collapses_and_trims_underscores() {
        assert_eq!(
            mcp_tool_prefix("claude.ai Google Calendar"),
            "mcp__claude_ai_Google_Calendar__"
        );
        assert_eq!(
            mcp_tool_prefix("claude.ai  Slack (work) "),
            "mcp__claude_ai_Slack_work__"
        );
    }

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
