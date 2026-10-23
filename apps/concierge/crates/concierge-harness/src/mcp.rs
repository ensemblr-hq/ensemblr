//! What a Harness says about the MCP servers it loaded, and the prefix
//! Claude Code gives each server's tools.
//!
//! Shapes were checked against Claude Code 2.1.296 in a live session. A
//! status or a transport a Harness's crate doesn't know is kept as
//! [`McpServerState::Other`] or [`McpServerConfig::Other`]. A server's
//! `headers` are never read, because they hold the bearer tokens it signs
//! in with.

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
    /// An app of the user's Codex account, which Codex reaches through its
    /// own `codex_apps` server (ADR 0096). With no `ids`, Codex couldn't
    /// list its apps: any of the account's apps may still be there.
    CodexApp {
        /// The ids Codex knows the app by, one for each app of its name.
        ids: Vec<String>,
        /// What the name a Codex session gives a call to one of its tools
        /// starts with: `mcp__codex_apps__github.`.
        tool_prefixes: Vec<String>,
    },
    /// A transport this crate doesn't know, or no configuration at all.
    Other {
        /// The transport, as Claude Code names it, if it names one.
        kind: Option<String>,
    },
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

/// The MCP servers of `configs`, each Claude Code's `--mcp-config`: the
/// JSON `{"mcpServers": {...}}` itself, or the path of a file holding it.
/// `convert` turns each server into `harness`'s own shape, or `None` when
/// it can't take it. One it can't take, or a file that can't be read, is
/// left out with a warning.
pub async fn mcp_servers(
    configs: &[String],
    harness: &str,
    convert: impl Fn(&Value) -> Option<Value>,
) -> Map<String, Value> {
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
            if let Some(server) = convert(server) {
                servers.insert(name.clone(), server);
            } else {
                tracing::warn!(
                    name,
                    "{harness} can't reach this MCP server; leaving it out"
                );
            }
        }
    }
    servers
}

#[cfg(test)]
mod tests {
    use super::mcp_tool_prefix;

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
}
