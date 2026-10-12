//! The warm spare (ADR 0023): a `claude` the daemon starts ahead of the
//! next plain Chat, with the Task id and Scratch that Chat will have,
//! driven through `concierge-client` with the fake `claude` from phase 2.
//! Every process the fake starts is written down, so these tests count
//! starts and check which process got a Task.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs::OpenOptions;
use std::io::Write as _;
use std::process::Command;
use std::time::Duration;

use chrono::TimeDelta;
use concierge_client::{ConnectorChangeSpec, ConnectorScope};
use concierge_core::{ApprovalMode, ConnectorSetting};
use concierge_daemon::WarmSpareSetup;
use support::{Fake, HANDSHAKE, Harness, REPLY, eventually, turn_finished, updates_until};

const HOUR: Duration = Duration::from_secs(3600);

/// A spare that is checked often, so tests don't wait for the usual ten
/// seconds, and otherwise lives for the whole test.
fn spare() -> WarmSpareSetup {
    WarmSpareSetup {
        enabled: true,
        max_age: HOUR,
        check_every: Duration::from_millis(50),
        unused_after: HOUR,
    }
}

fn harness(setup: WarmSpareSetup) -> Harness {
    let scenario = format!("{HANDSHAKE}{REPLY}");
    Harness::with(&Fake {
        scenario: &scenario,
        warm_spare: Some(setup),
        ..Fake::default()
    })
}

/// Waits until `starts` `claude` processes have started and the last has
/// had time to finish its handshake: the daemon takes a spare for a Chat
/// only once it is ready, and never waits for one that is still starting.
/// The wait counts from the `initialize` request, which the fake answers
/// at once, so a slow process start doesn't eat into it.
async fn ready(harness: &Harness, starts: usize) {
    eventually(|| harness.started().len() == starts && initialized(harness) >= starts).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
}

/// How many `initialize` requests the daemon has written to a `claude`.
fn initialized(harness: &Harness) -> usize {
    harness
        .stdin()
        .iter()
        .filter(|line| {
            line["type"] == "control_request" && line["request"]["subtype"] == "initialize"
        })
        .count()
}

/// Whether process `pid` runs. A process that exited and wasn't reaped yet
/// doesn't.
fn alive(pid: u32) -> bool {
    let output = Command::new("ps")
        .args(["-o", "stat=", "-p", &pid.to_string()])
        .output()
        .expect("ps to run");
    let state = String::from_utf8_lossy(&output.stdout);
    let state = state.trim();
    !state.is_empty() && !state.starts_with('Z')
}

fn kill(pid: u32) {
    let status = Command::new("kill")
        .args(["-9", &pid.to_string()])
        .status()
        .expect("kill to run");
    assert!(status.success());
}

/// The Claude Code session id on a recorded command line.
fn session_of(invocation: &str) -> &str {
    let (_, rest) = invocation
        .split_once("--session-id=")
        .expect("a new session's command line");
    rest.split_whitespace().next().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plain_chat_takes_the_spare_with_its_task_id_and_scratch_and_starts_no_claude_of_its_own()
{
    let harness = harness(spare());
    ready(&harness, 1).await;
    let reserved = harness.scratches();
    let spare_pid = harness.started()[0];
    let client = harness.client().await;

    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hi", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(reserved, vec![task.id.to_string()]);
    // The only start since is the next spare.
    eventually(|| harness.started().len() == 2).await;
    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert!(invocations.iter().all(|line| !line.contains("--resume=")));
    assert_ne!(session_of(&invocations[0]), session_of(&invocations[1]));
    assert!(alive(spare_pid));
    let messages = harness.stdin();
    let wrote_hi = messages
        .iter()
        .filter(|line| line["type"] == "user" && line.to_string().contains("\"hi\""))
        .count();
    assert_eq!(wrote_hi, 1, "{messages:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fresh_reservation_follows_each_adoption_and_the_next_chat_takes_it() {
    let harness = harness(spare());
    ready(&harness, 1).await;
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();

    ready(&harness, 2).await;
    assert_eq!(harness.scratches().len(), 2);
    let second_reserved: Vec<String> = harness
        .scratches()
        .into_iter()
        .filter(|name| *name != first.id.to_string())
        .collect();
    let second = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_eq!(second_reserved, vec![second.id.to_string()]);
    assert_ne!(first.id, second.id);
    eventually(|| harness.started().len() == 3).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_spare_follows_the_remembered_approval_mode_and_a_chat_in_it_takes_it() {
    let harness = harness(spare());
    ready(&harness, 1).await;
    let client = harness.client().await;
    let first = client.create_task(ApprovalMode::Ask).await.unwrap();
    ready(&harness, 2).await;

    client
        .set_approval_mode(first.id, ApprovalMode::Auto)
        .await
        .unwrap();

    // The spare started for Ask makes way for one started for Auto, which
    // its prompt names (ADR 0036).
    ready(&harness, 3).await;
    let reserved: Vec<String> = harness
        .scratches()
        .into_iter()
        .filter(|name| *name != first.id.to_string())
        .collect();
    eventually(|| {
        harness
            .try_system_prompt()
            .is_some_and(|prompt| prompt.contains("- Approval mode: Auto."))
    })
    .await;
    let chat = client
        .create_task_with_defaults(None, Vec::new())
        .await
        .unwrap();

    assert_eq!(chat.approval_mode, ApprovalMode::Auto);
    assert_eq!(reserved, vec![chat.id.to_string()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_takes_a_ready_spare_even_while_the_keeper_is_checking_it() {
    // Checked without a pause, so the keeper is nearly always in the
    // middle of a check when a Chat comes.
    let harness = harness(WarmSpareSetup {
        check_every: Duration::ZERO,
        ..spare()
    });
    let client = harness.client().await;
    let mut chats = Vec::new();

    for spares in 1..=10 {
        ready(&harness, spares).await;
        let reserved: Vec<String> = harness
            .scratches()
            .into_iter()
            .filter(|name| !chats.contains(name))
            .collect();
        let chat = client.create_task(ApprovalMode::Ask).await.unwrap();

        assert_eq!(reserved, vec![chat.id.to_string()], "Chat {spares}");
        chats.push(chat.id.to_string());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_that_asks_for_another_mode_leaves_the_spare_for_the_next_chat() {
    let harness = harness(spare());
    ready(&harness, 1).await;
    let spare_pid = harness.started()[0];
    let reserved = harness.scratches();
    let client = harness.client().await;

    let auto = client.create_task(ApprovalMode::Auto).await.unwrap();
    let ask = client.create_task(ApprovalMode::Ask).await.unwrap();

    assert_ne!(reserved, vec![auto.id.to_string()]);
    assert_eq!(reserved, vec![ask.id.to_string()]);
    assert!(alive(spare_pid));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_is_not_a_plain_chat_starts_its_own_claude_and_leaves_the_spare_for_a_chat() {
    let harness = harness(spare());
    ready(&harness, 1).await;
    let reserved = harness.scratches();
    let spare_pid = harness.started()[0];
    let client = harness.client().await;
    let folder = harness.folder("notes");

    let cowork = client
        .create_task_with(ApprovalMode::Ask, None, vec![folder])
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(cowork.id).await.unwrap();
    client
        .send_message(cowork.id, "read the notes", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(harness.started().len(), 2, "its own claude, no replacement");
    assert!(alive(spare_pid));
    assert!(!reserved.contains(&cowork.id.to_string()));
    let chat = client.create_task(ApprovalMode::Ask).await.unwrap();
    assert_eq!(reserved, vec![chat.id.to_string()]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spare_that_died_is_replaced_and_its_scratch_removed() {
    let harness = harness(spare());
    // Ready: a `claude` killed while it starts is a failed start, tried
    // again only after a pause longer than this test waits.
    ready(&harness, 1).await;
    let before = harness.scratches();
    let pid = harness.started()[0];

    kill(pid);
    eventually(|| harness.started().len() == 2).await;
    eventually(|| {
        let now = harness.scratches();
        now.len() == 1 && now != before
    })
    .await;

    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hi", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert!(!before.contains(&task.id.to_string()));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spare_started_from_an_older_claude_is_replaced() {
    let harness = harness(spare());
    eventually(|| harness.started().len() == 1).await;
    let pid = harness.started()[0];

    // An update leaves a different file at the same path.
    let mut claude = OpenOptions::new()
        .append(true)
        .open(harness.directory.path().join("claude"))
        .unwrap();
    writeln!(claude, "# a newer build").unwrap();
    drop(claude);

    eventually(|| harness.started().len() == 2 && !alive(pid)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spare_started_with_other_connectors_than_new_chats_get_is_replaced() {
    let harness = harness(spare());
    ready(&harness, 1).await;
    let pid = harness.started()[0];
    let client = harness.client().await;

    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![ConnectorChangeSpec {
                connector: Some("linear".to_owned()),
                setting: Some(ConnectorSetting::Off),
            }],
        )
        .await
        .unwrap();

    eventually(|| harness.started().len() == 2 && !alive(pid)).await;
    let replacement = harness.invocations().pop().unwrap();
    assert!(
        replacement.contains(r#"{"deniedMcpServers":[{"serverName":"linear"}]}"#),
        "{replacement}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spare_that_grew_old_is_replaced() {
    let harness = harness(WarmSpareSetup {
        max_age: Duration::from_millis(300),
        ..spare()
    });
    eventually(|| harness.started().len() == 1).await;
    let pid = harness.started()[0];

    eventually(|| harness.started().len() >= 2 && !alive(pid)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spare_the_machine_slept_through_is_replaced() {
    let harness = harness(spare());
    ready(&harness, 1).await;
    let pid = harness.started()[0];

    // Ten minutes pass on the wall clock and none on the monotonic one, as
    // over a suspend. The spare's age restarts when its handshake ends, so
    // a suspend that came before that doesn't count: the clock moves on
    // every look, and one lands after it however slow the start was.
    eventually(|| {
        harness.clock.advance(TimeDelta::minutes(10));
        harness.started().len() >= 2 && !alive(pid)
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_nobody_writes_to_lets_go_of_the_spare_and_still_answers_later() {
    let harness = harness(WarmSpareSetup {
        unused_after: Duration::from_millis(300),
        ..spare()
    });
    ready(&harness, 1).await;
    let pid = harness.started()[0];
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    eventually(|| !alive(pid)).await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hi", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_the_daemon_kills_the_spare_and_removes_its_scratch() {
    let mut harness = harness(spare());
    eventually(|| harness.started().len() == 1).await;
    let pid = harness.started()[0];
    assert_eq!(harness.scratches().len(), 1);

    harness.stop().await;

    eventually(|| !alive(pid)).await;
    assert_eq!(harness.scratches(), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scratch_a_crashed_daemon_left_for_its_spare_is_swept_when_the_next_one_starts() {
    let mut harness = harness(spare());
    eventually(|| harness.started().len() == 1).await;
    harness.stop().await;
    // What a daemon killed with a spare running leaves behind.
    let orphan = harness
        .data()
        .join("scratch")
        .join("0190f0e2-6c1e-7b1a-9f00-0000000000aa");
    std::fs::create_dir_all(&orphan).unwrap();

    harness.restart();

    eventually(|| !orphan.exists()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_chat_that_took_the_spare_resumes_under_the_same_session_after_a_restart() {
    let mut harness = harness(spare());
    ready(&harness, 1).await;
    let session = session_of(&harness.invocations()[0]).to_owned();
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hi", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    drop(subscription);
    drop(client);
    harness.stop().await;

    harness.restart();
    let client = harness.client().await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let resumed = format!("--resume={session}");
    let invocations = harness.invocations();
    assert!(
        invocations.iter().any(|line| line.contains(&resumed)),
        "{invocations:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn without_a_spare_no_claude_starts_before_the_first_message() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;

    client.create_task(ApprovalMode::Ask).await.unwrap();
    tokio::time::sleep(Duration::from_millis(500)).await;

    assert_eq!(harness.started(), Vec::<u32>::new());
    assert_eq!(harness.scratches(), Vec::<String>::new());
}
