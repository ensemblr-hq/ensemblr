//! Connectors through `concierge-client` (ADR 0056): what a `claude`
//! reports about its MCP servers, what each scope says about them, and
//! what a Task's `claude` starts with because of it.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::approval::{INIT, RESULT, asked, until_asked};
use crate::gate::{hook, hooked, native, turn};
use crate::support::refused_as;
use crate::support::say;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use crate::support::{
    Fake, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, turn_finished, updates_until,
};
use concierge_client::{
    AutomationSpec, ClaudeStatus, Client, ConnectorChangeSpec, ConnectorInfo, ConnectorScope,
    ConnectorStatus, ConnectorsReport, EntryKind, FailureKind, NamedConnectorSetting,
    PermissionAnswer, PermissionPrompt, TaskListEvent, TaskSubscription, TriggerSpec, Update,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AskReason, AutomationId, ConnectorKind, ConnectorSetting,
    FolderMode, ProjectId, TaskId,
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

/// Creates a Task through `client` at `level` and `mode`, sends its `claude`
/// one message, waits for the turn to end and returns the Task's ID.
async fn run_task(client: &Client, level: AccessLevel, mode: ApprovalMode) -> TaskId {
    let task = client
        .create_task_at(level, mode, None, Vec::new())
        .await
        .unwrap();
    say(client, task.id, "hello").await;
    task.id
}

/// Waits until the catalog holds the four servers [`STATUS`] reports.
async fn learned(client: &Client) -> ConnectorsReport {
    holding(client, 4).await
}

/// Waits until the defaults' report lists `count` Connectors.
async fn holding(client: &Client, count: usize) -> ConnectorsReport {
    let held = timeout(PATIENCE, async {
        loop {
            let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
            if report.connectors.len() == count {
                return report;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await;
    if let Ok(report) = held {
        return report;
    }
    let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
    panic!("the catalog doesn't hold {count} Connectors in time: {report:#?}")
}

/// The one sandbox session beside the daemon's socket, as the daemon sees
/// it.
fn session(harness: &Harness) -> PathBuf {
    let sessions = harness.socket().with_file_name("sandbox");
    fs::read_dir(sessions)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
}

/// The Claude Code settings the one sandboxed `claude` started with.
fn sandbox_settings(harness: &Harness) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(session(harness).join("settings.json")).unwrap())
        .unwrap()
}

/// The argument the last `claude` got for `flag`, if any.
fn flag(harness: &Harness, flag: &str) -> Option<String> {
    let prefix = format!("{flag}=");
    harness
        .arguments()
        .iter()
        .find_map(|argument| argument.strip_prefix(&prefix).map(str::to_owned))
}

/// The file the last `claude` was given with the servers that stand for the
/// Programs the daemon hosts, if it hosts any.
fn hosting(harness: &Harness) -> Option<String> {
    harness
        .arguments()
        .iter()
        .filter_map(|argument| argument.strip_prefix("--mcp-config="))
        .find(|config| !config.starts_with('{'))
        .map(str::to_owned)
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

/// Makes a Project with a Task and an Automation in it through `client`, and
/// has the defaults, the Project, the Automation and the Task each say
/// something about Connectors. Returns the Project, Task and Automation IDs,
/// in that order.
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
            access: AccessLevel::FullAccess,
            ..triage(Some(project))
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
            "autoMemoryEnabled": false,
            "env": {"CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1"},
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
    let settings = sandbox_settings(&harness);
    assert_eq!(
        settings["deniedMcpServers"],
        serde_json::json!([{"serverName": "rea"}]),
        "{settings}"
    );
}

/// The same change again changes nothing, so nothing starts again.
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
    say(&client, task, "again").await;

    eventually(|| harness.started().len() == 2).await;
    let settings = flag(&harness, "--settings").expect("inline settings");
    assert!(settings.contains("\"serverName\":\"linear\""), "{settings}");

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

    // `--mcp-config` names a file the sandbox shows, never the servers
    // themselves: their tokens stay off the command line.
    let given = hosting(&harness).expect("a server in rea's place");
    assert!(given.ends_with("/mcp.json"), "{given}");
    let file = session(&harness).join("mcp.json");
    assert_eq!(
        fs::metadata(&file).unwrap().permissions().mode() & 0o777,
        0o600
    );
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let rea = &config["mcpServers"]["rea"];
    assert_eq!(rea["args"][0], "--pipe", "{config}");
    let token = rea["env"]["CONCIERGE_PIPE_TOKEN"].as_str().unwrap();
    assert!(
        !harness
            .invocations()
            .iter()
            .any(|line| line.contains(token))
    );
    let port = rea["args"][1].as_str().unwrap().to_owned();
    let sandbox = harness.sandbox_arguments().expect("a sandboxed claude");
    assert!(forwards(&sandbox, &port), "{port} in {sandbox:?}");
    // The catalog keeps the user's own definition of it.
    let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
    assert_eq!(named(&report, "rea").location.as_deref(), Some("rea mcp"));
}

/// The sandbox that keeps the Folder read only would keep Apple Events
/// from rea too, so rea runs on the host and the init pipes to it there.
///
/// This sandbox shows the file system where it is, so the init too.
#[tokio::test(flavor = "multi_thread")]
async fn at_full_access_with_a_read_only_folder_a_program_runs_on_the_host() {
    let harness = harness(true);
    let client = harness.client().await;
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    learned(&client).await;
    let photos = harness.directory.path().join("Photos");
    fs::create_dir(&photos).unwrap();
    let task = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    client
        .attach_folder_as(
            task.id,
            &fs::canonicalize(&photos).unwrap(),
            FolderMode::ReadOnly,
        )
        .await
        .unwrap();
    say(&client, task.id, "hello").await;

    assert!(
        harness.sandbox_arguments().is_some(),
        "an unsandboxed claude"
    );
    let given = hosting(&harness).expect("a server in rea's place");
    let config: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(given).unwrap()).unwrap();
    let rea = &config["mcpServers"]["rea"];
    assert_eq!(rea["args"][0], "--pipe", "{config}");
    assert_eq!(rea["command"], "/nowhere/init", "{config}");
}

#[tokio::test(flavor = "multi_thread")]
async fn below_full_access_a_program_that_asks_first_stays_in_the_sandbox_and_asks() {
    let harness = harness(true);
    let client = harness.client().await;
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    learned(&client).await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(Some("rea"), Some(ConnectorSetting::AskFirst))],
        )
        .await
        .unwrap();

    run_task(&client, AccessLevel::Sandboxed, ApprovalMode::Ask).await;

    // Nothing runs it on the host: anything in the sandbox could reach it
    // there without the question.
    assert_eq!(hosting(&harness), None);
    let settings = sandbox_settings(&harness);
    let ask = settings["permissions"]["ask"].as_array().unwrap();
    assert!(ask.contains(&serde_json::json!("mcp__rea")), "{settings}");
}

/// Reads the message, then a Subagent asks to call Mailspring's
/// `send_draft`, and waits.
const SUBAGENT_ASKS_MAILSPRING: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"mcp__plugin_hm_mailspring__send_draft","input":{"draft":"d1"},"tool_use_id":"call-1","agent_id":"a1"}}
"#;

/// A Task in Auto whose defaults set Mailspring to Ask first, with its
/// `claude` playing `scenario`, sent one message, and the permission
/// prompt it gets.
async fn asked_first(
    scenario: &str,
) -> (Harness, Client, TaskId, TaskSubscription, PermissionPrompt) {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{scenario}"),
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
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "send it", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    let Some(Update::PermissionRequested { prompt }) = updates.last().cloned() else {
        panic!("{updates:?}");
    };
    (harness, client, task, subscription, prompt)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_subagents_call_to_a_connector_set_to_ask_first_asks_even_in_auto() {
    let (_harness, _client, _task, _subscription, prompt) =
        asked_first(SUBAGENT_ASKS_MAILSPRING).await;

    assert_eq!(prompt.tool, "mcp__plugin_hm_mailspring__send_draft");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ask_first_prompt_keeps_waiting_when_the_task_switches_to_auto() {
    let (harness, client, task, _subscription, prompt) = asked_first(ASKS_MAILSPRING).await;

    client
        .set_approval_mode(task, ApprovalMode::Ask)
        .await
        .unwrap();
    client
        .set_approval_mode(task, ApprovalMode::Auto)
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;

    let answered = |harness: &Harness| {
        harness
            .stdin()
            .iter()
            .filter(|line| {
                line["type"] == "control_response"
                    && line["response"]["request_id"] == prompt.request.as_str()
            })
            .count()
    };
    assert_eq!(answered(&harness), 0, "the switch answered it");
    // It is still the user's to answer.
    client
        .answer_permission(task, prompt.request.clone(), PermissionAnswer::Allow)
        .await
        .unwrap();
    eventually(|| answered(&harness) == 1).await;
}

/// What a `claude` in a Project's directory reports: a server of that
/// directory's own `.mcp.json`, and one of the user's.
const PROJECT_STATUS: &str = r#"{"mcpServers":[{"name":"ledger","status":"connected","scope":"project","source":"project","config":{"type":"http","url":"https://ledger.example.com/mcp"},"tools":[]},{"name":"linear","status":"connected","scope":"user","source":"user","config":{"type":"http","url":"https://mcp.linear.app/mcp"},"tools":[]}]}"#;

fn names(report: &ConnectorsReport) -> Vec<&str> {
    report
        .connectors
        .iter()
        .map(|connector| connector.name.as_str())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_projects_own_connector_shows_only_where_its_tasks_run() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        mcp_status: Some(PROJECT_STATUS),
        ..Fake::default()
    });
    let client = harness.client().await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap().id;
    let inside = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            Some(project),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    say(&client, inside, "hello").await;
    holding(&client, 2).await;
    let outside = client
        .create_task_at(AccessLevel::FullAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap()
        .id;
    let spec = |project| AutomationSpec {
        name: "Ledger".to_owned(),
        prompt: "Balance it".to_owned(),
        access: AccessLevel::FullAccess,
        ..triage(project)
    };
    let in_project = client
        .create_automation(spec(Some(project)))
        .await
        .unwrap()
        .id;
    let anywhere = client
        .create_automation(AutomationSpec {
            name: "Anywhere".to_owned(),
            ..spec(None)
        })
        .await
        .unwrap()
        .id;

    let report = |scope| {
        let client = &client;
        async move { client.connectors(scope).await.unwrap() }
    };
    let both = ["ledger", "linear"];
    assert_eq!(names(&report(ConnectorScope::Defaults).await), both);
    assert_eq!(
        names(&report(ConnectorScope::Project { project }).await),
        both
    );
    assert_eq!(
        names(&report(ConnectorScope::Task { task: inside }).await),
        both
    );
    assert_eq!(
        names(
            &report(ConnectorScope::Automation {
                automation: in_project
            })
            .await
        ),
        both
    );
    assert_eq!(
        names(&report(ConnectorScope::Task { task: outside }).await),
        ["linear"]
    );
    assert_eq!(
        names(
            &report(ConnectorScope::Automation {
                automation: anywhere
            })
            .await
        ),
        ["linear"]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_daemon_probes_claude_codes_mcp_servers_once_it_starts_without_a_message() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        mcp_status: Some(STATUS),
        probe: true,
        ..Fake::default()
    });
    let client = harness.client().await;

    let report = learned(&client).await;

    assert_eq!(named(&report, "rea").location.as_deref(), Some("rea mcp"));
    // In the home directory, with nothing of a Task's, and no message.
    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 1, "{invocations:?}");
    assert!(!invocations[0].contains("--append-system-prompt"));
    assert!(!invocations[0].contains("--mcp-config"));
    assert_eq!(harness.probe_directory(), harness.home());
    assert!(
        !harness.stdin().iter().any(|line| line["type"] == "user"),
        "the probe sent a message"
    );
}

/// How many probes the fake `claude` has played: the sessions started
/// without a Task's system prompt.
fn probes(harness: &Harness) -> usize {
    harness
        .invocations()
        .iter()
        .filter(|line| !line.contains("--append-system-prompt"))
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_in_its_scratch_isnt_probed_again_right_after_the_home_directory() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{REPLY}"),
        sandbox: true,
        mcp_status: Some(STATUS),
        probe: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    learned(&client).await;
    assert_eq!(probes(&harness), 1);

    // A Scratch holds nothing of the user's: it is probed as the home
    // directory, which the start probed a moment ago.
    run_task(&client, AccessLevel::Sandboxed, ApprovalMode::Ask).await;
    // A Task at Full access hosts nothing, and probes nothing either.
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(probes(&harness), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_in_its_scratch_with_hosted_programs_probes_the_home_directory() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{REPLY}"),
        sandbox: true,
        mcp_status: Some(STATUS),
        probe: true,
        logged_out: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    // Signed out, the start probes nothing. Signed in, with no check of
    // Claude Code's setup since, a Task's `claude` fills the catalog. The
    // start's check is the first run of a new fake `claude`, which macOS
    // scans first: no fixed wait is sure to outlast it.
    eventually(|| harness.auth_checks() > 0).await;
    harness.sign_in();
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    learned(&client).await;
    assert_eq!(probes(&harness), 0);

    run_task(&client, AccessLevel::Sandboxed, ApprovalMode::Ask).await;

    eventually(|| probes(&harness) == 1).await;
    assert_eq!(harness.probe_directory(), harness.home());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_probe_skipped_while_claude_code_was_signed_out_runs_once_it_is_signed_in() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        mcp_status: Some(STATUS),
        probe: true,
        logged_out: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let pause = || tokio::time::sleep(std::time::Duration::from_millis(300));
    // The start's check found it signed out, however long it took.
    eventually(|| harness.auth_checks() > 0).await;
    assert_eq!(
        client.check_setup().await.unwrap().claude.status,
        ClaudeStatus::LoggedOut
    );
    pause().await;
    assert_eq!(probes(&harness), 0);

    harness.sign_in();
    assert_eq!(
        client.check_setup().await.unwrap().claude.status,
        ClaudeStatus::Ready
    );

    let report = learned(&client).await;
    assert_eq!(named(&report, "rea").location.as_deref(), Some("rea mcp"));
    assert_eq!(probes(&harness), 1);
    assert_eq!(harness.probe_directory(), harness.home());
    // Only the first check that finds it signed in probes.
    client.check_setup().await.unwrap();
    pause().await;
    assert_eq!(probes(&harness), 1);
}

/// [`REPLY`], after which the `claude` reads nothing for two seconds: the
/// `mcp_status` its turn's start asked waits that long for an answer.
fn slow_reply() -> String {
    format!("{REPLY}sleep 2\n")
}

/// rea is Off by default but Allowed in the Project, so its Tasks host
/// it while the defaults' probe leaves it out.
///
/// Its `claude` hasn't answered yet, so nothing else starts beside it.
///
/// The probe starts rea, which the defaults turn off, as the Task did:
/// it leaves nothing out. The Task's own `--settings` names its file.
#[tokio::test(flavor = "multi_thread")]
async fn the_probe_after_a_launch_waits_for_its_answer_and_starts_what_it_hosted() {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{}", slow_reply()),
        sandbox: true,
        mcp_status: Some(STATUS),
        probe: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    learned(&client).await;
    assert_eq!(probes(&harness), 1);
    let project = client
        .create_project("Reverse", Vec::new())
        .await
        .unwrap()
        .id;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(Some("rea"), Some(ConnectorSetting::Off))],
        )
        .await
        .unwrap();
    client
        .set_connectors(
            ConnectorScope::Project { project },
            false,
            vec![change(Some("rea"), Some(ConnectorSetting::Allowed))],
        )
        .await
        .unwrap();
    let task = client
        .create_task_at(
            AccessLevel::Sandboxed,
            ApprovalMode::Ask,
            Some(project),
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    say(&client, task, "hello").await;
    assert!(hosting(&harness).is_some(), "rea isn't hosted");

    assert_eq!(probes(&harness), 1);

    eventually(|| probes(&harness) == 2).await;
    eventually(|| flag(&harness, "--settings").is_none()).await;
    assert_eq!(
        harness.probe_directory(),
        harness.project_directory(project)
    );
}

/// What Claude Code says of the call once its request is refused, and the
/// end of the turn.
const REFUSED_RESULT: &str = r#"<
> {"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":"call-2","content":"The Connector is off.","is_error":true}]},"session_id":"{{session_id}}","parent_tool_use_id":null}
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;

/// Reads the message, starts a turn a second later, once the `mcp_status`
/// answer is in, and asks to call `tool`. Once answered, the call's result
/// is an error and the turn ends.
fn calls(tool: &str) -> String {
    format!(
        "<\nsleep 1\n> {{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{{{session_id}}}}\"}}\n> {{\"type\":\"control_request\",\"request_id\":\"perm-2\",\"request\":{{\"subtype\":\"can_use_tool\",\"tool_name\":\"{tool}\",\"input\":{{}},\"tool_use_id\":\"call-2\"}}}}\n{REFUSED_RESULT}"
    )
}

/// A Task in Auto whose defaults say `others` for every Connector they
/// don't name, with a catalog that knows none yet. Its `claude` reports
/// [`STATUS`] after its first turn, then asks to call `tool`.
async fn new_to_its_claude(
    others: ConnectorSetting,
    tool: &str,
    mode: ApprovalMode,
) -> (Harness, Client, TaskId, TaskSubscription) {
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{}", calls(tool)),
        mcp_status: Some(STATUS),
        ..Fake::default()
    });
    let client = harness.client().await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(None, Some(others))],
        )
        .await
        .unwrap();
    let task = client.create_task(mode).await.unwrap().id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    learned(&client).await;
    client
        .send_message(task, "now call it", Vec::new())
        .await
        .unwrap();
    (harness, client, task, subscription)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_new_to_a_tasks_claude_that_is_off_for_the_task_is_refused() {
    let (harness, client, task, mut subscription) = new_to_its_claude(
        ConnectorSetting::Off,
        "mcp__linear__list_issues",
        ApprovalMode::Auto,
    )
    .await;

    let refused = |harness: &Harness| {
        harness.stdin().iter().any(|line| {
            line["type"] == "control_response"
                && line["response"]["request_id"] == "perm-2"
                && line["response"]["response"]["behavior"] == "deny"
                && line["response"]["response"]["message"]
                    .as_str()
                    .is_some_and(|message| message.contains("\"linear\" is off for this Task"))
        })
    };
    eventually(|| refused(&harness)).await;
    // The call never ran: its result records as refused, not as failed.
    updates_until(&mut subscription, turn_finished).await;
    let history = client.history(task, None, 100).await.unwrap().entries;
    let result = history.iter().find_map(|entry| match &entry.kind {
        EntryKind::ToolResult {
            call,
            failed,
            refused,
            ..
        } if call == "call-2" => Some((*failed, *refused)),
        _ => None,
    });
    assert_eq!(result, Some((true, true)), "{history:?}");

    // The catalog knows it now, so the next `claude` leaves it out.
    run_task(&client, AccessLevel::FullAccess, ApprovalMode::Ask).await;
    let settings = flag(&harness, "--settings").expect("inline settings");
    assert!(settings.contains("\"serverName\":\"linear\""), "{settings}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_new_to_a_tasks_claude_that_asks_first_asks_even_in_auto_and_never_ask() {
    for mode in [ApprovalMode::Auto, ApprovalMode::NeverAsk] {
        let (_harness, _client, _task, mut subscription) = new_to_its_claude(
            ConnectorSetting::AskFirst,
            "mcp__plugin_hm_mailspring__send_draft",
            mode,
        )
        .await;

        let updates = updates_until(&mut subscription, |update| {
            matches!(update, Update::PermissionRequested { .. })
        })
        .await;
        let Some(Update::PermissionRequested { prompt }) = updates.last() else {
            panic!("{updates:?}");
        };
        assert_eq!(prompt.tool, "mcp__plugin_hm_mailspring__send_draft");
        // It says why, and names the Connector.
        assert_eq!(prompt.why, AskReason::ConnectorAsksFirst, "{mode}");
        assert_eq!(prompt.trigger.as_deref(), Some("mailspring"), "{mode}");
        assert_eq!(prompt.allow_for_task, None, "{mode}");
    }
}

fn triage(project: Option<ProjectId>) -> AutomationSpec {
    AutomationSpec {
        name: "Triage".to_owned(),
        prompt: "Triage the inbox".to_owned(),
        project,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::Sandboxed,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::TerminalCommand,
        machines: None,
    }
}

/// An update without Connectors keeps them; one with them replaces what the
/// Automation said.
#[tokio::test(flavor = "multi_thread")]
async fn an_automation_is_created_and_updated_with_its_connectors_in_one_request() {
    let harness = harness(false);
    let client = harness.client().await;
    let limited = vec![
        change(
            Some("plugin:hm:mailspring"),
            Some(ConnectorSetting::Allowed),
        ),
        change(None, Some(ConnectorSetting::Off)),
    ];

    let automation = client
        .create_automation_in(triage(None), Some(limited), None)
        .await
        .unwrap()
        .id;
    let scope = ConnectorScope::Automation { automation };
    let said = client.connectors(scope).await.unwrap();
    assert_eq!(
        said.named,
        [NamedConnectorSetting {
            name: "plugin:hm:mailspring".to_owned(),
            setting: ConnectorSetting::Allowed,
        }]
    );
    assert_eq!(said.others, Some(ConnectorSetting::Off));

    client
        .update_automation(automation, triage(None))
        .await
        .unwrap();
    assert_eq!(client.connectors(scope).await.unwrap(), said);

    client
        .update_automation_with_connectors(
            automation,
            triage(None),
            vec![change(Some("linear"), Some(ConnectorSetting::AskFirst))],
        )
        .await
        .unwrap();
    let replaced = client.connectors(scope).await.unwrap();
    assert_eq!(
        replaced.named,
        [NamedConnectorSetting {
            name: "linear".to_owned(),
            setting: ConnectorSetting::AskFirst,
        }]
    );
    assert_eq!(replaced.others, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_with_a_name_no_connector_can_have_is_not_made_or_changed() {
    let harness = harness(false);
    let client = harness.client().await;
    let invalid = || vec![change(Some("bad\nname"), Some(ConnectorSetting::Off))];

    let created = client
        .create_automation_in(triage(None), Some(invalid()), None)
        .await
        .unwrap_err();

    assert!(
        refused_as(&created, FailureKind::InvalidRequest),
        "{created:?}"
    );
    assert_eq!(client.list_automations().await.unwrap(), []);

    let automation = client.create_automation(triage(None)).await.unwrap();
    let renamed = AutomationSpec {
        name: "Renamed".to_owned(),
        ..triage(None)
    };
    let updated = client
        .update_automation_with_connectors(automation.id, renamed, invalid())
        .await
        .unwrap_err();
    assert!(
        refused_as(&updated, FailureKind::InvalidRequest),
        "{updated:?}"
    );
    assert_eq!(
        client.list_automations().await.unwrap()[0].spec.name,
        automation.spec.name
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_set_to_ask_first_asks_once_at_the_hook_even_in_never_ask() {
    let tool = "mcp__plugin_hm_mailspring__send_draft";
    let input = serde_json::json!({"draft": "d1"});
    let scenario = turn(&[hook(1, tool, &input), native(1, tool, &input)]);
    let harness = Harness::start(HANDSHAKE);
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
    let task = client.create_task(ApprovalMode::NeverAsk).await.unwrap().id;
    harness.play(&format!("{HANDSHAKE}{scenario}"));
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "send it", Vec::new())
        .await
        .unwrap();

    until_asked(&mut subscription, "hook-1").await;
    client
        .answer_permission(task, "hook-1", PermissionAnswer::Allow)
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert_eq!(hooked(&harness, 1), "continue");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connector_that_is_off_is_refused_at_the_hook() {
    let call = hook(2, "mcp__linear__list_issues", &serde_json::json!({}));
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}<\nsleep 1\n{INIT}\n{call}{RESULT}\n"),
        mcp_status: Some(STATUS),
        ..Fake::default()
    });
    let client = harness.client().await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(None, Some(ConnectorSetting::Off))],
        )
        .await
        .unwrap();
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    learned(&client).await;
    client
        .send_message(task, "now call it", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    assert_eq!(asked(&updates), Vec::<&PermissionPrompt>::new());
    assert_eq!(hooked(&harness, 2), "deny");
}
