//! The `PreToolUse` hook: the Task decides about a shell command, write or
//! MCP call before Claude Code's own rules run it (ADR 0299), with the fake
//! `claude` calling its hook and, for the same call, asking.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use concierge_client::{
    Client, EntryKind, PermissionAnswer, PermissionPrompt, Resolution, TaskSubscription, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, AskReason, TaskId};
use serde_json::{Value, json};

use crate::approval::{INIT, RESULT, asked, until_asked};
use crate::support::{Fake, HANDSHAKE, Harness, the_answer_to, turn_finished, updates_until};

/// Claude Code calls the hook for the call `call-{n}`, as `hook-{n}`, without
/// waiting for the answer.
pub(crate) fn hook_line(n: usize, tool: &str, input: &Value) -> String {
    format!("> {}\n", hook_request(n, tool, input))
}

/// The `hook_callback` of [`hook_line`].
pub(crate) fn hook_request(n: usize, tool: &str, input: &Value) -> Value {
    let call = format!("call-{n}");
    json!({
        "type": "control_request",
        "request_id": format!("hook-{n}"),
        "request": {
            "subtype": "hook_callback",
            "callback_id": "ensemblr-gate",
            "tool_use_id": call,
            "input": {
                "hook_event_name": "PreToolUse",
                "tool_name": tool,
                "tool_input": input,
                "tool_use_id": call,
            },
        },
    })
}

/// [`hook_line`], then reads the answer.
pub(crate) fn hook(n: usize, tool: &str, input: &Value) -> String {
    format!("{}<\n", hook_line(n, tool, input))
}

/// Claude Code asks, as `perm-{n}`, about the call `call`, without waiting.
fn native_line(n: usize, call: usize, tool: &str, input: &Value) -> String {
    let request = json!({
        "type": "control_request",
        "request_id": format!("perm-{n}"),
        "request": {
            "subtype": "can_use_tool",
            "tool_name": tool,
            "input": input,
            "tool_use_id": format!("call-{call}"),
        },
    });
    format!("> {request}\n")
}

/// [`native_line`] for the call of its own number, then reads the answer.
pub(crate) fn native(n: usize, tool: &str, input: &Value) -> String {
    format!("{}<\n", native_line(n, n, tool, input))
}

/// A Bash call's input.
pub(crate) fn bash(command: &str) -> Value {
    json!({"command": command})
}

/// Reads the message, plays `steps` and ends the turn.
pub(crate) fn turn(steps: &[String]) -> String {
    format!("<\n{INIT}\n{}{RESULT}\n", steps.concat())
}

/// A Chat in `mode` at `level` whose next message plays `scenario`.
pub(crate) async fn chat(
    harness: &Harness,
    level: AccessLevel,
    mode: ApprovalMode,
    scenario: &str,
) -> (Client, TaskId, TaskSubscription) {
    let client = harness.client().await;
    let task = client
        .create_task_at(level, mode, None, Vec::new())
        .await
        .unwrap()
        .id;
    harness.play(&format!("{HANDSHAKE}{scenario}"));
    let subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "go", Vec::new()).await.unwrap();
    (client, task, subscription)
}

/// What the hook `hook-{n}` was told: `continue`, or its decision.
pub(crate) fn hooked(harness: &Harness, n: usize) -> String {
    let answer = the_answer_to(harness, &format!("hook-{n}"))["response"]["response"].clone();
    if answer == json!({}) {
        return "continue".to_owned();
    }
    answer["hookSpecificOutput"]["permissionDecision"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// What the request `perm-{n}` was told.
fn behavior(harness: &Harness, n: usize) -> String {
    the_answer_to(harness, &format!("perm-{n}"))["response"]["response"]["behavior"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// Waits for the prompt of `request`, checks it asked about `tool`, and
/// answers it with `answer`.
async fn answers(
    client: &Client,
    task: TaskId,
    subscription: &mut TaskSubscription,
    request: &str,
    tool: &str,
    answer: PermissionAnswer,
) -> PermissionPrompt {
    let (_, prompt) = until_asked(subscription, request).await;
    assert_eq!(prompt.tool, tool);
    client
        .answer_permission(task, request, answer)
        .await
        .unwrap();
    prompt
}

/// The tool and outcome of every permission prompt history kept, newest
/// first.
async fn kept(client: &Client, task: TaskId) -> Vec<(String, Resolution)> {
    client
        .history(task, None, 500)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::PermissionAsked {
                tool, resolution, ..
            } => Some((tool, resolution)),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn in_ask_a_call_the_hook_judged_is_asked_about_once() {
    let write = json!({"file_path": "/tmp/a", "content": "a"});
    let mcp = json!({"query": "a"});
    let calls = [
        ("Bash", bash("ls")),
        ("Write", write),
        ("mcp__linear__search", mcp),
    ];
    let steps: Vec<String> = calls
        .iter()
        .enumerate()
        .flat_map(|(index, (tool, input))| {
            [hook(index + 1, tool, input), native(index + 1, tool, input)]
        })
        .collect();
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &turn(&steps),
    )
    .await;

    for (index, (tool, _)) in calls.iter().enumerate() {
        let request = format!("hook-{}", index + 1);
        answers(
            &client,
            task,
            &mut subscription,
            &request,
            tool,
            PermissionAnswer::Allow,
        )
        .await;
    }
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    for n in 1..=calls.len() {
        assert_eq!(hooked(&harness, n), "continue");
        assert_eq!(behavior(&harness, n), "allow");
    }
    let allowed: Vec<(String, Resolution)> = calls
        .iter()
        .rev()
        .map(|(tool, _)| ((*tool).to_owned(), Resolution::Allowed))
        .collect();
    assert_eq!(kept(&client, task).await, allowed);
}

#[tokio::test(flavor = "multi_thread")]
async fn in_ask_reads_skills_and_questions_go_on_without_a_card() {
    let tools = [
        "Read",
        "Glob",
        "Grep",
        "WebFetch",
        "WebSearch",
        "Task",
        "Skill",
        "ToolSearch",
        "AskUserQuestion",
        "BashOutput",
        "KillShell",
    ];
    let steps: Vec<String> = tools
        .iter()
        .enumerate()
        .map(|(index, tool)| hook(index + 1, tool, &json!({})))
        .collect();
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &turn(&steps),
    )
    .await;

    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    for n in 1..=tools.len() {
        assert_eq!(hooked(&harness, n), "continue", "{}", tools[n - 1]);
    }
    assert_eq!(kept(&client, task).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn in_never_ask_the_hook_lets_every_call_go_on() {
    let delete = bash("rm -rf /tmp/concierge-x");
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::NeverAsk,
        &turn(&[hook(1, "Bash", &delete), native(1, "Bash", &delete)]),
    )
    .await;

    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert_eq!(hooked(&harness, 1), "continue");
    assert_eq!(behavior(&harness, 1), "allow");
    assert_eq!(kept(&client, task).await, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn in_auto_only_a_permanent_delete_asks_and_a_refusal_ends_at_the_hook() {
    let harness = Harness::start(HANDSHAKE);
    let steps = [
        hook(1, "Bash", &bash("echo hi")),
        hook(2, "Write", &json!({"file_path": "/tmp/a", "content": "a"})),
        hook(3, "Bash", &bash("rm -rf /tmp/concierge-x")),
        hook(4, "Monitor", &bash("find /tmp/concierge-y -delete")),
    ];
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Auto,
        &turn(&steps),
    )
    .await;

    let deny = PermissionAnswer::Deny { message: None };
    let prompt = answers(
        &client,
        task,
        &mut subscription,
        "hook-3",
        "Bash",
        deny.clone(),
    )
    .await;
    assert_eq!(prompt.why, AskReason::PermanentDelete);
    answers(&client, task, &mut subscription, "hook-4", "Monitor", deny).await;
    updates_until(&mut subscription, turn_finished).await;

    let told: Vec<String> = (1..=4).map(|n| hooked(&harness, n)).collect();
    assert_eq!(told, ["continue", "continue", "deny", "deny"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_with_a_changed_input_is_decided_as_a_call_of_its_own() {
    let harness = Harness::start(HANDSHAKE);
    let steps = [
        hook(1, "Bash", &bash("ls")),
        native(1, "Bash", &bash("ls -a")),
    ];
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &turn(&steps),
    )
    .await;

    for request in ["hook-1", "perm-1"] {
        answers(
            &client,
            task,
            &mut subscription,
            request,
            "Bash",
            PermissionAnswer::Allow,
        )
        .await;
    }
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(behavior(&harness, 1), "allow");
    assert_eq!(kept(&client, task).await.len(), 2);
}

/// The last request names a call whose allowance is used up.
#[tokio::test(flavor = "multi_thread")]
async fn identical_commands_of_different_calls_each_use_their_own_allowance() {
    let ls = bash("ls");
    let steps = [
        hook_line(1, "Bash", &ls),
        hook_line(2, "Bash", &ls),
        "<\n<\n".to_owned(),
        native(2, "Bash", &ls),
        native(1, "Bash", &ls),
        native(3, "Bash", &ls),
        format!("{}<\n", native_line(4, 1, "Bash", &ls)),
    ];
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &turn(&steps),
    )
    .await;

    for request in ["hook-1", "hook-2", "perm-3", "perm-4"] {
        answers(
            &client,
            task,
            &mut subscription,
            request,
            "Bash",
            PermissionAnswer::Allow,
        )
        .await;
    }
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(kept(&client, task).await.len(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_allowance_ends_with_its_turn() {
    let ls = bash("ls");
    let scenario = [
        turn(&[hook(1, "Bash", &ls)]),
        turn(&[native(1, "Bash", &ls)]),
    ]
    .concat();
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &scenario,
    )
    .await;
    let allow = PermissionAnswer::Allow;
    answers(
        &client,
        task,
        &mut subscription,
        "hook-1",
        "Bash",
        allow.clone(),
    )
    .await;
    updates_until(&mut subscription, turn_finished).await;

    client
        .send_message(task, "again", Vec::new())
        .await
        .unwrap();

    answers(&client, task, &mut subscription, "perm-1", "Bash", allow).await;
    updates_until(&mut subscription, turn_finished).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_delete_allowed_for_the_task_goes_on_at_the_hook_after_a_restart_too() {
    let mut harness = Harness::start(HANDSHAKE);
    let steps = [
        hook(1, "Bash", &bash("rm -rf /tmp/concierge-x")),
        hook(2, "Bash", &bash("rm -f /tmp/concierge-y")),
    ];
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Auto,
        &turn(&steps),
    )
    .await;
    answers(
        &client,
        task,
        &mut subscription,
        "hook-1",
        "Bash",
        PermissionAnswer::AllowForTask,
    )
    .await;
    updates_until(&mut subscription, turn_finished).await;
    assert_eq!(hooked(&harness, 2), "continue");

    harness.stop().await;
    harness.restart();
    harness.play(&format!(
        "{HANDSHAKE}{}",
        turn(&[hook(3, "Bash", &bash("rm -f /tmp/concierge-z"))])
    ));
    let client = harness.client().await;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "again", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert_eq!(hooked(&harness, 3), "continue");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_approval_mode_decides_about_a_held_call_again() {
    let ls = bash("ls");
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::FullAccess,
        ApprovalMode::Ask,
        &turn(&[hook(1, "Bash", &ls), native(1, "Bash", &ls)]),
    )
    .await;
    until_asked(&mut subscription, "hook-1").await;

    client
        .set_approval_mode(task, ApprovalMode::Auto)
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert!(updates.contains(&Update::PermissionResolved {
        request: "hook-1".to_owned(),
        resolution: Resolution::Allowed,
    }));
    assert_eq!(hooked(&harness, 1), "continue");
    assert_eq!(behavior(&harness, 1), "allow");
}

/// The two invocations allowed are the warm spare and the next one, so the
/// Chat started no `claude` of its own.
#[tokio::test(flavor = "multi_thread")]
async fn a_claude_started_ahead_of_time_asks_at_the_hook_too() {
    let ls = bash("ls");
    let scenario = format!("{HANDSHAKE}{}", turn(&[hook(1, "Bash", &ls)]));
    let harness = Harness::with(&Fake {
        scenario: &scenario,
        warm_spare: Some(crate::spare::spare()),
        ..Fake::default()
    });
    crate::spare::ready(&harness, 1).await;
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap().id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "go", Vec::new()).await.unwrap();
    answers(
        &client,
        task,
        &mut subscription,
        "hook-1",
        "Bash",
        PermissionAnswer::Allow,
    )
    .await;
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(hooked(&harness, 1), "continue");
    assert!(
        harness.invocations().len() <= 2,
        "{:?}",
        harness.invocations()
    );
    assert!(
        harness
            .stdin()
            .iter()
            .any(|line| line["request"]["hooks"]["PreToolUse"].is_array())
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_higher_access_level_reaches_no_command_until_claude_starts_again() {
    let widened = crate::support::Gate::new();
    let under_way = r#"> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"On it"}},"parent_tool_use_id":null}
"#;
    let scenario = format!(
        "<\n{INIT}\n{under_way}{}{}{RESULT}\n",
        widened.wait(),
        hook(1, "Monitor", &bash("ls")),
    );
    let harness = Harness::sandboxed(HANDSHAKE);
    let (client, task, mut subscription) = chat(
        &harness,
        AccessLevel::Sandboxed,
        ApprovalMode::NeverAsk,
        &scenario,
    )
    .await;
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;

    client
        .set_access_level(task, AccessLevel::FolderAccess)
        .await
        .unwrap();
    widened.open();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(hooked(&harness, 1), "deny");
}
