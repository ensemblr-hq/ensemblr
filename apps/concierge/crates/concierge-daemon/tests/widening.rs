//! Changing what a working Task can do (ADR 0083), driven through
//! `concierge-client` with the fake `claude`: a change that widens it lets
//! the turn finish and takes effect with the next message, one that narrows
//! it stops the turn and says why.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use concierge_client::{
    Client, ConnectorChangeSpec, ConnectorScope, EntryKind, NoticeRemedy, TaskStatus,
    TaskSubscription, TurnOutcome, Update, WaitingChange,
};
use concierge_core::{AccessLevel, ApprovalMode, ConnectorSetting, Grant, TaskId};
use support::{Fake, Gate, HANDSHAKE, Harness, turn_finished, updates_until};

/// What starts a turn: Claude Code's `init`, then the first of the answer.
const BEGIN: &str = r#"> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hel"}},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

/// What ends a turn: the whole answer and the result.
const END: &str = r#"> {"type":"assistant","message":{"id":"m1","content":[{"type":"text","text":"Hello"}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

/// Takes a message, starts answering, waits at `gate`, then ends the turn.
fn gated(gate: &Gate) -> String {
    format!("{HANDSHAKE}<\n{BEGIN}{}{END}", gate.wait())
}

/// After [`BEGIN`], waits for an interrupt and obeys it.
const OBEYS_THE_INTERRUPT: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// Sends `text` to `task` and waits until Claude is answering it.
async fn start_turn(client: &Client, task: TaskId, text: &str) -> TaskSubscription {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Text { .. })
    })
    .await;
    subscription
}

/// Waits until the changes that wait for the turn are `expected`.
async fn until_waiting(subscription: &mut TaskSubscription, expected: &[WaitingChange]) {
    updates_until(
        subscription,
        |update| matches!(update, Update::WaitingChanged { changes } if changes == expected),
    )
    .await;
}

/// Whether any message `claude` was given says `text`.
fn claude_was_told(harness: &Harness, text: &str) -> bool {
    harness
        .stdin()
        .iter()
        .any(|line| line["type"] == "user" && line.to_string().contains(text))
}

/// The notices in `task`'s history, with their remedies.
async fn notices(client: &Client, task: TaskId) -> Vec<(String, Option<NoticeRemedy>)> {
    client
        .history(task, None, 100)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::Notice { text, remedy } => Some((text, remedy)),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_working_task_into_a_project_lets_the_turn_finish() {
    let gate = Gate::new();
    let harness = Harness::start(&gated(&gate));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client.move_task(task.id, Some(project.id)).await.unwrap();

    until_waiting(
        &mut subscription,
        &[WaitingChange::Project {
            project: project.id,
        }],
    )
    .await;
    // Recorded at once, so the sidebar shows it.
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].project, Some(project.id));
    assert_eq!(listed[0].status, TaskStatus::Working);
    gate.open();
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    until_waiting(&mut subscription, &[]).await;
    assert_eq!(harness.started().len(), 1, "claude wasn't stopped");
    assert_eq!(harness.working_directory(), harness.home());

    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert_eq!(harness.started().len(), 2);
    assert_eq!(
        harness.working_directory(),
        harness.project_directory(project.id)
    );
    assert_eq!(notices(&client, task.id).await, Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_written_while_a_widened_turn_runs_waits_for_the_new_claude() {
    let gate = Gate::new();
    let harness = Harness::start(&gated(&gate));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;
    client.move_task(task.id, Some(project.id)).await.unwrap();

    client
        .send_message(task.id, "follow-up", Vec::new())
        .await
        .unwrap();

    assert!(!claude_was_told(&harness, "follow-up"));
    gate.open();
    let first = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        first.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    let second = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        second.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    assert_eq!(harness.started().len(), 2);
    assert_eq!(
        harness.working_directory(),
        harness.project_directory(project.id)
    );
    assert!(claude_was_told(&harness, "follow-up"));
}

#[tokio::test(flavor = "multi_thread")]
async fn raising_the_level_or_switching_on_a_grant_lets_the_turn_finish() {
    let gate = Gate::new();
    let harness = Harness::with(&Fake {
        scenario: &gated(&gate),
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let task = client
        .create_task_at(
            AccessLevel::HomeAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client
        .set_access_level(task.id, AccessLevel::FullAccess)
        .await
        .unwrap();
    client
        .set_grant(task.id, Grant::BrowserControl, true)
        .await
        .unwrap();

    until_waiting(
        &mut subscription,
        &[
            WaitingChange::AccessLevel {
                level: AccessLevel::FullAccess,
            },
            WaitingChange::Grant {
                grant: Grant::BrowserControl,
            },
        ],
    )
    .await;
    gate.open();
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    assert_eq!(harness.started().len(), 1, "claude wasn't stopped");
    client
        .send_message(task.id, "second", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert_eq!(harness.started().len(), 2);
    assert!(
        harness.arguments().contains(&"--chrome".to_owned()),
        "{:?}",
        harness.arguments()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_a_working_task_out_of_its_project_stops_the_turn_and_says_why() {
    let harness = Harness::start(&format!("{HANDSHAKE}<\n{BEGIN}{OBEYS_THE_INTERRUPT}"));
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    client.move_task(task.id, Some(project.id)).await.unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client.move_task(task.id, None).await.unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    assert_eq!(
        notices(&client, task.id).await,
        [(
            "Claude stopped because the Task moved out of its Project.".to_owned(),
            Some(NoticeRemedy::Continue)
        )]
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].project, None);
    assert_eq!(listed[0].status, TaskStatus::Idle);
}

#[tokio::test(flavor = "multi_thread")]
async fn moving_an_idle_task_out_of_its_project_says_nothing() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap();
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    client.move_task(task.id, Some(project.id)).await.unwrap();

    client.move_task(task.id, None).await.unwrap();

    assert_eq!(notices(&client, task.id).await, Vec::new());
}

/// What the Task itself says about the Connector `name`.
fn connector(name: &str, setting: ConnectorSetting) -> ConnectorChangeSpec {
    ConnectorChangeSpec {
        connector: Some(name.to_owned()),
        setting: Some(setting),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn allowing_a_connector_lets_the_turn_finish() {
    let gate = Gate::new();
    let harness = Harness::start(&gated(&gate));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let scope = ConnectorScope::Task { task: task.id };
    client
        .set_connectors(
            scope,
            false,
            vec![connector("linear", ConnectorSetting::Off)],
        )
        .await
        .unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client
        .set_connectors(
            scope,
            false,
            vec![connector("linear", ConnectorSetting::Allowed)],
        )
        .await
        .unwrap();

    until_waiting(&mut subscription, &[WaitingChange::Connectors]).await;
    gate.open();
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Completed
        })
    );
    assert_eq!(harness.started().len(), 1, "claude wasn't stopped");
    assert_eq!(notices(&client, task.id).await, Vec::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn turning_a_connector_off_stops_the_turn_and_says_why() {
    let harness = Harness::start(&format!("{HANDSHAKE}<\n{BEGIN}{OBEYS_THE_INTERRUPT}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = start_turn(&client, task.id, "start").await;

    client
        .set_connectors(
            ConnectorScope::Task { task: task.id },
            false,
            vec![connector("linear", ConnectorSetting::Off)],
        )
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, turn_finished).await;
    assert_eq!(
        updates.last(),
        Some(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        })
    );
    assert_eq!(
        notices(&client, task.id).await,
        [(
            "Claude stopped because the Task's Connectors changed.".to_owned(),
            Some(NoticeRemedy::Continue)
        )]
    );
}
