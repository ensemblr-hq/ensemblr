//! Telling a call Claude Code refused from one that ran and failed.

use serde_json::{Map, Value, json};

use crate::event::ContentBlock;

/// The result of a call that failed or was refused, with `content` as
/// Claude Code wrote it.
fn errored(content: Value) -> ContentBlock {
    ContentBlock::ToolResult {
        tool_use_id: "toolu_1".to_owned(),
        content,
        is_error: true,
        extra: Map::new(),
    }
}

#[test]
fn a_call_a_deny_rule_or_an_ungranted_permission_stopped_is_a_refusal() {
    let refusals = [
        json!("Permission to use Bash with command rm /tmp/a has been denied."),
        json!([{"type": "text", "text": "Permission to use Write has been denied by your rule Write(/etc/**)."}]),
        json!("Claude requested permissions to use Bash, but you haven't granted it yet."),
    ];

    for content in refusals {
        assert!(errored(content.clone()).is_refusal(), "{content}");
    }
}

#[test]
fn a_tool_that_ran_and_failed_is_no_refusal() {
    let failures = [
        json!("Exit code 1\nls: cannot access '/nope': No such file or directory"),
        json!("<tool_use_error>File does not exist.</tool_use_error>"),
        json!("The user declined this."),
        json!([{"type": "text", "text": "touch: cannot touch '/etc/a': Permission denied"}]),
    ];

    for content in failures {
        assert!(!errored(content.clone()).is_refusal(), "{content}");
    }
}

#[test]
fn a_tools_own_permission_error_is_no_refusal() {
    let failures = [
        json!("Permission to use this API was denied."),
        json!("Permission to use this API has been denied by the server."),
        json!("Permission to use Drive denied: the token expired."),
        json!("Claude requested permissions to use Bash yesterday."),
        json!([{"type": "text", "text": "Error: Permission to use the calendar has been denied"}]),
    ];

    for content in failures {
        assert!(!errored(content.clone()).is_refusal(), "{content}");
    }
}

#[test]
fn a_refusal_names_the_tool_it_refused() {
    let refusals = [
        (
            json!("Permission to use Bash with command rm /tmp/a has been denied."),
            "Bash",
        ),
        (
            json!("Permission to use mcp__github__create_issue has been denied."),
            "mcp__github__create_issue",
        ),
        (
            json!("Claude requested permissions to use Write, but you haven't granted it yet."),
            "Write",
        ),
    ];

    for (content, tool) in refusals {
        assert_eq!(
            errored(content.clone()).refused_tool(),
            Some(tool),
            "{content}"
        );
    }
}

#[test]
fn a_result_without_an_error_is_no_refusal_whatever_it_says() {
    let block = ContentBlock::ToolResult {
        tool_use_id: "toolu_1".to_owned(),
        content: json!("Permission to use Bash has been denied."),
        is_error: false,
        extra: Map::new(),
    };

    assert!(!block.is_refusal());
}
