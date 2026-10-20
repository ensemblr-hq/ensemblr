//! Why a Task asks, what it lets go ahead, "Allow for the rest of this
//! Task", Never ask, and what history keeps of each prompt (ADR 0083),
//! with the fake `claude` asking to run shell commands.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;

use concierge_client::{
    Client, ClientError, EntryKind, FailureKind, PermissionAnswer, PermissionPrompt, Resolution,
    TaskSubscription, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, AskReason, TaskId};
use serde_json::{Value, json};
use support::{Fake, HANDSHAKE, Harness, turn_finished, updates_until};

/// Claude Code's first line of a turn.
const INIT: &str = r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}"#;

/// Claude Code's last line of a turn.
const RESULT: &str = r#"> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}"#;

/// A request to run `command` in Bash, as `perm-{n}` for the call
/// `call-{n}`.
fn asks_to_run(n: usize, command: &str) -> String {
    let request = json!({
        "type": "control_request",
        "request_id": format!("perm-{n}"),
        "request": {
            "subtype": "can_use_tool",
            "tool_name": "Bash",
            "input": {"command": command},
            "tool_use_id": format!("call-{n}"),
        },
    });
    format!("> {request}\n")
}

/// Reads the message, asks to run each of `commands` in turn as `perm-1`,
/// `perm-2` and so on, reading the answer to each, and ends the turn.
fn runs(commands: &[&str]) -> String {
    let mut scenario = format!("<\n{INIT}\n");
    for (index, command) in commands.iter().enumerate() {
        scenario.push_str(&asks_to_run(index + 1, command));
        scenario.push_str("<\n");
    }
    scenario.push_str(RESULT);
    scenario.push('\n');
    scenario
}

/// A Chat at Full access in `mode` whose next message plays `scenario`,
/// which may name the Task's Scratch as `{{scratch}}`.
async fn task_in(
    harness: &Harness,
    mode: ApprovalMode,
    scenario: &str,
) -> (Client, TaskId, TaskSubscription) {
    task_at(harness, AccessLevel::FullAccess, mode, scenario).await
}

/// [`task_in`], at `level`.
async fn task_at(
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
    let scratch = harness.scratch(task).display().to_string();
    harness.play(&format!(
        "{HANDSHAKE}{}",
        scenario.replace("{{scratch}}", &scratch)
    ));
    let subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "go", Vec::new()).await.unwrap();
    (client, task, subscription)
}

/// The answer the fake `claude` got to `request`.
fn the_answer_to(harness: &Harness, request: &str) -> Value {
    harness
        .stdin()
        .into_iter()
        .find(|line| line["response"]["request_id"] == request)
        .unwrap_or_else(|| panic!("no answer to {request} in {:?}", harness.stdin()))
}

fn behavior(harness: &Harness, request: &str) -> String {
    the_answer_to(harness, request)["response"]["response"]["behavior"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn asked(updates: &[Update]) -> Vec<&PermissionPrompt> {
    updates
        .iter()
        .filter_map(|update| match update {
            Update::PermissionRequested { prompt } => Some(prompt),
            _ => None,
        })
        .collect()
}

/// Every update up to the prompt of `request`, and that prompt.
async fn until_asked(
    subscription: &mut TaskSubscription,
    request: &str,
) -> (Vec<Update>, PermissionPrompt) {
    let updates = updates_until(subscription, |update| {
        matches!(update, Update::PermissionRequested { prompt } if prompt.request == request)
    })
    .await;
    let Some(Update::PermissionRequested { prompt }) = updates.last().cloned() else {
        unreachable!("updates_until stops at the prompt");
    };
    (updates, prompt)
}

/// A turn of `commands` in a new Task in `mode` goes ahead without a
/// prompt, and Claude is told each may run.
async fn goes_ahead_without_asking(mode: ApprovalMode, commands: &[&str]) {
    goes_ahead_without_asking_at(AccessLevel::FullAccess, mode, commands).await;
}

/// [`goes_ahead_without_asking`], at `level`.
async fn goes_ahead_without_asking_at(level: AccessLevel, mode: ApprovalMode, commands: &[&str]) {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    });
    let (_client, _task, mut subscription) = task_at(&harness, level, mode, &runs(commands)).await;

    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    for n in 1..=commands.len() {
        assert_eq!(behavior(&harness, &format!("perm-{n}")), "allow");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn in_auto_a_delete_of_nothing_but_its_own_scratch_does_not_ask() {
    goes_ahead_without_asking(
        ApprovalMode::Auto,
        &[
            "rm -rf -- '{{scratch}}/save-backups' '{{scratch}}/trashed-items.md' '{{scratch}}/.work'",
            "rm -rf '{{scratch}}/.work/drafts'",
        ],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn in_auto_at_folder_access_a_relative_delete_in_the_scratch_it_runs_in_does_not_ask() {
    goes_ahead_without_asking_at(
        AccessLevel::FolderAccess,
        ApprovalMode::Auto,
        &["rm -rf -- save-backups trashed-items.md .work"],
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn in_auto_a_command_that_only_mentions_rm_does_not_ask() {
    goes_ahead_without_asking(ApprovalMode::Auto, &["echo rm"]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn in_never_ask_a_permanent_delete_outside_the_scratch_goes_ahead() {
    goes_ahead_without_asking(ApprovalMode::NeverAsk, &["rm -rf /tmp/concierge-x"]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_permanent_delete_says_why_and_only_auto_offers_to_allow_it_for_the_task() {
    for (mode, offer) in [(ApprovalMode::Auto, Some("rm")), (ApprovalMode::Ask, None)] {
        let harness = Harness::start(HANDSHAKE);
        let (client, task, mut subscription) =
            task_in(&harness, mode, &runs(&["rm -rf /tmp/concierge-x"])).await;

        let (_, prompt) = until_asked(&mut subscription, "perm-1").await;

        assert_eq!(prompt.why, AskReason::PermanentDelete, "{mode}");
        assert_eq!(
            prompt.trigger.as_deref(),
            Some("rm -rf /tmp/concierge-x"),
            "{mode}"
        );
        assert_eq!(prompt.allow_for_task.as_deref(), offer, "{mode}");
        client
            .answer_permission(task, "perm-1", PermissionAnswer::Deny { message: None })
            .await
            .unwrap();
        updates_until(&mut subscription, turn_finished).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn allowing_a_delete_for_the_task_lets_the_same_program_go_ahead_after_a_restart_too() {
    let mut harness = Harness::start(HANDSHAKE);
    let commands = [
        "rm -rf /tmp/concierge-x",
        "rm -f /tmp/concierge-y",
        "find /tmp/concierge-z -delete",
    ];
    let (client, task, mut subscription) =
        task_in(&harness, ApprovalMode::Auto, &runs(&commands)).await;
    until_asked(&mut subscription, "perm-1").await;

    client
        .answer_permission(task, "perm-1", PermissionAnswer::AllowForTask)
        .await
        .unwrap();

    // The next `rm` goes ahead; `find -delete` is another deleter, and asks.
    let (updates, find) = until_asked(&mut subscription, "perm-3").await;
    assert!(updates.contains(&Update::PermissionResolved {
        request: "perm-1".to_owned(),
        resolution: Resolution::AllowedForTask,
    }));
    assert_eq!(asked(&updates).len(), 1, "{updates:?}");
    assert_eq!(behavior(&harness, "perm-1"), "allow");
    assert_eq!(behavior(&harness, "perm-2"), "allow");
    assert_eq!(find.allow_for_task.as_deref(), Some("find -delete"));
    client
        .answer_permission(task, "perm-3", PermissionAnswer::Deny { message: None })
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    drop(subscription);
    drop(client);

    // The daemon reads it back from the Task's history.
    harness.stop().await;
    harness.play(&format!(
        "{HANDSHAKE}{}",
        runs(&["rm -rf /tmp/concierge-w"])
    ));
    harness.restart();
    let client = harness.client().await;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "again", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    let answers: Vec<Value> = harness
        .stdin()
        .into_iter()
        .filter(|line| line["response"]["request_id"] == "perm-1")
        .collect();
    assert_eq!(answers.len(), 2, "{answers:?}");
    assert_eq!(answers[1]["response"]["response"]["behavior"], "allow");
}

#[tokio::test(flavor = "multi_thread")]
async fn allow_for_the_task_is_refused_on_a_prompt_that_does_not_offer_it() {
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) =
        task_in(&harness, ApprovalMode::Ask, &runs(&["ls"])).await;
    let (_, prompt) = until_asked(&mut subscription, "perm-1").await;
    assert_eq!(prompt.why, AskReason::ApprovalMode);
    assert_eq!(prompt.allow_for_task, None);

    let error = client
        .answer_permission(task, "perm-1", PermissionAnswer::AllowForTask)
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::InvalidRequest),
        "{error:?}"
    );
    // It still waits for a proper answer.
    client
        .answer_permission(task, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn every_prompt_that_ended_shows_in_history_with_its_reason_and_how_it_ended() {
    let harness = Harness::start(HANDSHAKE);
    // The third request is still waiting when the turn ends.
    let scenario = format!(
        "<\n{INIT}\n{}<\n{}<\n{}{RESULT}\n",
        asks_to_run(1, "ls"),
        asks_to_run(2, "rm -rf /tmp/concierge-x"),
        asks_to_run(3, "pwd"),
    );
    let (client, task, mut subscription) = task_in(&harness, ApprovalMode::Ask, &scenario).await;
    until_asked(&mut subscription, "perm-1").await;
    client
        .answer_permission(task, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    until_asked(&mut subscription, "perm-2").await;
    client
        .answer_permission(task, "perm-2", PermissionAnswer::Deny { message: None })
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let history = client.history(task, None, 100).await.unwrap().entries;
    let mut prompts: Vec<_> = history
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::PermissionAsked {
                call,
                tool,
                why,
                trigger,
                deleter,
                resolution,
            } => Some((
                call.clone().unwrap(),
                tool.clone(),
                *why,
                trigger.clone(),
                deleter.clone(),
                *resolution,
            )),
            _ => None,
        })
        .collect();
    prompts.sort_by(|a, b| a.0.cmp(&b.0));

    let bash = || "Bash".to_owned();
    assert_eq!(
        prompts,
        [
            (
                "call-1".to_owned(),
                bash(),
                AskReason::ApprovalMode,
                None,
                None,
                Resolution::Allowed
            ),
            (
                "call-2".to_owned(),
                bash(),
                AskReason::PermanentDelete,
                Some("rm -rf /tmp/concierge-x".to_owned()),
                Some("rm".to_owned()),
                Resolution::Denied
            ),
            (
                "call-3".to_owned(),
                bash(),
                AskReason::ApprovalMode,
                None,
                None,
                Resolution::Withdrawn
            ),
        ],
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_to_never_ask_allows_what_waits_and_history_keeps_it() {
    let harness = Harness::start(HANDSHAKE);
    let (client, task, mut subscription) = task_in(
        &harness,
        ApprovalMode::Auto,
        &runs(&["rm -rf /tmp/concierge-x"]),
    )
    .await;
    until_asked(&mut subscription, "perm-1").await;

    client
        .set_approval_mode(task, ApprovalMode::NeverAsk)
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert!(updates.contains(&Update::PermissionResolved {
        request: "perm-1".to_owned(),
        resolution: Resolution::Allowed,
    }));
    assert_eq!(behavior(&harness, "perm-1"), "allow");
    let history = client.history(task, None, 100).await.unwrap().entries;
    assert!(
        history.iter().any(|entry| matches!(
            &entry.kind,
            EntryKind::PermissionAsked {
                why: AskReason::PermanentDelete,
                resolution: Resolution::Allowed,
                ..
            }
        )),
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn in_never_ask_a_shell_command_at_sandboxed_is_refused_without_asking() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    });
    harness.play(&format!("{HANDSHAKE}{}", runs(&["ls"])));
    let client = harness.client().await;
    let task = client
        .create_task_at(
            AccessLevel::Sandboxed,
            ApprovalMode::NeverAsk,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    let mut subscription = client.subscribe_task(task).await.unwrap();

    client.send_message(task, "go", Vec::new()).await.unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    let answer = the_answer_to(&harness, "perm-1");
    assert_eq!(answer["response"]["response"]["behavior"], "deny");
    let message = answer["response"]["response"]["message"].as_str().unwrap();
    assert!(
        message.contains("outside the Task's Access level"),
        "{message}"
    );
    assert!(message.contains("Never ask"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn every_claude_starts_its_bash_calls_in_its_working_directory() {
    let harness = Harness::start(HANDSHAKE);
    let written = harness.directory.path().join("maintain");
    let scenario = format!(
        "run printf %s \"$CLAUDE_BASH_MAINTAIN_PROJECT_WORKING_DIR\" > '{}'\n{}",
        written.display(),
        runs(&[])
    );
    let (_client, _task, mut subscription) = task_in(&harness, ApprovalMode::Auto, &scenario).await;

    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(fs::read_to_string(written).unwrap(), "1");
}
