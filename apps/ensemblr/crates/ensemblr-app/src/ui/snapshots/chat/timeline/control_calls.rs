//! The expanded ledger of a short delegation run.

use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use serde_json::{Value, json};

use super::super::{composer, fixtures};
use super::idle_with_ledger;
use crate::model::chat::timeline::Row;

/// Shows a completed turn with its control calls visible.
pub(super) fn scene(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with_ledger(rows(), 1, chrome, window, cx)
}

/// Shows a completed turn that searched, read, saved, updated, failed to save
/// and deleted memories.
pub(super) fn memory(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with_ledger(memory_rows(), 1, chrome, window, cx)
}

/// One Ensemblr call with the result its Harness recorded.
pub(in crate::ui::snapshots) fn row(seq: u64, tool: &str, input: Value, output: &Value) -> Row {
    let output: TimelineEntry = fixtures::entry(
        0,
        0,
        EntryKind::ToolResult {
            call: String::new(),
            output: output.to_string(),
            is_error: false,
            truncated: false,
        },
    );
    fixtures::tool_call(seq, 1, tool, input, &[output])
}

/// The prompt and eight calls covering delegation, jobs and Linear.
fn rows() -> Vec<Row> {
    let tab = composer::session_id(2).to_string();
    vec![
        fixtures::prompt(
            1,
            1,
            "Get a second look at the login change and run the checks.",
        ),
        row(
            2,
            "ensemblr_list_models",
            json!({}),
            &json!({"models": [{"id": "claude-sonnet", "displayName": "Claude Sonnet"}]}),
        ),
        row(
            3,
            "mcp__ensemblr__ensemblr_start_conversation",
            json!({"title": "Review the diff", "model": "claude-sonnet"}),
            &json!({"chatTabId": tab}),
        ),
        row(
            4,
            "ensemblr_send_follow_up",
            json!({"agentSessionId": tab, "prompt": "Check the redirects for signed-out users."}),
            &json!({"delivered": true}),
        ),
        row(
            5,
            "ensemblr_wait_for_agents",
            json!({"targets": [tab]}),
            &json!({"completed": [{"agentSessionId": tab, "title": "Review the diff"}], "pending": []}),
        ),
        row(
            6,
            "ensemblr_set_name",
            json!({"title": "Check the login redirect"}),
            &json!({"applied": true, "title": "Check the login redirect"}),
        ),
        row(
            7,
            "ensemblr_run_queued",
            json!({"command": "cargo nextest run", "label": "Login checks"}),
            &json!({"jobs": [{"label": "Login checks", "state": "exited", "exitCode": 0}]}),
        ),
        row(
            8,
            "ensemblr_linear_create_comment",
            json!({"issueId": "APP-42", "commentBody": "The redirect checks passed."}),
            &json!({"status": "ok", "message": "Commented on APP-42."}),
        ),
        row(
            9,
            "ensemblr_merge_pull_request",
            json!({"method": "squash"}),
            &json!({"outcome": "failed", "message": "Required checks are pending."}),
        ),
    ]
}

/// The prompt and one call for each way a memory call can read.
fn memory_rows() -> Vec<Row> {
    let save = |description: &str| {
        json!({
            "name": "test-scope",
            "type": "feedback",
            "description": description,
            "text": "Run the tests of the crate you changed, never the whole suite.",
            "place": "all",
        })
    };
    vec![
        fixtures::prompt(1, 1, "Never run the whole test suite. Remember that."),
        row(
            2,
            "mcp__ensemblr__ensemblr_recall_memory",
            json!({"query": "test suite"}),
            &json!({"memories": [{"name": "test-scope"}]}),
        ),
        row(
            3,
            "ensemblr_recall_memory",
            json!({"names": ["test-scope", "releases"]}),
            &json!({"memories": [{"name": "test-scope"}, {"name": "releases"}]}),
        ),
        row(
            4,
            "ensemblr_save_memory",
            save("Run only the changed crate's tests"),
            &json!({"saved": true, "replaced": []}),
        ),
        row(
            5,
            "ensemblr_save_memory",
            save("Run only the changed crate's tests, with nextest"),
            &json!({"saved": true, "replaced": ["0190a000-0000-7000-8000-000000000001"]}),
        ),
        row(
            6,
            "ensemblr_save_memory",
            save("The staging token"),
            &json!({"saved": false, "message": "This looks like it holds a secret."}),
        ),
        row(
            7,
            "ensemblr_delete_memory",
            json!({"id": "0190a000-0000-7000-8000-000000000001", "place": "repository"}),
            &json!({
                "deleted": true,
                "id": "0190a000-0000-7000-8000-000000000001",
                "description": "Releases are cut from the main checkout",
            }),
        ),
    ]
}
