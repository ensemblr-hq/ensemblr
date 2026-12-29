//! Durable incoming messages exercised through the daemon client and Bridge HTTP boundary.
#![expect(clippy::unwrap_used, reason = "broken fixtures fail at their boundary")]

use crate::ensemblr::{ANSWER, INIT, RESULT, bridge_state};
use crate::support::ensemblr::FakeEnsemblr;
use crate::support::{Fake, Gate, HANDSHAKE, Harness, OBEYS_THE_INTERRUPT, PATIENCE, eventually};
use concierge_client::{
    Author, Client, EntryKind, TaskListEvent, TaskListSubscription, TaskStatus, Update,
};
use concierge_core::{ApprovalMode, TaskId};
use concierge_protocol::EnsemblrState;
use ensemblr_bridge::{ConciergeMessage, Sender};
use tokio::time::{Duration, sleep, timeout};

/// Returns the legacy run-counter id message for `task`, carrying `text`.
fn message(id: &str, task: TaskId, text: &str) -> ConciergeMessage {
    ConciergeMessage {
        id: id.to_owned(),
        task: Some(task.to_string()),
        task_only: false,
        automatic: false,
        reason: "need_decision".to_owned(),
        message: text.to_owned(),
        sender: Sender {
            workspace_id: "ws-1".to_owned(),
            workspace_name: "Payments".to_owned(),
            project_id: "p-1".to_owned(),
            project_name: "Shop".to_owned(),
            session_id: Some("s-1".to_owned()),
            session_title: Some("Checkout".to_owned()),
        },
    }
}

/// Starts a daemon whose Harness stays busy at `gate` on every launch.
fn busy(ensemblr: &FakeEnsemblr, gate: &Gate) -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}<\n{INIT}{}{ANSWER}{RESULT}", gate.wait()),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    })
}

/// Waits for `task` to record exactly `count` user messages ending in `text`.
async fn received(client: &Client, task: TaskId, text: &str, count: usize) {
    timeout(PATIENCE, async {
        loop {
            let (history, _) = client.attach(task).await.unwrap();
            let actual = history
                .iter()
                .filter(|entry| {
                    matches!(
                        &entry.kind,
                        EntryKind::Message { author: Author::User, text: said, .. }
                            if said.ends_with(text)
                    )
                })
                .count();
            assert!(
                actual <= count,
                "duplicate delivery: {actual} copies of {text:?}"
            );
            if actual == count {
                return;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

/// Waits for `task` on `client` to become idle with no queued messages; returns no value.
async fn idle_and_empty(client: &Client, task: TaskId) {
    timeout(PATIENCE, async {
        loop {
            let (_, updates) = client.attach(task).await.unwrap();
            if updates.state().task.status == TaskStatus::Idle && updates.state().held.is_empty() {
                return;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

/// Starts a busy Task on `client` and returns its id once its Harness answers init.
async fn working(client: &Client) -> TaskId {
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    if subscription.state().task.status != TaskStatus::Working {
        crate::support::updates_until(&mut subscription, |update| {
            matches!(
                update,
                Update::Status {
                    status: TaskStatus::Working
                }
            )
        })
        .await;
    }
    task
}

#[tokio::test(flavor = "multi_thread")]
async fn a_clean_stop_keeps_held_messages_without_a_notice() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    let mut harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = working(&client).await;
    ensemblr.push(message("old-run-1", task, "Survive restart"));
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == "old-run-1" && ack.delivered)
    })
    .await;

    harness.stop().await;
    gate.open();
    harness.restart();
    let client = harness.client().await;
    received(&client, task, "Survive restart", 1).await;
    let (history, _) = client.attach(task).await.unwrap();
    assert!(!history.iter().any(|entry| matches!(
        &entry.kind, EntryKind::Notice { text, .. }
            if text.contains("Ensemblr") && (text.contains("dropped") || text.contains("not sent"))
    )), "{history:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_repeated_message_starts_no_second_turn() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    gate.open();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let report = message("old-run-2", task, "One delivery");
    ensemblr.push_batch(vec![report.clone(), report.clone()]);
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == report.id && ack.delivered)
    })
    .await;
    received(&client, task, "One delivery", 1).await;
    idle_and_empty(&client, task).await;
    let (history, _) = client.attach(task).await.unwrap();
    assert_eq!(history.iter().filter(|entry| matches!(
        &entry.kind, EntryKind::Message { author: Author::User, text, .. } if text.ends_with("One delivery")
    )).count(), 1);
}

/// Reopens a busy Task's store on either side of the HTTP acknowledgement response.
/// `confirmed` selects a completed response; the result must be one persisted delivery.
async fn reopen_at_ack(confirmed: bool) {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    let mut harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = working(&client).await;
    ensemblr.block_acks(true);
    let report = message("legacy-run-3", task, "Durable across acknowledgement");
    ensemblr.push(report.clone());
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == report.id && ack.delivered)
    })
    .await;
    if confirmed {
        let polls = ensemblr.polls();
        ensemblr.block_acks(false);
        ensemblr.push_batch(Vec::new());
        eventually(|| ensemblr.polls() > polls).await;
    }
    harness.stop().await;
    ensemblr.block_acks(false);
    gate.open();
    if !confirmed {
        ensemblr.push(report);
    }
    harness.restart();
    let client = harness.client().await;
    received(&client, task, "Durable across acknowledgement", 1).await;
    let mut updates = client.subscribe_task(task).await.unwrap();
    if updates.state().task.status == TaskStatus::Working {
        crate::support::updates_until(&mut updates, crate::support::turn_finished).await;
    }
    let (history, _) = client.attach(task).await.unwrap();
    assert_eq!(
        history
            .iter()
            .filter(|entry| matches!(
                &entry.kind, EntryKind::Message { author: Author::User, text, .. }
                    if text.ends_with("Durable across acknowledgement")
            ))
            .count(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_before_the_ack_gives_the_message_once() {
    reopen_at_ack(false).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_after_the_ack_still_gives_it() {
    reopen_at_ack(true).await;
}

/// Updates `scope` to give its Ensemblr Connector `setting`, returning no value.
async fn connector(
    client: &Client,
    scope: concierge_client::ConnectorScope,
    setting: concierge_core::ConnectorSetting,
) {
    client
        .set_connectors(
            scope,
            false,
            vec![concierge_client::ConnectorChangeSpec {
                connector: Some("ensemblr".to_owned()),
                setting: Some(setting),
            }],
        )
        .await
        .unwrap();
}

/// Returns the current Bridge report from the public defaults scope.
async fn report(client: &Client) -> concierge_protocol::EnsemblrBridge {
    client
        .connectors(concierge_client::ConnectorScope::Defaults)
        .await
        .unwrap()
        .ensemblr
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_off_bridge_task_refuses_and_stays_picked_then_turning_it_on_delivers() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    gate.open();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    client.set_ensemblr_task(Some(task)).await.unwrap();
    let incoming = ConciergeMessage {
        task: None,
        ..message("legacy-run-4", task, "Unlinked Project report")
    };
    ensemblr.push(incoming.clone());
    eventually(|| {
        ensemblr.acks().iter().any(|ack| {
            ack.id == incoming.id
                && !ack.delivered
                && ack
                    .reason
                    .as_ref()
                    .is_some_and(|reason| reason.contains("Off"))
        })
    })
    .await;
    let off = report(&client).await;
    assert_eq!(off.task, Some(task));
    assert!(off.task_off);
    let (history, updates) = client.attach(task).await.unwrap();
    assert_eq!(updates.state().held, Vec::new());
    assert!(
        !history.iter().any(|entry| matches!(
            &entry.kind,
            EntryKind::Message {
                author: Author::User,
                ..
            }
        )),
        "{history:?}"
    );

    crate::ensemblr::connector_on(&client, task).await;
    assert!(!report(&client).await.task_off);
    ensemblr.push(ConciergeMessage {
        id: "legacy-run-5".to_owned(),
        ..incoming
    });
    received(&client, task, "Unlinked Project report", 1).await;
    assert_eq!(report(&client).await.task, Some(task));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_projects_and_the_default_setting_count() {
    use concierge_client::ConnectorScope;
    use concierge_core::{AccessLevel, ConnectorSetting};
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    gate.open();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let project = client
        .create_project("Inherited", Vec::new())
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            Some(project.id),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    client.set_ensemblr_task(Some(task)).await.unwrap();
    connector(&client, ConnectorScope::Defaults, ConnectorSetting::Allowed).await;
    assert!(!report(&client).await.task_off);
    connector(
        &client,
        ConnectorScope::Project {
            project: project.id,
        },
        ConnectorSetting::Off,
    )
    .await;
    assert!(report(&client).await.task_off);
    let incoming = ConciergeMessage {
        task: None,
        ..message("legacy-run-6", task, "Inherited refusal")
    };
    ensemblr.push(incoming);
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == "legacy-run-6" && !ack.delivered)
    })
    .await;
    connector(
        &client,
        ConnectorScope::Task { task },
        ConnectorSetting::Allowed,
    )
    .await;
    assert!(!report(&client).await.task_off);
    let incoming = ConciergeMessage {
        task: None,
        ..message("legacy-run-7", task, "Task override")
    };
    ensemblr.push(incoming);
    received(&client, task, "Task override", 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_only_message_never_reaches_the_bridge_task() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    gate.open();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let bridge = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    crate::ensemblr::connector_on(&client, bridge).await;
    client.set_ensemblr_task(Some(bridge)).await.unwrap();
    let gone = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    client.archive(gone).await.unwrap();
    let incoming = ConciergeMessage {
        task_only: true,
        ..message("legacy-run-8", gone, "Never reroute")
    };
    ensemblr.push(incoming);
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == "legacy-run-8" && !ack.delivered)
    })
    .await;
    let (history, updates) = client.attach(bridge).await.unwrap();
    assert_eq!(updates.state().held, Vec::new());
    assert!(
        !history.iter().any(|entry| matches!(
            &entry.kind,
            EntryKind::Message {
                author: Author::User,
                ..
            }
        )),
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn it_reconnects_with_an_unchanged_control_file() {
    let ensemblr = FakeEnsemblr::start().await;
    let bytes = std::fs::read(ensemblr.file()).unwrap();
    let gate = Gate::new();
    gate.open();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    eventually(|| ensemblr.open_polls() > 0).await;
    ensemblr.set_online(false);
    timeout(PATIENCE, async {
        while matches!(report(&client).await.state, EnsemblrState::Running) {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    ensemblr.set_online(true);
    bridge_state(&client, EnsemblrState::Running).await;
    ensemblr.push(message(
        "legacy-run-9",
        task,
        "Recovered without file change",
    ));
    received(&client, task, "Recovered without file change", 1).await;
    assert_eq!(std::fs::read(ensemblr.file()).unwrap(), bytes);
}

/// Waits for the public confirmation snapshot to equal `wanted` Task ids.
async fn confirming(client: &Client, wanted: &[TaskId]) {
    timeout(PATIENCE, async {
        while report(client).await.confirming_tasks != wanted {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn disconnect_clears_hint() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    eventually(|| ensemblr.open_polls() > 0).await;
    ensemblr.set_confirming(vec![task.to_string()]);
    confirming(&client, &[task]).await;
    ensemblr.set_online(false);
    confirming(&client, &[]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_with_open_card_releases_before_interrupt() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{}", crate::support::UNTIL_INTERRUPTED),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    crate::ensemblr::connector_on(&client, task).await;
    client
        .set_task_ensemblr_projects(task, vec![crate::support::linked("p-1", "Shop")])
        .await
        .unwrap();
    let mut updates = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    crate::support::updates_until(&mut updates, |update| matches!(update, Update::Text { .. }))
        .await;
    eventually(|| ensemblr.open_polls() > 0).await;
    ensemblr.set_confirming(vec![task.to_string()]);
    confirming(&client, &[task]).await;
    ensemblr.block_releases(true);
    let pid = harness.started()[0];
    let token = harness.ensemblr_tokens().last().unwrap().clone();
    timeout(Duration::from_secs(2), client.interrupt(task))
        .await
        .unwrap_or_else(|_| panic!("an unanswered release must not delay the Harness interrupt"))
        .unwrap();
    eventually(|| ensemblr.releases().contains(&token)).await;
    assert!(crate::support::alive(pid), "Stop keeps the Harness alive");
    assert!(
        harness
            .stdin()
            .iter()
            .any(|line| line["request"]["subtype"] == "interrupt")
    );
    ensemblr.block_releases(false);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_users_stop_drops_them_with_a_notice() {
    let ensemblr = FakeEnsemblr::start().await;
    let mut harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{}", crate::support::UNTIL_INTERRUPTED),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = working(&client).await;
    ensemblr.push(message("legacy-run-10", task, "User chose to drop this"));
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == "legacy-run-10" && ack.delivered)
    })
    .await;
    client.interrupt(task).await.unwrap();
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let (history, updates) = client.attach(task).await.unwrap();
    assert_eq!(updates.state().held, Vec::new());
    assert!(
        history.iter().any(|entry| matches!(
            &entry.kind, EntryKind::Notice { text, .. }
                if text.contains("Ensemblr") && text.contains("User chose to drop this")
        )),
        "{history:?}"
    );
    assert!(!history.iter().any(|entry| matches!(
        &entry.kind, EntryKind::Message { author: Author::User, text, .. }
            if text.ends_with("User chose to drop this")
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_slow_task_delays_only_its_own_messages() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let slow = working(&client).await;
    let fast = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    ensemblr.push_batch(vec![
        message("legacy-run-11", slow, "Wait for slow"),
        message("legacy-run-12", fast, "Fast delivery"),
    ]);
    received(&client, fast, "Fast delivery", 1).await;
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == "legacy-run-12" && ack.delivered)
    })
    .await;
    let (history, _) = client.attach(slow).await.unwrap();
    assert!(!history.iter().any(|entry| matches!(
        &entry.kind, EntryKind::Message { author: Author::User, text, .. } if text.ends_with("Wait for slow")
    )));
    gate.open();
    received(&client, slow, "Wait for slow", 1).await;
}

/// A call of an Ensemblr tool and its failure, as `claude` prints them.
const FAILED_CALL: &str = r#"> {"type":"assistant","message":{"id":"a1","role":"assistant","content":[{"type":"tool_use","id":"bridge-call","name":"mcp__ensemblr__ensemblr_list_projects","input":{}}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"bridge-call","content":"The control token has ended.","is_error":true}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_ensemblr_call_and_a_restart_tell_the_task_once() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    let harness = Harness::with(&Fake {
        scenario: &format!(
            "{HANDSHAKE}<\n{INIT}{FAILED_CALL}{}<\n{ANSWER}{RESULT}",
            gate.wait()
        ),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    crate::ensemblr::connector_on(&client, task).await;
    client
        .set_task_ensemblr_projects(task, vec![crate::support::linked("p-1", "Shop")])
        .await
        .unwrap();
    let mut updates = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    crate::support::updates_until(&mut updates, |update| matches!(
        update, Update::Entry { entry } if matches!(&entry.kind, EntryKind::ToolResult { failed: true, .. })
    )).await;
    ensemblr.rotate_token("fedcba9876543210fedcba9876543210");
    timeout(PATIENCE, async {
        loop {
            let (history, _) = client.attach(task).await.unwrap();
            if history.iter().any(|entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if text.contains("Ensemblr restarted"))) { break; }
            sleep(Duration::from_millis(20)).await;
        }
    }).await.unwrap();
    ensemblr.rotate_token("abcdefabcdefabcdefabcdefabcdefab");
    eventually(|| ensemblr.polled_with("abcdefabcdefabcdefabcdefabcdefab")).await;
    bridge_state(&client, EnsemblrState::Running).await;
    gate.open();
    crate::support::updates_until(&mut updates, crate::support::turn_finished).await;
    let (history, _) = client.attach(task).await.unwrap();
    assert_eq!(history.iter().filter(|entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if text.contains("Ensemblr restarted"))).count(), 1);
    eventually(|| {
        harness
            .stdin()
            .iter()
            .any(|line| line.to_string().contains("Ensemblr restarted"))
    })
    .await;
    assert_eq!(
        harness
            .stdin()
            .iter()
            .filter(|line| line.to_string().contains("Ensemblr restarted"))
            .count(),
        1
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_missed_health_check_is_no_restart_and_stop_still_releases_the_token() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}<\n{INIT}{FAILED_CALL}{OBEYS_THE_INTERRUPT}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    crate::ensemblr::connector_on(&client, task).await;
    client
        .set_task_ensemblr_projects(task, vec![crate::support::linked("p-1", "Shop")])
        .await
        .unwrap();
    let mut updates = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    crate::support::updates_until(&mut updates, |update| matches!(
        update, Update::Entry { entry } if matches!(&entry.kind, EntryKind::ToolResult { failed: true, .. })
    ))
    .await;
    let token = harness.ensemblr_tokens().last().unwrap().clone();
    eventually(|| ensemblr.open_polls() > 0).await;
    ensemblr.set_online(false);
    timeout(PATIENCE, async {
        while matches!(report(&client).await.state, EnsemblrState::Running) {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    ensemblr.set_online(true);
    bridge_state(&client, EnsemblrState::Running).await;
    client.interrupt(task).await.unwrap();
    eventually(|| ensemblr.releases().contains(&token)).await;
    let (history, _) = client.attach(task).await.unwrap();
    assert!(!history.iter().any(|entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if text.contains("Ensemblr restarted"))), "{history:?}");
}

/// Waits, on `list`'s events, until whether Ensemblr's link runs is `running`.
async fn until_running(client: &Client, list: &mut TaskListSubscription, running: bool) {
    timeout(PATIENCE, async {
        while matches!(report(client).await.state, EnsemblrState::Running) != running {
            while !matches!(list.next().await.unwrap(), TaskListEvent::ConnectorsChanged) {}
        }
    })
    .await
    .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_before_ensemblr_answers_again_still_releases_the_token() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}<\n{INIT}{FAILED_CALL}{OBEYS_THE_INTERRUPT}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_running(&client, &mut list, true).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    crate::ensemblr::connector_on(&client, task).await;
    client
        .set_task_ensemblr_projects(task, vec![crate::support::linked("p-1", "Shop")])
        .await
        .unwrap();
    let mut updates = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    crate::support::updates_until(&mut updates, |update| matches!(
        update, Update::Entry { entry } if matches!(&entry.kind, EntryKind::ToolResult { failed: true, .. })
    ))
    .await;
    let token = harness.ensemblr_tokens().last().unwrap().clone();
    ensemblr.fail_health();
    until_running(&client, &mut list, false).await;
    client.interrupt(task).await.unwrap();
    timeout(PATIENCE, ensemblr.released(&token)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_with_the_control_file_gone_releases_the_token() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}<\n{INIT}{FAILED_CALL}{OBEYS_THE_INTERRUPT}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_running(&client, &mut list, true).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    crate::ensemblr::connector_on(&client, task).await;
    client
        .set_task_ensemblr_projects(task, vec![crate::support::linked("p-1", "Shop")])
        .await
        .unwrap();
    let mut updates = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    crate::support::updates_until(&mut updates, |update| matches!(
        update, Update::Entry { entry } if matches!(&entry.kind, EntryKind::ToolResult { failed: true, .. })
    ))
    .await;
    let token = harness.ensemblr_tokens().last().unwrap().clone();
    std::fs::remove_file(ensemblr.file()).unwrap();
    until_running(&client, &mut list, false).await;
    client.interrupt(task).await.unwrap();
    timeout(PATIENCE, ensemblr.released(&token)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_nobody_noticed_says_nothing() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    let harness = busy(&ensemblr, &gate);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = working(&client).await;
    ensemblr.rotate_token("abcdefabcdefabcdefabcdefabcdefab");
    eventually(|| ensemblr.polled_with("abcdefabcdefabcdefabcdefabcdefab")).await;
    bridge_state(&client, EnsemblrState::Running).await;
    gate.open();
    let mut updates = client.subscribe_task(task).await.unwrap();
    if updates.state().task.status == TaskStatus::Working {
        crate::support::updates_until(&mut updates, crate::support::turn_finished).await;
    }
    let (history, _) = client.attach(task).await.unwrap();
    assert!(!history.iter().any(|entry| matches!(&entry.kind, EntryKind::Notice { text, .. } if text.contains("Ensemblr restarted"))));
}
