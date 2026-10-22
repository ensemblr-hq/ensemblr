//! The apps of the user's Codex account as Connectors (ADR 0095), through
//! `concierge-client` with the fake `codex` in `support/fake-codex` listing
//! GitHub and Linear as its apps.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::time::Duration;

use concierge_client::{
    Client, ConnectorChangeSpec, ConnectorInfo, ConnectorScope, ConnectorStatus, ConnectorsReport,
    TaskInfo,
};
use concierge_core::{
    AccessLevel, ApprovalMode, ConnectorKind, ConnectorSetting, Harness as TaskHarness,
};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, turn_finished, updates_until};
use tokio::time::timeout;

fn harness() -> Harness {
    Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        codex_apps: true,
        probe: true,
        ..Fake::default()
    })
}

/// Waits until the defaults list `Codex GitHub`, which the daemon's probe
/// of `codex` puts in the catalog.
async fn listed(client: &Client) -> ConnectorsReport {
    let held = timeout(PATIENCE, async {
        loop {
            let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
            if report.connectors.iter().any(|c| c.name == "Codex GitHub") {
                return report;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    held.unwrap()
}

fn named<'a>(report: &'a ConnectorsReport, name: &str) -> Option<&'a ConnectorInfo> {
    report.connectors.iter().find(|c| c.name == name)
}

async fn codex_task(client: &Client) -> TaskInfo {
    client
        .create_task_on(
            Some(TaskHarness::Codex),
            Some(AccessLevel::FullAccess),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_lists_codexs_apps_as_connectors_once_it_starts_without_a_thread() {
    let harness = harness();
    let client = harness.client().await;

    let report = listed(&client).await;

    let github = named(&report, "Codex GitHub").unwrap();
    assert_eq!(github.kind, ConnectorKind::OnlineService);
    assert_eq!(github.status, ConnectorStatus::Connected);
    let tools: Vec<&str> = github.tools.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(tools, ["get_issue", "list_pulls"]);
    assert!(named(&report, "Codex Linear").is_some());
    // No thread, so no message and no turn.
    let methods: Vec<String> = harness
        .codex_stdin()
        .iter()
        .filter_map(|line| line["method"].as_str().map(str::to_owned))
        .collect();
    assert!(
        methods.contains(&"mcpServerStatus/list".to_owned()),
        "{methods:?}"
    );
    assert!(
        !methods
            .iter()
            .any(|m| m.starts_with("thread/") || m.starts_with("turn/")),
        "{methods:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_starts_its_thread_with_an_app_that_is_off_turned_off_and_every_call_asked() {
    let harness = harness();
    let client = harness.client().await;
    listed(&client).await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![ConnectorChangeSpec {
                connector: Some("Codex GitHub".to_owned()),
                setting: Some(ConnectorSetting::Off),
            }],
        )
        .await
        .unwrap();
    let task = codex_task(&client).await;
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let start = harness
        .codex_stdin()
        .into_iter()
        .find(|line| line["method"] == "thread/start")
        .unwrap();
    let apps = &start["params"]["config"]["apps"];
    assert_eq!(apps["connector_76"]["enabled"], false, "{start}");
    assert_eq!(
        apps["_default"]["default_tools_approval_mode"], "prompt",
        "{start}"
    );
    assert_eq!(
        apps["connector_77"]["default_tools_approval_mode"], "prompt",
        "{start}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_code_tasks_connectors_leave_out_codexs_apps_and_a_codex_tasks_have_them() {
    let harness = harness();
    let client = harness.client().await;
    listed(&client).await;
    let claude = client.create_task(ApprovalMode::Ask).await.unwrap();
    let codex = codex_task(&client).await;

    let for_claude = client
        .connectors(ConnectorScope::Task { task: claude.id })
        .await
        .unwrap();
    let for_codex = client
        .connectors(ConnectorScope::Task { task: codex.id })
        .await
        .unwrap();

    assert!(
        named(&for_claude, "Codex GitHub").is_none(),
        "{for_claude:#?}"
    );
    assert!(
        named(&for_codex, "Codex GitHub").is_some(),
        "{for_codex:#?}"
    );
}
