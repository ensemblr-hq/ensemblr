//! How a Pi Task's tool calls name the Connector they reach (ADR 0089). Pi
//! names an MCP server's tools differently from Claude Code, and its
//! resource tools name the server in an argument instead of in their own
//! name.

use serde_json::Value;

/// Pi's tools that read the resources of MCP servers: the server is their
/// `server` argument.
const RESOURCE_TOOLS: [&str; 3] = [
    "list_mcp_resources",
    "list_mcp_resource_templates",
    "read_mcp_resource",
];

/// How much of a tool's name Pi always keeps: it cuts a name over 64
/// characters to its first 55, `_` and a hash.
const KEPT: usize = 55;

/// The prefix Pi gives the tools of the MCP server called `server`, as far
/// as it always keeps it: `mcp__brave_search__` for `brave-search`.
///
/// Pi replaces every character of `mcp__<server>__<tool>` that isn't an
/// ASCII letter, a digit or `_` with `_`, one per UTF-16 code unit. Claude
/// Code keeps `-` and collapses runs of `_` for claude.ai connectors, so
/// the two prefixes of a name can differ.
pub(super) fn tool_prefix(server: &str) -> String {
    let mut prefix = String::new();
    for character in format!("mcp__{server}__").chars() {
        if character.is_ascii_alphanumeric() || character == '_' {
            prefix.push(character);
        } else {
            prefix.extend(std::iter::repeat_n('_', character.len_utf16()));
        }
    }
    prefix.truncate(KEPT);
    prefix
}

/// Whether `tool` reads MCP resources, so that the call's `server`
/// argument, not the tool's name, says which Connector it reaches.
pub(super) fn is_resource_tool(tool: &str) -> bool {
    RESOURCE_TOOLS.contains(&tool)
}

/// The server a resource tool's `input` names, as Pi reads it: trimmed, and
/// `None` when there is none. A call that names none reaches every server.
pub(crate) fn named_server(input: &Value) -> Option<&str> {
    let server = input.get("server")?.as_str()?;
    // JavaScript's `trim` also strips the byte order mark.
    let server = server.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    (!server.is_empty()).then_some(server)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{is_resource_tool, named_server, tool_prefix};

    #[test]
    fn pi_replaces_everything_but_letters_digits_and_underscores() {
        assert_eq!(tool_prefix("brave-search"), "mcp__brave_search__");
        assert_eq!(
            tool_prefix("plugin:hm:mailspring"),
            "mcp__plugin_hm_mailspring__"
        );
        assert_eq!(tool_prefix("mail📬"), "mcp__mail____");
        assert_eq!(
            tool_prefix("claude.ai  Slack (work) "),
            "mcp__claude_ai__Slack__work____"
        );
    }

    #[test]
    fn a_prefix_stops_where_pi_may_cut_the_name() {
        let prefix = tool_prefix(&"a-".repeat(40));

        assert_eq!(prefix.len(), 55);
        assert!(prefix.starts_with("mcp__a_a_"));
    }

    #[test]
    fn pi_reads_the_server_argument_trimmed() {
        assert_eq!(
            named_server(&json!({"server": " brave-search\n"})),
            Some("brave-search")
        );
        assert_eq!(
            named_server(&json!({"server": "\u{feff}brave"})),
            Some("brave")
        );
        assert_eq!(named_server(&json!({"server": "  "})), None);
        assert_eq!(named_server(&json!({"server": 5})), None);
        assert_eq!(named_server(&json!({})), None);
    }

    #[test]
    fn only_the_three_resource_tools_name_their_server_in_an_argument() {
        assert!(is_resource_tool("read_mcp_resource"));
        assert!(is_resource_tool("list_mcp_resources"));
        assert!(is_resource_tool("list_mcp_resource_templates"));
        assert!(!is_resource_tool("mcp__brave__read_mcp_resource"));
    }
}
