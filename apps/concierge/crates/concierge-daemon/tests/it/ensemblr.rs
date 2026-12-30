//! The Concierge half of the Ensemblr Bridge through `concierge-client`:
//! discovery, the off-by-default Connector, per-Task launch credentials
//! scoped to the Task's linked Ensemblr Projects ([`links`]), and the
//! Bridge Task's busy queue. Every path and server is temporary.
#![expect(
    clippy::unwrap_used,
    reason = "a broken test fixture should fail at the point that made it"
)]

mod links;

mod memory;

mod roots;

mod reads;

use crate::approval::{asked, until_asked};
use crate::gate::{hook, hooked, native, turn};
use std::time::Duration;

use crate::support::ensemblr::{FakeEnsemblr, PROJECT, VERSION};
use crate::support::{
    Fake, Gate, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, linked, say, turn_finished,
    updates_until,
};
use concierge_client::{
    Author, Client, ClientError, ConnectorChangeSpec, ConnectorScope, EntryKind, FailureKind,
    PermissionAnswer, PermissionPrompt, TaskStatus, TaskSubscription, Update,
};
use concierge_core::AccessLevel;
use concierge_core::{ApprovalMode, ConnectorSetting, Harness as HarnessKind};
use concierge_protocol::EnsemblrState;
use ensemblr_bridge::{ConciergeMessage, Sender};
use tokio::time::{sleep, timeout};

pub(crate) const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";
pub(crate) const ANSWER: &str = "> {\"type\":\"assistant\",\"message\":{\"id\":\"m1\",\"content\":[{\"type\":\"text\",\"text\":\"Hello\"}]},\"session_id\":\"{{session_id}}\",\"parent_tool_use_id\":null}\n";
pub(crate) const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"Hello\",\"session_id\":\"{{session_id}}\"}\n";

fn change(connector: Option<&str>, setting: ConnectorSetting) -> ConnectorChangeSpec {
    ConnectorChangeSpec {
        connector: connector.map(str::to_owned),
        setting: Some(setting),
    }
}

/// Turns the Ensemblr Connector on for `task` and links it to the fake's
/// [`PROJECT`], so it gets Ensemblr's server.
async fn enable(client: &Client, task: concierge_core::TaskId) {
    connector_on(client, task).await;
    client
        .set_task_ensemblr_projects(task, vec![linked(PROJECT.0, PROJECT.1)])
        .await
        .unwrap();
}

/// Turns the Ensemblr Connector on for `task`.
pub(crate) async fn connector_on(client: &Client, task: concierge_core::TaskId) {
    client
        .set_connectors(
            ConnectorScope::Task { task },
            false,
            vec![change(Some("ensemblr"), ConnectorSetting::Allowed)],
        )
        .await
        .unwrap();
}

/// Waits until Concierge's Bridge to Ensemblr is in the state `wanted`.
///
/// # Panics
///
/// After [`PATIENCE`], naming the state it was left in.
pub(crate) async fn bridge_state(client: &Client, wanted: EnsemblrState) {
    let result = timeout(PATIENCE, async {
        loop {
            let state = client
                .connectors(ConnectorScope::Defaults)
                .await
                .unwrap()
                .ensemblr
                .unwrap()
                .state;
            if state == wanted {
                return;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    if result.is_err() {
        let actual = client
            .connectors(ConnectorScope::Defaults)
            .await
            .unwrap()
            .ensemblr
            .unwrap()
            .state;
        panic!("Ensemblr did not reach {wanted:?}; its last state was {actual:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn ensemblr_is_off_until_a_layer_names_it_even_when_others_are_allowed() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{REPLY}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;

    let first = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&client, first, "hello").await;
    client
        .set_connectors(
            ConnectorScope::Defaults,
            false,
            vec![change(None, ConnectorSetting::Allowed)],
        )
        .await
        .unwrap();
    let second = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&client, second, "hello").await;

    assert_eq!(ensemblr.mints(), Vec::new());
    assert_eq!(harness.ensemblr_tokens(), ["unset", "unset"]);
    let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
    let row = report
        .connectors
        .iter()
        .find(|connector| connector.name == "ensemblr")
        .unwrap();
    assert_eq!(row.effective, ConnectorSetting::Off);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_allowed_task_gets_a_token_only_in_its_environment_and_releases_it() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;

    say(&client, task, "hello").await;

    let mints = ensemblr.mints();
    assert_eq!(mints.len(), 1);
    assert_eq!(mints[0].task, task.to_string());
    let token = harness.ensemblr_tokens().last().unwrap().clone();
    assert_ne!(token, "unset");
    let invocation = harness.invocations().last().unwrap().clone();
    assert!(
        invocation.contains("Bearer ${CONCIERGE_ENSEMBLR_TOKEN}"),
        "{invocation}"
    );
    assert!(invocation.contains("/mcp"), "{invocation}");
    assert!(!invocation.contains(&token), "{invocation}");

    client.archive(task).await.unwrap();
    eventually(|| ensemblr.releases() == [token.clone()]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_token_retries_renewal_and_an_expired_one_restarts_before_the_next_turn() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.fail_renewals(1);
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{REPLY}"),
        ensemblr: Some(ensemblr.file()),
        ensemblr_renewal: Some(Duration::from_millis(20)),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;

    say(&client, task, "hello").await;
    let first = harness.ensemblr_tokens().last().unwrap().clone();
    eventually(|| ensemblr.renewals().len() >= 2).await;
    assert!(ensemblr.renewals().iter().all(|token| token == &first));

    let attempted = ensemblr.renewals().len();
    ensemblr.expire(&first);
    eventually(|| ensemblr.renewals().len() > attempted).await;
    sleep(Duration::from_millis(50)).await;
    say(&client, task, "hello").await;

    let tokens = harness.ensemblr_tokens();
    assert_eq!(tokens.len(), 2, "the expired attachment must restart");
    assert_ne!(tokens[0], tokens[1]);
    assert_eq!(ensemblr.mints().len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_task_restarts_when_ensemblr_appears_and_rotates() {
    const NEXT_TOKEN: &str = "fedcba9876543210fedcba9876543210";

    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remove_file();
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{REPLY}{REPLY}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::NotRunning).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;

    say(&client, task, "hello").await;
    assert_eq!(harness.ensemblr_tokens(), ["unset"]);
    ensemblr.write_version(VERSION);
    bridge_state(&client, EnsemblrState::Running).await;
    say(&client, task, "hello").await;
    let first = harness.ensemblr_tokens().last().unwrap().clone();
    assert_ne!(first, "unset");

    ensemblr.write_token(NEXT_TOKEN);
    timeout(PATIENCE, async {
        loop {
            let state = client
                .connectors(ConnectorScope::Defaults)
                .await
                .unwrap()
                .ensemblr
                .unwrap()
                .state;
            if matches!(state, EnsemblrState::NotAnswering { .. }) {
                break;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the old endpoint token to be refused");
    ensemblr.rotate_token(NEXT_TOKEN);
    bridge_state(&client, EnsemblrState::Running).await;
    say(&client, task, "hello").await;
    let tokens = harness.ensemblr_tokens();
    assert_ne!(tokens.last().unwrap(), &first);
    assert_eq!(ensemblr.mints().len(), 2);
    assert!(
        !ensemblr.releases().contains(&first),
        "a token from the previous Ensemblr run must only be forgotten"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn ensemblr_is_not_installed_until_its_data_directory_appears() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remove_file();
    let data = ensemblr.root().join("data");
    let harness = Harness::with(&Fake {
        ensemblr: Some(ensemblr.file()),
        ensemblr_data_dir: Some(&data),
        ..Fake::default()
    });
    let client = harness.client().await;

    bridge_state(&client, EnsemblrState::NotInstalled).await;
    let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
    assert!(
        report.connectors.iter().all(|info| info.name != "ensemblr"),
        "{:?}",
        report.connectors
    );

    std::fs::create_dir(&data).unwrap();
    bridge_state(&client, EnsemblrState::NotRunning).await;
    ensemblr.write_version(VERSION);
    bridge_state(&client, EnsemblrState::Running).await;
    let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
    assert!(report.connectors.iter().any(|info| info.name == "ensemblr"));
}

#[tokio::test(flavor = "multi_thread")]
async fn another_version_of_ensemblr_attaches_nothing_until_both_match() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.write_version("0.0.1-other");
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}{REPLY}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    let mismatch = EnsemblrState::VersionMismatch {
        ensemblr: "0.0.1-other".to_owned(),
        concierge: VERSION.to_owned(),
    };
    bridge_state(&client, mismatch).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;

    say(&client, task, "hello").await;
    assert_eq!(harness.ensemblr_tokens(), ["unset"]);
    assert_eq!(ensemblr.mints(), Vec::new());

    ensemblr.write_version(VERSION);
    bridge_state(&client, EnsemblrState::Running).await;
    say(&client, task, "hello").await;
    assert_eq!(ensemblr.mints().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_access_task_with_the_bridge_runs_sandboxed_and_only_reads_ensemblrs_root() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    enable(&client, task).await;

    let root = ensemblr.make_root();

    say(&client, task, "hello").await;

    let arguments = harness
        .sandbox_arguments()
        .expect("Full access with the Bridge runs in the sandbox")
        .join("\n");
    assert!(
        arguments.contains(&root.display().to_string()),
        "{arguments}"
    );
    let prompt = harness.system_prompt();
    assert!(
        prompt.contains("in these Projects only — \"Shop\"."),
        "{prompt}"
    );
    assert!(
        prompt.contains("Concierge changes them only through Ensemblr's agents."),
        "{prompt}"
    );
}

/// A daemon with a stand-in sandbox looking for a fake Ensemblr that isn't
/// running, installed once `data` is there, whose default root is `root`.
fn installable(ensemblr: &FakeEnsemblr, data: &std::path::Path, root: &std::path::Path) -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ensemblr_data_dir: Some(data),
        ensemblr_root: Some(root),
        ..Fake::default()
    })
}

async fn full_access_task(client: &Client) -> concierge_core::TaskId {
    client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id
}

#[tokio::test(flavor = "multi_thread")]
async fn with_ensemblr_installed_a_task_without_the_connector_only_reads_its_root() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remove_file();
    let data = ensemblr.root().join("data");
    std::fs::create_dir(&data).unwrap();
    let root = ensemblr.make_root();
    let harness = installable(&ensemblr, &data, &root);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::NotRunning).await;
    let task = full_access_task(&client).await;

    say(&client, task, "hello").await;

    let arguments = harness
        .sandbox_arguments()
        .expect("Full access with Ensemblr installed runs in the sandbox")
        .join("\n");
    assert!(
        arguments.contains(&root.display().to_string()),
        "{arguments}"
    );
    let prompt = harness.system_prompt();
    assert!(
        prompt.contains("Concierge changes them only through Ensemblr's agents."),
        "{prompt}"
    );
    assert_eq!(harness.ensemblr_tokens(), ["unset"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn with_ensemblr_not_installed_a_full_access_task_runs_unsandboxed() {
    let ensemblr = FakeEnsemblr::start().await;
    ensemblr.remove_file();
    let data = ensemblr.root().join("data");
    let root = ensemblr.make_root();
    let harness = installable(&ensemblr, &data, &root);
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::NotInstalled).await;
    let task = full_access_task(&client).await;

    say(&client, task, "hello").await;

    assert_eq!(harness.sandbox_arguments(), None);
    assert!(!harness.system_prompt().contains("Ensemblr Workspaces"));
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn folder_access_forwards_the_control_port_and_hides_the_control_directory() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client
        .create_task_at(
            AccessLevel::FolderAccess,
            ApprovalMode::Auto,
            None,
            Vec::new(),
        )
        .await
        .unwrap()
        .id;
    enable(&client, task).await;

    say(&client, task, "hello").await;

    let arguments = harness.sandbox_arguments().expect("a sandboxed Harness");
    let port = ensemblr.port().to_string();
    assert!(
        arguments
            .iter()
            .any(|argument| argument.split(',').any(|item| item == port)),
        "{arguments:?}"
    );
    let root = ensemblr.root().display().to_string();
    assert!(
        arguments.iter().all(|argument| argument != &root),
        "{arguments:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn codex_and_pi_keep_the_task_token_off_their_arguments() {
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        codex: true,
        pi: true,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;

    let codex = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    client.set_harness(codex, HarnessKind::Codex).await.unwrap();
    enable(&client, codex).await;
    say(&client, codex, "hello").await;
    assert!(
        harness
            .codex_ensemblr_tokens()
            .last()
            .is_some_and(|token| token != "unset")
    );
    assert!(format!("{:?}", harness.codex_stdin()).contains("bearer_token_env_var"));

    let pi = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    client.set_harness(pi, HarnessKind::Pi).await.unwrap();
    enable(&client, pi).await;
    say(&client, pi, "hello").await;
    let configs = harness.pi_mcp_servers();
    assert!(
        configs
            .last()
            .is_some_and(|config| config.contains("Bearer "))
    );
    assert!(
        harness
            .pi_starts()
            .iter()
            .all(|args| !args.contains("Bearer "))
    );
}

/// Starts a Task in Auto whose `claude` asks to change Ensemblr's settings, and
/// waits for the prompt: the daemon, its client, the Task, its subscription and
/// the updates up to the prompt.
async fn asked_to_change_settings(
    ensemblr: &FakeEnsemblr,
) -> (
    Harness,
    Client,
    concierge_core::TaskId,
    TaskSubscription,
    Vec<Update>,
) {
    let asks = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
> {"type":"control_request","request_id":"perm-1","request":{"subtype":"can_use_tool","tool_name":"mcp__ensemblr__ensemblr_update_app_settings","input":{"general":{"language":"en"}},"tool_use_id":"call-1"}}
<
> {"type":"result","subtype":"success","is_error":false,"result":"done","session_id":"{{session_id}}"}
"#;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{asks}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "change it", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, |update| {
        matches!(update, Update::PermissionRequested { .. })
    })
    .await;
    (harness, client, task, subscription, updates)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_tool_always_asks_in_auto() {
    let input = serde_json::json!({"general": {"language": "en"}});
    let ensemblr = FakeEnsemblr::start().await;
    let (harness, client, task, mut subscription, updates) =
        asked_to_change_settings(&ensemblr).await;

    let Some(Update::PermissionRequested { prompt }) = updates.last() else {
        panic!("{updates:?}");
    };
    assert_eq!(prompt.tool, "mcp__ensemblr__ensemblr_update_app_settings");
    client
        .answer_permission(task, &prompt.request, PermissionAnswer::Allow)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let approvals = ensemblr.approvals();
    assert_eq!(approvals.len(), 1);
    assert_eq!(approvals[0].input, input);
    assert_eq!(
        approvals[0].token,
        *harness.ensemblr_tokens().last().unwrap()
    );
    let answer = harness
        .stdin()
        .into_iter()
        .find(|line| line["response"]["request_id"] == "perm-1")
        .unwrap();
    assert_eq!(answer["response"]["response"]["behavior"], "allow");
}

/// The prompt remains available for a safe answer after the failed allow.
#[tokio::test(flavor = "multi_thread")]
async fn a_settings_allow_fails_closed_when_ensemblr_cannot_make_the_permit() {
    let ensemblr = FakeEnsemblr::start().await;
    let (harness, client, task, mut subscription, _updates) =
        asked_to_change_settings(&ensemblr).await;
    let token = harness.ensemblr_tokens().last().unwrap().clone();
    ensemblr.expire(&token);

    let error = client
        .answer_permission(task, "perm-1", PermissionAnswer::Allow)
        .await
        .unwrap_err();

    assert!(
        matches!(&error, ClientError::Daemon(failure) if failure.kind == FailureKind::Internal),
        "{error:?}"
    );
    assert!(
        harness
            .stdin()
            .iter()
            .all(|line| line["response"]["request_id"] != "perm-1")
    );
    assert_eq!(ensemblr.approvals(), Vec::new());

    client
        .answer_permission(
            task,
            "perm-1",
            PermissionAnswer::Deny {
                message: Some("Leave it unchanged.".to_owned()),
            },
        )
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_bridge_task_polls_holds_while_busy_and_releases_one_message() {
    let ensemblr = FakeEnsemblr::start().await;
    let gate = Gate::new();
    let scenario = format!("{HANDSHAKE}<\n{INIT}{}{ANSWER}{RESULT}{REPLY}", gate.wait());
    let harness = Harness::with(&Fake {
        scenario: &scenario,
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, task).await;
    client.set_ensemblr_task(Some(task)).await.unwrap();
    eventually(|| ensemblr.polls() > 0).await;
    assert!(ensemblr.polls() > 0, "the Bridge Task begins polling");
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, "work", Vec::new()).await.unwrap();
    if subscription.state().task.status != TaskStatus::Working {
        updates_until(&mut subscription, |update| {
            matches!(
                update,
                Update::Status {
                    status: TaskStatus::Working
                }
            )
        })
        .await;
    }
    ensemblr.push(message());

    let held = updates_until(
        &mut subscription,
        |update| matches!(update, Update::HeldChanged { held } if !held.is_empty()),
    )
    .await;
    assert!(held.iter().any(|update| matches!(
        update,
        Update::HeldChanged { held }
            if held.first().is_some_and(|message| {
                message.text.starts_with("Message from an Ensemblr agent")
            })
    )));
    eventually(|| {
        ensemblr
            .acks()
            .iter()
            .any(|ack| ack.id == "m1" && ack.delivered)
    })
    .await;
    assert_eq!(client.restart_daemon(false).await.unwrap(), 1);
    client.cancel_daemon_restart().await.unwrap();
    gate.open();
    updates_until(
        &mut subscription,
        |update| matches!(update, Update::HeldChanged { held } if held.is_empty()),
    )
    .await;
    updates_until(&mut subscription, turn_finished).await;
    let (history, _) = client.attach(task).await.unwrap();
    assert!(history.iter().any(|entry| matches!(
        &entry.kind,
        EntryKind::Message { author: Author::User, text, .. }
            if text.contains("Workspace \"Payments\" (ws-1) in Project \"Shop\"")
                && text.ends_with("Need a decision")
    )));

    client.archive(task).await.unwrap();
    let report = client.connectors(ConnectorScope::Defaults).await.unwrap();
    assert_eq!(report.ensemblr.unwrap().task, None);
    let failure = client.set_ensemblr_task(Some(task)).await.unwrap_err();
    assert!(matches!(
        failure,
        ClientError::Daemon(failure) if failure.kind == FailureKind::Archived
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_concierge_hangs_up_its_open_message_poll() {
    let ensemblr = FakeEnsemblr::start().await;
    let mut harness = Harness::with(&Fake {
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    connector_on(&client, task).await;
    client.set_ensemblr_task(Some(task)).await.unwrap();
    eventually(|| ensemblr.open_polls() > 0).await;

    harness.stop().await;

    eventually(|| ensemblr.open_polls() == 0).await;
}

fn message() -> ConciergeMessage {
    message_from("m1", "Need a decision", None)
}

/// A message `id` saying `text`, from the orchestrator of the Concierge
/// Task `task` names, if any.
fn message_from(id: &str, text: &str, task: Option<String>) -> ConciergeMessage {
    ConciergeMessage {
        id: id.to_owned(),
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
        task,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_tool_allowed_at_the_hook_gets_one_permit_and_one_card() {
    let tool = "mcp__ensemblr__ensemblr_update_app_settings";
    let input = serde_json::json!({"general": {"language": "en"}});
    let scenario = turn(&[hook(1, tool, &input), native(1, tool, &input)]);
    let ensemblr = FakeEnsemblr::start().await;
    let harness = Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{scenario}"),
        ensemblr: Some(ensemblr.file()),
        ..Fake::default()
    });
    let client = harness.client().await;
    bridge_state(&client, EnsemblrState::Running).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    enable(&client, task).await;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message(task, "change it", Vec::new())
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
    assert_eq!(ensemblr.approvals().len(), 1);
}
