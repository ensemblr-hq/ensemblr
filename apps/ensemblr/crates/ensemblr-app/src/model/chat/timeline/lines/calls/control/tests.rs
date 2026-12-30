//! Coverage and result fixtures for the tool-line presenter.

use ensemblr_control::Op;
use ensemblr_ui::timeline::{CallState, ControlIcon, ToolKind};
use serde_json::{Value, json};

use super::super::super::calls::{Output, Status, call};
use super::super::super::tests::assert_session_link;

/// Every public operation has a glyph and a distinct verb in each applicable state.
#[test]
fn every_control_tool_has_running_done_and_failed_words_even_without_facts() {
    let mut tools: Vec<_> = Op::ALL.into_iter().filter_map(Op::tool).collect();
    tools.sort_unstable();
    let mut presented = super::Op::TOOLS.to_vec();
    presented.sort_unstable();
    assert_eq!(presented, tools);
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
            "Started terminal",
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

/// Busy and withdrawn questionnaires show their returned explanations.
#[test]
fn unanswered_questionnaires_show_the_summary() {
    for summary in ["A question is already open.", "The turn ended."] {
        assert_examples([(
            "ensemblr_ask_user_question",
            json!({"questions": [{}]}),
            json!({"answers": [], "cancelled": false, "summary": summary}),
            "Questions unanswered",
            summary,
        )]);
    }
}

/// Completed lines distinguish confirmed actions from attempts.
#[test]
fn completed_verbs_and_descriptions_follow_the_reply() {
    assert_examples([
        (
            "ensemblr_start_terminal",
            json!({"kind": "run", "restart": true}),
            json!({"restarted": true}),
            "Restarted terminal",
            "Run script",
        ),
        (
            "ensemblr_start_review",
            json!({"title": "Review"}),
            json!({"reused": true}),
            "Reused review Session",
            "Review",
        ),
        (
            "ensemblr_cancel_job",
            json!({"jobId": "check"}),
            json!({"job": {"state": "running"}}),
            "Requested job cancellation",
            "check",
        ),
        (
            "ensemblr_cancel_job",
            json!({"jobId": "check"}),
            json!({"job": {"state": "cancelled"}}),
            "Cancelled job",
            "check",
        ),
        (
            "ensemblr_cancel_job",
            json!({"jobId": "check"}),
            json!({"job": {"state": "exited", "exitCode": 1}}),
            "Already finished",
            "check",
        ),
        (
            "ensemblr_cancel_job",
            json!({"jobId": "check"}),
            json!({"job": null}),
            "Cancellation status unknown",
            "check",
        ),
        (
            "ensemblr_merge_pull_request",
            json!({"method": "squash"}),
            json!({"outcome": "failed", "message": "Checks must pass first."}),
            "Couldn't merge pull or merge request",
            "Checks must pass first.",
        ),
        (
            "ensemblr_wait_for_agents",
            json!({}),
            json!({"completed": [{}], "pending": []}),
            "Waited for 1 sub-agent",
            "1 settled",
        ),
    ]);
}

/// A wait cut in a report still reports the bounded summary while opening to the raw preview.
#[test]
fn a_truncated_wait_keeps_the_counts_and_link() {
    use ensemblr_core::timeline::TOOL_OUTPUT_MAX;
    let output = format!(
        r#"{{"agentSummary":{{"settled":1,"pending":0,"agentSessionId":"child","title":"Review"}},"completed":[{{"lastMessage":"{}"#,
        "x".repeat(TOOL_OUTPUT_MAX),
    );
    let output = &output[..TOOL_OUTPUT_MAX];
    let line = call(
        ("ensemblr_wait_for_agents", &Value::Null),
        Status::Done(25),
        Some(Output {
            text: output,
            is_error: false,
            truncated: true,
        }),
        true,
        None,
    );
    assert_eq!(line.verb, "Waited for 1 sub-agent");
    assert_eq!(line.target.as_deref(), Some("1 settled"));
    let ToolKind::Control { tab: Some(tab), .. } = line.kind else {
        panic!("expected the child tab");
    };
    assert_eq!(tab.id, "child");
    assert_eq!(tab.title.as_deref(), Some("Review"));
    assert!(line.output_cut);
    assert!(output.starts_with(line.output_head.as_deref().unwrap()));
}

/// A stopped launch reports an attempt.
#[test]
fn a_stopped_launch_does_not_claim_to_be_starting() {
    let line = call(
        ("ensemblr_start_conversation", &Value::Null),
        Status::Stopped,
        None,
        false,
        None,
    );
    assert_eq!(line.verb, "Stopped trying to start sub-agent");
    let line = call(
        ("ensemblr_merge_worktree", &json!({"worktreeId": "Auth"})),
        Status::Refused,
        None,
        false,
        None,
    );
    assert_eq!(line.verb, "Didn't merge worktree Auth");
    assert_eq!(line.state, CallState::Refused);
}

/// A launch uses the live tab-strip label and tracks only the tab facts it shows.
#[test]
fn a_launch_tracks_the_live_label_of_only_its_destination() {
    use std::collections::HashSet;

    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::timeline::EntryKind;
    use ensemblr_core::{HarnessId, SessionId, WorkspaceId};

    use crate::model::chat::timeline::lines::tests::{facts, prompt, row};
    use crate::model::chat::timeline::lines::{Facts, build};
    use crate::ui::snapshots::chat::fixtures::{entry, idle_detail};

    let id = SessionId::from_uuid(uuid::Uuid::from_u128(24));
    let other = SessionId::from_uuid(uuid::Uuid::from_u128(26));
    let workspace = WorkspaceId::from_uuid(uuid::Uuid::from_u128(25));
    let rows = [
        prompt(1, 1, false),
        row(
            entry(
                2,
                1,
                EntryKind::ToolCall {
                    call: "launch".to_owned(),
                    tool: "ensemblr_start_conversation".to_owned(),
                    input: json!({"title": "Requested title"}),
                },
            ),
            vec![entry(
                3,
                1,
                EntryKind::ToolResult {
                    call: "launch".to_owned(),
                    output: json!({"chatTabId": id.to_string()}).to_string(),
                    is_error: false,
                    truncated: false,
                },
            )],
        ),
    ];
    let detail = idle_detail();
    let ignored = HashSet::new();
    let session =
        |id| SessionSummary::new(id, workspace, HarnessId::Codex, None, SessionState::Idle);
    let mut store = crate::model::workspaces::Store {
        sessions: [(id, session(id))].into(),
        ..Default::default()
    };
    let build = |store: &crate::model::workspaces::Store| {
        build(
            &rows,
            &Facts {
                store: Some(store),
                running: Some(1),
                ..facts(&detail, &ignored)
            },
        )
    };
    let before = build(&store);
    let digest = before.control_tabs_revision(Some(&store));
    store.sessions.insert(other, session(other));
    store.sessions.get_mut(&id).unwrap().last_line = "An unrelated update".to_owned();
    assert_eq!(before.control_tabs_revision(Some(&store)), digest);
    assert_session_link(&before, "New chat", true);

    store.sessions.get_mut(&id).unwrap().name = Some("Renamed tab".to_owned());
    let renamed = build(&store);
    assert_ne!(renamed.control_tabs_revision(Some(&store)), digest);
    assert_session_link(&renamed, "Renamed tab", true);

    store.sessions.get_mut(&id).unwrap().state = SessionState::Closed;
    let closed = build(&store);
    assert_ne!(closed.control_tabs_revision(Some(&store)), digest);
    assert_session_link(&closed, "Requested title", false);
}

/// A memory tool's line says what was saved; a refused save reads as not saved.
#[test]
fn a_save_shows_where_and_what_and_a_refused_one_reads_as_not_saved() {
    let input = serde_json::json!({
        "place": "all",
        "name": "test-scope",
        "description": "Run only the changed crate's tests",
        "text": "Never the whole suite."
    });
    let saved = |output: Value| answered("ensemblr_save_memory", &input, &output);

    let new = saved(serde_json::json!({"saved": true, "replaced": []}));
    let updated = saved(serde_json::json!({"saved": true, "replaced": ["a"]}));
    let refused = saved(serde_json::json!({"saved": false, "message": "read these first"}));

    assert_eq!(new.verb, "Saved a memory");
    assert_eq!(updated.verb, "Updated a memory");
    assert_eq!(refused.verb, "Couldn't save a memory");
    assert!(matches!(refused.state, CallState::Failed { .. }));
    for line in [new, updated, refused] {
        assert_eq!(
            line.target.as_deref(),
            Some("All repositories · Run only the changed crate's tests")
        );
    }
}

/// A recall by name says which memories it read, and a delete what it deleted.
#[test]
fn a_recall_and_a_delete_say_which_memories_they_touched() {
    let lines = [
        (
            "ensemblr_recall_memory",
            serde_json::json!({"names": ["test-scope", "releases"]}),
            serde_json::json!({"memories": [{}, {}]}),
            "test-scope, releases · 2 memories",
        ),
        (
            "ensemblr_delete_memory",
            serde_json::json!({"id": "a", "place": "repository"}),
            serde_json::json!({"deleted": true, "description": "Releases are cut from main"}),
            "This repository · Releases are cut from main",
        ),
    ];

    for (tool, input, output, target) in lines {
        let line = answered(tool, &input, &output);
        assert_eq!(line.target.as_deref(), Some(target), "{tool}");
    }
    let deleted = answered(
        "ensemblr_delete_memory",
        &serde_json::json!({"id": "a", "place": "repository"}),
        &serde_json::json!({"deleted": true}),
    );
    assert_eq!(deleted.verb, "Deleted a memory");
}
