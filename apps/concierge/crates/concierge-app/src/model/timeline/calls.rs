//! How a tool call reads in the timeline: its name as a person reads it,
//! and whether it waits for the user's approval.

use concierge_client::PermissionPrompt;

use super::ToolCall;

impl ToolCall {
    /// The tool's name as the row shows it. An MCP tool, which Claude Code
    /// names `mcp__<server>__<tool>`, reads as its own name in words and the
    /// server it comes from: `create issue · github`.
    pub(crate) fn label(&self) -> String {
        let Some((server, tool)) = self
            .tool
            .strip_prefix("mcp__")
            .and_then(|rest| rest.split_once("__"))
        else {
            return self.tool.clone();
        };
        let words = |name: &str| name.replace(['_', '-'], " ");
        format!("{} · {}", words(tool), words(server))
    }

    /// Whether the call hasn't run yet because one of `prompts` asks the
    /// user to allow it: the same tool, on the same file, command or query.
    pub(crate) fn awaits_approval(&self, prompts: &[PermissionPrompt]) -> bool {
        self.result.is_none()
            && prompts.iter().any(|prompt| {
                let asked = Self {
                    call: String::new(),
                    tool: prompt.tool.clone(),
                    input: prompt.input.clone(),
                    result: None,
                };
                asked.tool == self.tool && asked.summary() == self.summary()
            })
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::AskReason;

    use super::*;

    fn call(tool: &str, input: &str) -> ToolCall {
        ToolCall {
            call: "c1".to_owned(),
            tool: tool.to_owned(),
            input: input.to_owned(),
            result: None,
        }
    }

    fn prompt(tool: &str, input: &str) -> PermissionPrompt {
        PermissionPrompt {
            request: "p1".to_owned(),
            tool: tool.to_owned(),
            display_name: None,
            description: None,
            input: input.to_owned(),
            reason: None,
            blocked_path: None,
            why: AskReason::ApprovalMode,
            trigger: None,
            allow_for_task: None,
        }
    }

    #[test]
    fn an_mcp_tool_reads_as_its_name_and_server() {
        let call = call("mcp__github__create_issue", "{}");
        assert_eq!(call.label(), "create issue · github");
    }

    #[test]
    fn a_built_in_tool_keeps_its_name() {
        assert_eq!(call("Bash", "{}").label(), "Bash");
        assert_eq!(call("mcp__oddly_named", "{}").label(), "mcp__oddly_named");
    }

    #[test]
    fn a_call_waits_for_the_prompt_that_asks_about_it() {
        let write = call("Write", r#"{"file_path": "/a/b.md"}"#);
        let asked = prompt("Write", r#"{"file_path": "/a/b.md", "content": "x"}"#);
        assert!(write.awaits_approval(&[asked]));
    }

    #[test]
    fn a_prompt_about_another_file_or_tool_leaves_the_call_running() {
        let write = call("Write", r#"{"file_path": "/a/b.md"}"#);
        let other = prompt("Write", r#"{"file_path": "/a/c.md"}"#);
        let bash = prompt("Bash", r#"{"command": "/a/b.md"}"#);
        assert!(!write.awaits_approval(&[other, bash]));
    }
}
