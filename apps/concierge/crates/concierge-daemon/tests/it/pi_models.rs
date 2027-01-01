//! The models the daemon lists again while it runs (ADR 0327): Pi's after each
//! sign-in in its home, the other Harnesses' now and then. Driven through
//! `concierge-client` with the scripted `pi` and the fake `codex`.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use concierge_client::{
    Client, ConnectorChangeSpec, ConnectorScope, HarnessStatus, TaskListEvent,
    TaskListSubscription, TurnOutcome, Update,
};
use concierge_core::{ApprovalMode, ConnectorSetting, Harness as TaskHarness};
use concierge_daemon::WarmSpareSetup;
use tokio::time::{sleep, timeout};

use crate::spare::spare;
use crate::support::{
    Fake, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, pi_task, replies, turn, updates_until,
};

/// Longer than the watch waits before it lists. That nothing more is listed
/// shows only by waiting.
const QUIET: Duration = Duration::from_secs(3);

/// What Pi writes for a sign-in to mistral.
const SIGN_IN: &str = r#"{"mistral":{"type":"api_key","key":"made-up"}}"#;

/// A daemon that lists the models of the scripted `pi`.
fn listing_pi() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        pi: true,
        model_probe: true,
        ..Fake::default()
    })
}

/// The file `name` in the home of `harness`'s `pi`.
fn in_pi_home(harness: &Harness, name: &str) -> PathBuf {
    harness.home().join(".pi/agent").join(name)
}

/// How many times `harness`'s `pi` was started only to list its models.
fn listings(harness: &Harness) -> usize {
    harness
        .pi_starts()
        .iter()
        .filter(|start| start.contains("--no-session"))
        .count()
}

/// The models a new Task on `wanted` is offered, without the "Default" row.
async fn offered(client: &Client, wanted: TaskHarness) -> Vec<String> {
    client
        .new_task_defaults()
        .await
        .unwrap()
        .harness_models
        .into_iter()
        .filter(|listed| listed.harness == wanted)
        .flat_map(|listed| listed.models)
        .map(|model| model.value)
        .filter(|value| value != "default")
        .collect()
}

/// Waits until `list` says the models changed.
async fn models_change(list: &mut TaskListSubscription) {
    timeout(PATIENCE, async {
        while !matches!(list.next().await.unwrap(), TaskListEvent::ModelsChanged) {}
    })
    .await
    .unwrap();
}

/// Waits until a new Task on `wanted` is offered `models`, asking again each
/// time `list` says they changed.
async fn until_offered(
    client: &Client,
    list: &mut TaskListSubscription,
    wanted: TaskHarness,
    models: &[&str],
) {
    while offered(client, wanted).await != models {
        models_change(list).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sign_in_in_pi_reaches_new_tasks_and_the_chat_whose_pi_runs() {
    let harness = listing_pi();
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_offered(&client, &mut list, TaskHarness::Pi, &["fake/pi-fake"]).await;
    let task = pi_task(&client).await;
    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );
    let mut open = client.subscribe_task(task.id).await.unwrap();

    fs::write(in_pi_home(&harness, "auth.json"), SIGN_IN).unwrap();

    let all = ["fake/pi-fake", "mistral/large"];
    until_offered(&client, &mut list, TaskHarness::Pi, &all).await;
    updates_until(&mut open, |update| {
        matches!(update, Update::OptionsChanged { options }
            if options.models.iter().any(|model| model.value == "mistral/large"))
    })
    .await;
    client
        .set_model(task.id, Some("mistral/large".to_owned()))
        .await
        .unwrap();
    assert_eq!(
        turn(&client, task.id, "again").await,
        TurnOutcome::Completed
    );
    assert_eq!(replies(&client, task.id).await, ["hi", "hi"]);
    let starts = harness.pi_starts();
    assert_eq!(
        starts.len() - listings(&harness),
        1,
        "the Chat lost its process: {starts:#?}"
    );
    let shown = client.subscribe_task(task.id).await.unwrap();
    assert!(
        shown
            .state()
            .options
            .models
            .iter()
            .any(|model| model.value == "mistral/large")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn each_change_in_pis_home_is_listed_once_and_a_listing_sets_off_no_other() {
    let harness = listing_pi();
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_offered(&client, &mut list, TaskHarness::Pi, &["fake/pi-fake"]).await;
    sleep(QUIET).await;
    assert_eq!(listings(&harness), 1, "the first listing set off another");

    fs::write(in_pi_home(&harness, "auth.json"), SIGN_IN).unwrap();
    let signed_in = ["fake/pi-fake", "mistral/large"];
    until_offered(&client, &mut list, TaskHarness::Pi, &signed_in).await;
    fs::write(
        in_pi_home(&harness, "models.json"),
        r#"{"providers":{"local":{}}}"#,
    )
    .unwrap();
    let all = ["fake/pi-fake", "mistral/large", "local/tiny"];
    until_offered(&client, &mut list, TaskHarness::Pi, &all).await;
    sleep(QUIET).await;

    assert_eq!(listings(&harness), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_that_follows_pis_home_stops_without_waiting_for_its_store() {
    let mut harness = listing_pi();
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_offered(&client, &mut list, TaskHarness::Pi, &["fake/pi-fake"]).await;

    let stopping = Instant::now();
    harness.stop().await;

    assert!(
        stopping.elapsed() < Duration::from_secs(10),
        "a task held the store until its grace was over"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pi_with_no_provider_is_ready_after_a_sign_in() {
    let mut harness = listing_pi();
    harness.stop().await;
    fs::write(harness.directory.path().join("pi-no-models"), "").unwrap();
    for file in ["concierge.db", "concierge.db-wal", "concierge.db-shm"] {
        let _not_there = fs::remove_file(harness.data().join(file));
    }
    harness.restart();
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    eventually(|| {
        fs::read_to_string(in_pi_home(&harness, "auth.json")).is_ok_and(|held| held == "{}")
    })
    .await;

    fs::write(in_pi_home(&harness, "auth.json"), SIGN_IN).unwrap();
    until_offered(&client, &mut list, TaskHarness::Pi, &["mistral/large"]).await;

    let setup = client.diagnostics().await.unwrap().harnesses;
    let pi = setup
        .iter()
        .find(|check| check.harness == TaskHarness::Pi)
        .unwrap();
    assert_eq!(pi.status, HarnessStatus::Ready);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_listing_that_fails_leaves_the_last_list() {
    let harness = listing_pi();
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_offered(&client, &mut list, TaskHarness::Pi, &["fake/pi-fake"]).await;
    let broken = harness.directory.path().join("pi-broken");

    fs::write(&broken, "").unwrap();
    fs::write(in_pi_home(&harness, "auth.json"), SIGN_IN).unwrap();
    eventually(|| listings(&harness) == 2).await;
    sleep(QUIET).await;
    assert_eq!(offered(&client, TaskHarness::Pi).await, ["fake/pi-fake"]);

    fs::remove_file(&broken).unwrap();
    fs::write(
        in_pi_home(&harness, "models.json"),
        r#"{"providers":{"local":{}}}"#,
    )
    .unwrap();
    let all = ["fake/pi-fake", "mistral/large", "local/tiny"];
    until_offered(&client, &mut list, TaskHarness::Pi, &all).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn codexs_models_are_listed_again_now_and_then() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        model_probe: true,
        relist_every: Some(Duration::from_millis(200)),
        ..Fake::default()
    });
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    eventually(|| {
        harness
            .codex_stdin()
            .iter()
            .any(|line| line["method"] == "model/list")
    })
    .await;

    fs::write(
        harness.directory.path().join("codex-models"),
        r#"[{"id":"gpt-sol","displayName":"Sol","isDefault":true}]"#,
    )
    .unwrap();

    until_offered(&client, &mut list, TaskHarness::Codex, &["gpt-sol"]).await;
}

/// What a `claude` answers the handshake with when it offers `models`, then
/// its reply to a message.
fn offering(models: &[&str]) -> String {
    let models: Vec<String> = models
        .iter()
        .map(|model| format!(r#"{{"value":"{model}","displayName":"{model}","description":""}}"#))
        .collect();
    let answer = format!(
        r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"{{{{request_id}}}}","response":{{"models":[{}]}}}}}}"#,
        models.join(",")
    );
    format!("<\n> {answer}\n{REPLY}")
}

#[tokio::test(flavor = "multi_thread")]
async fn an_open_claude_code_chat_follows_what_a_newer_warm_spare_lists() {
    let harness = Harness::with(&Fake {
        scenario: &offering(&["opus"]),
        warm_spare: Some(WarmSpareSetup {
            max_age: Duration::from_secs(1),
            ..spare()
        }),
        ..Fake::default()
    });
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_offered(&client, &mut list, TaskHarness::ClaudeCode, &["opus"]).await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    assert_eq!(
        turn(&client, task.id, "hello").await,
        TurnOutcome::Completed
    );
    let mut open = client.subscribe_task(task.id).await.unwrap();

    harness.play(&offering(&["opus", "brandnew"]));

    updates_until(&mut open, |update| {
        matches!(update, Update::OptionsChanged { options }
            if options.models.iter().any(|model| model.value == "brandnew"))
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn claude_codes_models_are_listed_now_and_then_without_a_warm_spare() {
    let harness = Harness::with(&Fake {
        scenario: &offering(&["opus"]),
        model_probe: true,
        relist_every: Some(Duration::from_millis(200)),
        ..Fake::default()
    });
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();
    until_offered(&client, &mut list, TaskHarness::ClaudeCode, &["opus"]).await;

    harness.play(&offering(&["opus", "brandnew"]));

    let all = ["opus", "brandnew"];
    until_offered(&client, &mut list, TaskHarness::ClaudeCode, &all).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_that_is_off_stays_off_while_claude_codes_models_are_listed() {
    let harness = Harness::with(&Fake {
        scenario: &offering(&["opus"]),
        model_probe: true,
        relist_every: Some(Duration::from_millis(200)),
        ..Fake::default()
    });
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
    let under_way = harness.started().len() + 1;

    eventually(|| harness.started().len() > under_way + 1).await;

    let listings = harness.invocations().split_off(under_way);
    assert!(
        listings
            .iter()
            .all(|listing| listing.contains(r#""deniedMcpServers":[{"serverName":"linear"}]"#)),
        "{listings:#?}"
    );
}
