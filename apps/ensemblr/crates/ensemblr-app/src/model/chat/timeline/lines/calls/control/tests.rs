//! Coverage and result fixtures for the tool-line presenter.

use ensemblr_control::Op;
use ensemblr_ui::timeline::{CallState, ControlIcon, ToolKind};
use serde_json::{Value, json};

use super::super::super::calls::{Output, Status, call};

/// Every public operation has a glyph and a distinct verb in each applicable state.
#[test]
fn every_control_tool_has_running_done_and_failed_words_even_without_facts() {
    let tools: Vec<_> = Op::ALL.into_iter().filter_map(Op::tool).collect();
    assert_eq!(tools.len(), 54);
    for tool in tools {
        let input = Value::Null;
        let shown = [Status::Running, Status::Done(10), Status::Failed(10)]
            .map(|status| call((tool, &input), status, None, false, None));
        let [running, done, failed] = shown;
        assert!(
            running.verb.ends_with("ing") || running.verb.contains("ing "),
            "{tool}"
        );
        assert_ne!(running.verb, done.verb, "{tool}");
        assert_ne!(done.verb, failed.verb, "{tool}");
        assert!(matches!(failed.state, CallState::Failed { .. }), "{tool}");
        for line in [running, done, failed] {
            assert!(
                matches!(line.kind, ToolKind::Control { tab: None, .. }),
                "{tool}"
            );
            assert!(!line.verb.contains("ensemblr_"), "{tool}");
            assert!(line.target.is_none(), "{tool}");
        }
    }
}

/// A tool with the same name in another Connector stays an ordinary MCP call.
#[test]
fn another_connector_does_not_inherit_ensemblr_words() {
    let line = call(
        ("mcp__other__ensemblr_start_conversation", &Value::Null),
        Status::Running,
        None,
        false,
        None,
    );
    assert!(matches!(line.kind, ToolKind::Mcp { .. }));
}

/// Returns the line for `tool` with its supplied input and daemon reply.
fn answered(tool: &str, input: &Value, output: &Value) -> ensemblr_ui::timeline::ToolCall {
    let output = output.to_string();
    call(
        (tool, input),
        Status::Done(25),
        Some(Output {
            text: &output,
            is_error: false,
            truncated: false,
        }),
        false,
        None,
    )
}

/// The result's facts change the description while keeping the action readable.
#[test]
fn control_line_words_pick_out_the_facts_in_the_reply() {
    assert_examples([
        (
            "ensemblr_list_models",
            json!({}),
            json!({"models": [{}]}),
            "Listed models",
            "1 model",
        ),
        (
            "ensemblr_set_name",
            json!({"title": "New title"}),
            json!({"applied": false, "title": "Pinned title"}),
            "Kept tab title",
            "Pinned title",
        ),
        (
            "ensemblr_set_branch_name",
            json!({"name": "clock"}),
            json!({"branchName": "you/clock"}),
            "Renamed branch",
            "you/clock",
        ),
        (
            "ensemblr_run_queued",
            json!({"command": "cargo test"}),
            json!({"jobs": [{"state": "exited", "exitCode": 2}]}),
            "Job failed",
            "cargo test · Exit code 2",
        ),
        (
            "ensemblr_wait_for_job",
            json!({}),
            json!({"jobs": [{"label": "UI tests"}]}),
            "Waited for job",
            "UI tests",
        ),
        (
            "ensemblr_wait_for_agents",
            json!({"targets": ["one", "two", "three"]}),
            json!({"completed": [{}, {}], "pending": [{}]}),
            "Waited for 3 sub-agents",
            "2 settled · 1 still working",
        ),
        (
            "ensemblr_linear_create_issue",
            json!({"title": "Original"}),
            json!({"issue": {"identifier": "APP-12", "title": "Reported title"}}),
            "Created Linear issue",
            "APP-12 · Reported title",
        ),
    ]);
}

/// The result of a Workspace or review operation identifies the affected object.
#[test]
fn control_line_words_identify_the_object_of_workspace_operations() {
    assert_examples([
        (
            "ensemblr_linear_create_comment",
            json!({"issueId": "uuid", "commentBody": "Checked the logs."}),
            json!({"message": "Commented on APP-9."}),
            "Commented on Linear issue",
            "APP-9 · Checked the logs.",
        ),
        (
            "ensemblr_linear_get_issue",
            json!({"issueId": "APP-99"}),
            json!({"status": "not-found"}),
            "Couldn't read Linear issue",
            "APP-99",
        ),
        (
            "ensemblr_get_conversation_status",
            json!({}),
            json!({"status": "failed"}),
            "Checked Session status",
            "failed",
        ),
        (
            "ensemblr_start_terminal",
            json!({"kind": "run", "scriptName": "check", "restart": true}),
            json!({"terminalId": "uuid"}),
            "Restarted terminal",
            "check",
        ),
        (
            "ensemblr_get_workspace_diff",
            json!({"filePath": "src/lib.rs"}),
            json!({"summary": {"files": 1}}),
            "Read Workspace diff",
            "src/lib.rs · 1 file",
        ),
        (
            "ensemblr_ask_user_question",
            json!({"questions": [{}, {}]}),
            json!({"answers": []}),
            "Asked you",
            "2 questions",
        ),
        (
            "ensemblr_exit_plan_mode",
            json!({"title": "Repair login"}),
            json!({"planPath": ".context/plans/login.md"}),
            "Submitted plan",
            "Repair login · .context/plans/login.md",
        ),
    ]);
}

/// One call's input, result and expected words.
type Example = (&'static str, Value, Value, &'static str, &'static str);

/// Checks each example's rendered action and description.
fn assert_examples(examples: impl IntoIterator<Item = Example>) {
    for (tool, input, result, verb, target) in examples {
        let line = answered(tool, &input, &result);
        assert_eq!(line.verb.as_ref(), verb, "{tool}");
        assert_eq!(line.target.as_deref(), Some(target), "{tool}");
    }
}

/// A launch reads the tab id in MCP text blocks and keeps its explicit title and model.
#[test]
fn a_peer_orchestrator_names_the_tab_and_display_model() {
    let reply = json!({"chatTabId": "peer-id", "model": {"displayName": "Fast Model"}});
    let line = answered(
        "mcp__ensemblr__ensemblr_start_conversation",
        &json!({"peer": true, "title": "Check scope", "model": "fast"}),
        &json!([{"type": "text", "text": reply.to_string()}]),
    );
    let ToolKind::Control {
        icon: ControlIcon::Agent,
        tab: Some(tab),
    } = line.kind
    else {
        panic!("Expected an Ensemblr launch, got {:?}", line.kind);
    };
    assert_eq!(line.verb.as_ref(), "Started peer Orchestrator");
    assert_eq!(line.target.as_deref(), Some("Fast Model"));
    assert_eq!(tab.id.as_ref(), "peer-id");
    assert_eq!(tab.title.as_deref(), Some("Check scope"));
    assert!(!tab.open);
}
