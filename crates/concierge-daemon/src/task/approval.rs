//! Sorting a tool call into the [`Action`] approval decides on.

use concierge_core::{AccessLevel, Action, ActionKind};

/// The action a call of `tool` is, for a Task at `level`.
///
/// Until phase 6 works out which paths and hosts a lower Access level
/// allows, only a Task at Full access counts anything as inside its level.
/// A Task below it would be asked about everything, which errs the safe
/// way; phase 4 creates none.
pub(crate) fn action(tool: &str, level: AccessLevel) -> Action {
    let kind = kind_of(tool);
    if level == AccessLevel::FullAccess {
        Action::inside(kind)
    } else {
        Action::outside(kind)
    }
}

/// What a call of `tool` does, by the tool's name.
///
/// Claude Code's own tools are sorted by what they do. Anything else, an
/// MCP tool or a tool this list doesn't know yet, counts as an outbound
/// action, so Ask mode asks about it.
pub(crate) fn kind_of(tool: &str) -> ActionKind {
    match tool {
        // Reading files and the web, planning and delegating change nothing
        // by themselves; a subagent's own tool calls are asked about
        // separately.
        "Read" | "Glob" | "Grep" | "LS" | "NotebookRead" | "WebFetch" | "WebSearch"
        | "TodoWrite" | "Task" | "Agent" | "ExitPlanMode" => ActionKind::Read,
        "Write" | "Edit" | "MultiEdit" | "NotebookEdit" => ActionKind::Write,
        "Bash" | "BashOutput" | "KillBash" | "KillShell" => ActionKind::ShellCommand,
        _ => ActionKind::OutboundAction,
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{AccessLevel, ActionKind, ApprovalMode};

    use super::{action, kind_of};

    #[test]
    fn claude_codes_tools_are_sorted_by_what_they_do() {
        assert_eq!(kind_of("Read"), ActionKind::Read);
        assert_eq!(kind_of("WebFetch"), ActionKind::Read);
        assert_eq!(kind_of("Edit"), ActionKind::Write);
        assert_eq!(kind_of("Bash"), ActionKind::ShellCommand);
    }

    #[test]
    fn mcp_and_unknown_tools_count_as_outbound_actions() {
        assert_eq!(kind_of("mcp__gmail__send"), ActionKind::OutboundAction);
        assert_eq!(kind_of("SomethingNew"), ActionKind::OutboundAction);
    }

    #[test]
    fn at_full_access_ask_asks_before_a_write_and_auto_does_not() {
        let write = action("Write", AccessLevel::FullAccess);

        assert!(ApprovalMode::Ask.asks_before(write));
        assert!(!ApprovalMode::Auto.asks_before(write));
        assert!(!ApprovalMode::Ask.asks_before(action("Read", AccessLevel::FullAccess)));
    }

    #[test]
    fn below_full_access_everything_asks_until_the_sandbox_lands() {
        let read = action("Read", AccessLevel::HomeAccess);

        assert!(ApprovalMode::Auto.asks_before(read));
    }
}
