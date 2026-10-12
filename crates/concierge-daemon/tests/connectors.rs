//! Connectors through `concierge-client` (ADR 0056): what a `claude`
//! reports about its MCP servers, what each scope says about them, and
//! what a Task's `claude` starts with because of it.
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

use std::fs;

use concierge_client::{
    AutomationSpec, Client, ClientError, ConnectorChangeSpec, ConnectorInfo, ConnectorScope,
    ConnectorStatus, ConnectorsReport, FailureKind, NamedConnectorSetting, TaskListEvent,
    TriggerSpec, Update,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, ConnectorKind, ConnectorSetting, ProjectId, TaskId,
};
use support::{
    Fake, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, turn_finished, updates_until,
};
use tokio::time::timeout;

/// What the fake `claude` reports about its MCP servers: an Online service
/// whose URL holds a key, an App on this computer, a Program on this
/// computer that failed, and a claude.ai connector.
const STATUS: &str = r#"{"mcpServers":[{"name":"linear","status":"connected","scope":"user","source":"user","config":{"type":"http","url":"https://mcp.linear.app/mcp?key=secret","headers":{"Authorization":"Bearer token"}},"tools":[{"name":"list_issues","description":"Lists issues","annotations":{"readOnly":true}}]},{"name":"plugin:hm:mailspring","status":"connected","scope":"dynamic","source":"plugin","config":{"type":"http","url":"http://127.0.0.1:2587/mcp"},"tools":[{"name":"send_draft"}]},{"name":"rea","status":"failed","error":"spawn rea ENOENT","scope":"user","source":"user","config":{"type":"stdio","command":"rea","args":["mcp"],"env":{"REA_TOKEN":"x"}}},{"name":"claude.ai Slack","status":"needs-auth","scope":"claudeai","source":"claudeai","config":{"type":"claudeai-proxy","url":"https://mcp.slack.com/mcp","id":"srv"}}]}"#;

/// Reads the message, asks to call Mailspring's `send_draft`, and waits.
const ASKS_MAILSPRING: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"mcp__plugin_hm_mailspring__send_draft","input":{"draft":"d1"},"tool_use_id":"call-1"}}
"#;

fn harness(sandbox: bool) -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{REPLY}"),
        sandbox,
        mcp_status: Some(STATUS),
        ..Fake::default()
    })
}

fn change(connector: Option<&str>, setting: Option<ConnectorSetting>) -> ConnectorChangeSpec {
    ConnectorChangeSpec {
        connector: connector.map(str::to_owned),
        setting,
    }
}

fn named<'a>(report: &'a ConnectorsReport, name: &str) -> &'a ConnectorInfo {
    report
        .connectors
        .iter()
        .find(|connector| connector.name == name)
        .unwrap_or_else(|| panic!("no {name} in {report:#?}"))
}

fn refused_as(error: &ClientError, kind: FailureKind) -> bool {
    matches!(error, ClientError::Daemon(failure) if failure.kind == kind)
}

/// Starts a Task's `claude` at `level` with one message, and waits for its
/// turn to end.
async fn run_task(client: &Client, level: AccessLevel, mode: ApprovalMode) -> TaskId {
    let task = client
        .create_task_at(level, mode, None, Vec::new())
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    task.id
}

/// Waits until the catalog holds the four servers [`STATUS`] reports.
async fn learned(client: &Client) -> ConnectorsReport {
    timeout(PATIENCE, async {
        loop {
            let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
            if report.connectors.len() == 4 {
                return report;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the report in the catalog in time")
}

/// The argument the last `claude` got for `flag`, if any.
fn flag(harness: &Harness, flag: &str) -> Option<String> {
    let prefix = format!("{flag}=");
    harness
        .arguments()
        .iter()
        .find_map(|argument| argument.strip_prefix(&prefix).map(str::to_owned))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claudes_report_of_its_mcp_servers_lands_in_the_connectors() {
    let harness = harness(false);
    let client = harness.client().await;
    let mut list = client.subscribe_task_list().await.unwrap();

    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    let report = learned(&client).await;

    // Sorted by title: linear, mailspring, rea, Slack.
    let names: Vec<&str> = report.connectors.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        ["linear", "plugin:hm:mailspring", "rea", "claude.ai Slack"]
    );
    let linear = named(&report, "linear");
    assert_eq!(linear.kind, ConnectorKind::OnlineService);
    assert_eq!(
        linear.location.as_deref(),
        Some("https://mcp.linear.app/mcp")
    );
    assert_eq!(linear.tools[0].name, "list_issues");
    assert!(linear.tools[0].read_only);
    assert_eq!(
        named(&report, "plugin:hm:mailspring").kind,
        ConnectorKind::AppOnThisComputer
    );
    let rea = named(&report, "rea");
    assert_eq!(rea.kind, ConnectorKind::ProgramOnThisComputer);
    assert_eq!(rea.status, ConnectorStatus::Failed);
    assert_eq!(rea.error.as_deref(), Some("spawn rea ENOENT"));
    assert_eq!(rea.location.as_deref(), Some("rea mcp"));
    let slack = named(&report, "claude.ai Slack");
    assert_eq!(slack.status, ConnectorStatus::NeedsSignIn);
    assert_eq!(slack.location, None);
    assert!(
        report
            .connectors
            .iter()
            .all(|c| c.effective == ConnectorSetting::Allowed)
    );
    let shown = format!("{report:?}");
    assert!(
        !shown.contains("secret") && !shown.contains("Bearer"),
        "{shown}"
    );

    timeout(PATIENCE, async {
        loop {
            if matches!(list.next().await.unwrap(), TaskListEvent::ConnectorsChanged) {
                return;
            }
        }
    })
    .await
    .expect("the Task list to hear the Connectors changed");
}

/// Makes a Project with a Task and an Automation in it, and has the
/// defaults, the Project, the Automation and the Task each say something
/// about Connectors.
async fn every_scope_says_something(client: &Client) -> (ProjectId, TaskId, AutomationId) {
    let project = client.create_project("Mail", Vec::new()).await.unwrap().id;
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            Some(project),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    let automation = client
        .create_automation(AutomationSpec {
            name: "Triage".to_owned(),
            prompt: "Triage the inbox".to_owned(),
            project: Some(project),
            folders: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Auto,
            trigger: TriggerSpec::TerminalCommand,
        })
        .await
        .unwrap()
        .id;
    let said = [
        (
            ConnectorScope::Defaults,
            vec![change(Some("linear"), Some(ConnectorSetting::AskFirst))],
        ),
        (
            ConnectorScope::Project { project },
            vec![change(Some("linear"), Some(ConnectorSetting::Off))],
        ),
        (
            ConnectorScope::Automation { automation },
            vec![
                change(
                    Some("plugin:hm:mailspring"),
                    Some(ConnectorSetting::Allowed),
                ),
                change(None, Some(ConnectorSetting::Off)),
            ],
        ),
        (
            ConnectorScope::Task { task },
            vec![change(None, Some(ConnectorSetting::AskFirst))],
        ),
    ];
    for (scope, changes) in said {
        client.set_connectors(scope, false, changes).await.unwrap();
    }
    (project, task, automation)
}

#[tokio::test(flavor = "multi_thread")]
async fn each_scope_says_its_own_and_a_task_follows_the_most_specific() {
    let harness = harness(false);
    let client = harness.client().await;
    let (project, task, automation) = every_scope_says_something(&client).await;

    let defaults = client.connectors(ConnectorScope::Defaults).await.unwrap();
    assert_eq!(
        defaults.named,
        [NamedConnectorSetting {
            name: "linear".to_owned(),
            setting: ConnectorSetting::AskFirst
        }]
    );
    let automation_scope = client
        .connectors(ConnectorScope::Automation { automation })
        .await
        .unwrap();
    assert_eq!(automation_scope.others, Some(ConnectorSetting::Off));
    let task_scope = client
        .connectors(ConnectorScope::Task { task })
        .await
        .unwrap();
    // The Task says Ask first for every Connector it doesn't name, which
    // wins over its Project turning linear off.
    assert_eq!(task_scope.others, Some(ConnectorSetting::AskFirst));
    assert_eq!(task_scope.named, []);

    // Replacing forgets what the Task said, so its Project decides again.
    client
        .set_connectors(ConnectorScope::Task { task }, true, Vec::new())
        .await
        .unwrap();
    let project_scope = client
        .connectors(ConnectorScope::Project { project })
        .await
        .unwrap();
    assert_eq!(project_scope.named[0].setting, ConnectorSetting::Off);

    // Once the catalog knows linear, the Task's report says what it gets.
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    learned(&client).await;
    let task_scope = client
        .connectors(ConnectorScope::Task { task })
        .await
        .unwrap();
    let linear = named(&task_scope, "linear");
    assert_eq!(linear.default, ConnectorSetting::AskFirst);
    assert_eq!(linear.effective, ConnectorSetting::Off);
    assert_eq!(task_scope.others, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_scope_the_daemon_doesnt_know_and_a_name_no_connector_has_are_refused() {
    let harness = harness(false);
    let client = harness.client().await;
    let project: ProjectId = "0190f0e2-6c1e-7b1a-9f00-00000000beef".parse().unwrap();
    let automation: AutomationId = "0190f0e2-6c1e-7b1a-9f00-00000000cafe".parse().unwrap();
    let task: TaskId = "0190f0e2-6c1e-7b1a-9f00-00000000f00d".parse().unwrap();

    for (scope, kind) in [
        (
            ConnectorScope::Project { project },
            FailureKind::UnknownProject,
        ),
        (
            ConnectorScope::Automation { automation },
            FailureKind::UnknownAutomation,
        ),
        (ConnectorScope::Task { task }, FailureKind::UnknownTask),
    ] {
        let read = client.connectors(scope).await.unwrap_err();
        assert!(refused_as(&read, kind), "{read:?}");
        let set = client
            .set_connectors(
                scope,
                false,
                vec![change(None, Some(ConnectorSetting::Off))],
            )
            .await
            .unwrap_err();
        assert!(refused_as(&set, kind), "{set:?}");
    }
    let invalid = client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(Some("bad\nname"), Some(ConnectorSetting::Off))],
        )
        .await
        .unwrap_err();
    assert!(
        refused_as(&invalid, FailureKind::InvalidRequest),
        "{invalid:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_that_is_off_is_left_out_with_claude_codes_denied_servers() {
    let harness = harness(false);
    let client = harness.client().await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![
                change(Some("plugin:hm:rea"), Some(ConnectorSetting::Off)),
                change(Some("linear"), Some(ConnectorSetting::AskFirst)),
            ],
        )
        .await
        .unwrap();

    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;

    let settings: serde_json::Value =
        serde_json::from_str(&flag(&harness, "--settings").expect("inline settings")).unwrap();
    assert_eq!(
        settings,
        serde_json::json!({
            "deniedMcpServers": [{"serverName": "plugin:hm:rea"}],
            "permissions": {"ask": ["mcp__linear"]},
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_set_to_ask_first_asks_even_in_auto() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{ASKS_MAILSPRING}"),
        ..Fake::default()
    });
    let client = harness.client().await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(
                Some("plugin:hm:mailspring"),
                Some(ConnectorSetting::AskFirst),
            )],
        )
        .await
        .unwrap();
    let task = client.create_task(ApprovalMode::Auto).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "send it", Vec::new())
        .await
        .unwrap();

    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    let Some(Update::PermissionRequested { prompt }) = updates.last() else {
        panic!("{updates:?}");
    };
    assert_eq!(prompt.tool, "mcp__plugin_hm_mailspring__send_draft");
}

/// Whether a sandbox started with `sandbox` reaches `port` on the
/// machine's loopback: bubblewrap hands it to the init after the proxy's,
/// and Seatbelt's profile lets the sandbox connect to it (ADR 0055).
fn forwards(sandbox: &[String], port: &str) -> bool {
    let seatbelt = format!("(remote ip \"localhost:{port}\")");
    sandbox.iter().any(|argument| {
        argument.split(',').any(|forwarded| forwarded == port) || argument.contains(&seatbelt)
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn below_full_access_an_app_is_forwarded_and_what_is_off_still_left_out() {
    let harness = harness(true);
    let client = harness.client().await;
    // A first `claude` fills the catalog.
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    learned(&client).await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(Some("rea"), Some(ConnectorSetting::Off))],
        )
        .await
        .unwrap();

    run_task(&client, AccessLevel::FolderAccess, ApprovalMode::Ask).await;

    let sandbox = harness.sandbox_arguments().expect("a sandboxed claude");
    assert!(forwards(&sandbox, "2587"), "{sandbox:?}");
    // `--settings` names the file where the sandbox shows it; on this side
    // it is in the one sandbox session beside the daemon's socket.
    assert!(flag(&harness, "--settings").is_some());
    let sessions = harness.socket().with_file_name("sandbox");
    let session = fs::read_dir(sessions).unwrap().next().unwrap().unwrap();
    let settings: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(session.path().join("settings.json")).unwrap())
            .unwrap();
    assert_eq!(
        settings["deniedMcpServers"],
        serde_json::json!([{"serverName": "rea"}]),
        "{settings}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn changing_a_tasks_connectors_starts_its_claude_again() {
    let harness = harness(false);
    let client = harness.client().await;
    let task = run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    assert_eq!(harness.started().len(), 1);

    client
        .set_connectors(
            ConnectorScope::Task { task },
            false,
            vec![change(Some("linear"), Some(ConnectorSetting::Off))],
        )
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    eventually(|| harness.started().len() == 2).await;
    let settings = flag(&harness, "--settings").expect("inline settings");
    assert!(settings.contains("\"serverName\":\"linear\""), "{settings}");

    // The same change again changes nothing, so nothing starts again.
    client
        .set_connectors(
            ConnectorScope::Task { task },
            false,
            vec![change(Some("linear"), Some(ConnectorSetting::Off))],
        )
        .await
        .unwrap();
    client
        .send_message(task, "once more", Vec::new())
        .await
        .unwrap();
    assert_eq!(harness.started().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn below_full_access_a_program_runs_on_the_host_in_place_of_the_users() {
    let harness = harness(true);
    let client = harness.client().await;
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    learned(&client).await;

    run_task(&client, AccessLevel::Sandboxed, ApprovalMode::Ask).await;

    let config: serde_json::Value =
        serde_json::from_str(&flag(&harness, "--mcp-config").expect("a server in rea's place"))
            .unwrap();
    let rea = &config["mcpServers"]["rea"];
    assert_eq!(rea["args"][0], "--pipe", "{config}");
    let port = rea["args"][1].as_str().unwrap().to_owned();
    let sandbox = harness.sandbox_arguments().expect("a sandboxed claude");
    assert!(forwards(&sandbox, &port), "{port} in {sandbox:?}");
    // The catalog keeps the user's own definition of it.
    let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
    assert_eq!(named(&report, "rea").location.as_deref(), Some("rea mcp"));
}
