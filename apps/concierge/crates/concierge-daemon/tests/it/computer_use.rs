//! Computer use through the daemon's broker: the MCP server's launch
//! arguments, its socket and token, consent, the overlay, and everything
//! that ends a session (ADR 0022).
//!
//! The test plays `concierge-computer-use-mcp` itself, over the socket and
//! token the daemon put in `claude`'s `--mcp-config`, and plays the overlay
//! host through `concierge-client`. The backend and the kill switch are the
//! fakes from `concierge-computer-use`.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::sync::Arc;
use std::time::Duration;

use crate::support::{
    Fake, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, turn_finished, updates_until,
};
use concierge_client::{
    AutomationSpec, Client, ClientError, ComputerUseEvent, ComputerUseSubscription,
    ConnectorChangeSpec, ConnectorScope, EntryKind, FailureKind, PermissionAnswer, RunCause,
    RunInfo, TaskInfo, TriggerSpec, TurnOutcome, Update,
};
use concierge_computer_use::wire::{self, CallReply, CallRequest, Hello, HelloReply};
use concierge_computer_use::{
    Backend, FAKE_TRIGGER, FakeBackend, FakeCall, FakeKillSwitch, KillSwitch, ToolCall,
    ToolFailure, ToolOutput,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId, ConnectorSetting, Grant, TaskId};
use concierge_daemon::ComputerUseSetup;
use serde_json::Value;
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::task::JoinHandle;
use tokio::time::{sleep, timeout};

/// Where the tests say the MCP server is. The fake `claude` never runs it.
const MCP: &str = "/nowhere/concierge-computer-use-mcp";

/// A turn that starts and waits for an interrupt, which it obeys.
const ANSWERS_UNTIL_STOPPED: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
> {"type":"result","subtype":"error_during_execution","is_error":true}
"#;

/// A daemon whose Computer use runs on fakes, and a client of it.
struct Rig {
    harness: Harness,
    client: Client,
    backend: FakeBackend,
    switch: FakeKillSwitch,
}

struct Options<'a> {
    scenario: &'a str,
    mcp: bool,
    consent_patience: Duration,
    overlay_patience: Duration,
}

impl Default for Options<'_> {
    /// Returns a rig's usual options: the MCP server on and limits only a
    /// hang runs into.
    fn default() -> Self {
        Self {
            scenario: "",
            mcp: true,
            consent_patience: PATIENCE,
            overlay_patience: PATIENCE,
        }
    }
}

/// Starts a daemon with a fake desktop for `options` and returns the handles
/// a test drives it with.
async fn rig(options: Options<'_>) -> Rig {
    let backend = FakeBackend::new();
    let switch = FakeKillSwitch::new();
    let scenario = if options.scenario.is_empty() {
        format!("{HANDSHAKE}{REPLY}{REPLY}{REPLY}{REPLY}")
    } else {
        format!("{HANDSHAKE}{}", options.scenario)
    };
    let harness = Harness::with(&Fake {
        scenario: &scenario,
        computer_use: Some(ComputerUseSetup {
            backend: Arc::new(backend.clone()) as Arc<dyn Backend>,
            kill_switch: Arc::new(switch.clone()) as Arc<dyn KillSwitch>,
            mcp: options.mcp.then(|| MCP.into()),
            consent_patience: options.consent_patience,
            overlay_patience: options.overlay_patience,
        }),
        // The stand-in, for the tests that change a lower level.
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    Rig {
        harness,
        client,
        backend,
        switch,
    }
}

impl Rig {
    async fn task(&self, grants: Vec<Grant>) -> TaskInfo {
        self.client
            .create_task_holding(
                Some(AccessLevel::FullAccess),
                Some(ApprovalMode::Ask),
                None,
                Vec::new(),
                Some(grants),
            )
            .await
            .unwrap()
    }

    /// Sends a message and waits for its turn to end, starting `claude`
    /// if it wasn't running.
    async fn run_a_turn(&self, task: TaskId) {
        let mut subscription = self.client.subscribe_task(task).await.unwrap();
        self.client
            .send_message(task, "go", Vec::new())
            .await
            .unwrap();
        updates_until(&mut subscription, turn_finished).await;
    }

    /// The server `claude` was told to start, from its `--mcp-config`.
    fn server(&self) -> Option<Value> {
        let arguments = self.harness.arguments();
        let configs: Vec<&String> = arguments
            .iter()
            .filter(|argument| argument.starts_with("--mcp-config"))
            .collect();
        assert!(configs.len() <= 1, "{arguments:?}");
        let config = configs.first()?.strip_prefix("--mcp-config=").unwrap();
        let config: Value = serde_json::from_str(config).unwrap();
        Some(config["mcpServers"]["concierge-computer-use"].clone())
    }

    /// A Task with Computer use whose `claude` has started, and the MCP
    /// server's connection for it.
    async fn granted(&self) -> (TaskId, Shim) {
        let task = self.task(vec![Grant::ComputerUse]).await;
        self.run_a_turn(task.id).await;
        let shim = Shim::connect(&self.server().expect("the server attached"))
            .await
            .unwrap();
        (task.id, shim)
    }
}

/// Plays `concierge-computer-use-mcp`.
struct Shim {
    reader: BufReader<OwnedReadHalf>,
    writer: OwnedWriteHalf,
    next: u64,
}

impl Shim {
    /// Connects the way the server in `server` would.
    async fn connect(server: &Value) -> Result<Self, String> {
        let environment = &server["env"];
        let text = |name: &str| environment[name].as_str().unwrap().to_owned();
        Self::connect_as(
            &text(wire::SOCKET_VARIABLE),
            text(wire::TASK_VARIABLE),
            text(wire::TOKEN_VARIABLE),
        )
        .await
    }

    async fn connect_as(socket: &str, task: String, token: String) -> Result<Self, String> {
        let stream = UnixStream::connect(socket).await.unwrap();
        let (reader, mut writer) = stream.into_split();
        let mut reader = BufReader::new(reader);
        wire::write_message(&mut writer, &Hello { task, token })
            .await
            .unwrap();
        match wire::read_message(&mut reader, wire::MAX_HELLO)
            .await
            .unwrap()
        {
            Some(HelloReply::Welcome) => Ok(Self {
                reader,
                writer,
                next: 0,
            }),
            Some(HelloReply::Refused { reason }) => Err(reason),
            None => Err("hung up".to_owned()),
        }
    }

    async fn call(&mut self, call: ToolCall) -> Result<ToolOutput, ToolFailure> {
        self.next += 1;
        let id = self.next;
        wire::write_message(&mut self.writer, &CallRequest { id, call })
            .await
            .unwrap();
        let reply: CallReply = timeout(
            PATIENCE,
            wire::read_message(&mut self.reader, wire::MAX_MESSAGE),
        )
        .await
        .expect("a reply in time")
        .unwrap()
        .unwrap();
        assert_eq!(reply.id, id);
        reply.outcome.into()
    }

    /// Makes `call` in the background, for a test that answers as a host
    /// meanwhile.
    fn spawn(mut self, call: ToolCall) -> JoinHandle<(Self, Result<ToolOutput, ToolFailure>)> {
        tokio::spawn(async move {
            let result = self.call(call).await;
            (self, result)
        })
    }
}

/// The next Computer use update a host gets.
async fn next_update(host: &mut ComputerUseSubscription) -> Update {
    match timeout(PATIENCE, host.next())
        .await
        .expect("an update in time")
        .unwrap()
    {
        ComputerUseEvent::Update(update) => update,
        other => panic!("expected an update, got {other:?}"),
    }
}

/// Answers the consent question the host gets next.
async fn consent(client: &Client, host: &mut ComputerUseSubscription, allow: bool) -> String {
    let Update::ComputerUseConsent { task, request } = next_update(host).await else {
        panic!("expected a consent question");
    };
    client
        .answer_computer_use_consent(task, request.clone(), allow)
        .await
        .unwrap();
    assert_eq!(
        next_update(host).await,
        Update::ComputerUseConsentResolved {
            task,
            request: request.clone()
        }
    );
    request
}

/// Takes the shim through consent and the overlay, and returns it with a
/// session running.
async fn start_session(rig: &Rig, host: &mut ComputerUseSubscription, shim: Shim) -> Shim {
    let call = shim.spawn(ToolCall::Screenshot);
    consent(&rig.client, host, true).await;
    let Update::ComputerUseOverlay {
        task,
        visible: true,
        kill_switch,
    } = next_update(host).await
    else {
        panic!("expected the overlay");
    };
    assert_eq!(kill_switch.as_deref(), Some(FAKE_TRIGGER));
    rig.client.overlay_shown(task).await.unwrap();
    let (shim, result) = call.await.unwrap();
    assert!(
        matches!(
            result,
            Ok(ToolOutput::Image {
                width: 1280,
                height: 800,
                ..
            })
        ),
        "{result:?}"
    );
    shim
}

fn hidden(task: TaskId) -> Update {
    Update::ComputerUseOverlay {
        task,
        visible: false,
        kill_switch: None,
    }
}

fn shown(task: TaskId) -> Update {
    Update::ComputerUseOverlay {
        task,
        visible: true,
        kill_switch: Some(FAKE_TRIGGER.to_owned()),
    }
}

/// The message of a request the daemon refused.
fn refusal(error: ClientError) -> String {
    match error {
        ClientError::Daemon(failure) => failure.message,
        other => panic!("expected the daemon to refuse, got {other}"),
    }
}

/// An Automation called `name` that starts from `trigger`.
fn automation(name: &str, trigger: TriggerSpec) -> AutomationSpec {
    AutomationSpec {
        name: name.to_owned(),
        prompt: "Sort the new receipts".to_owned(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger,
        machines: None,
    }
}

/// `automation`'s Runs, once it has at least one.
async fn first_runs(client: &Client, automation: AutomationId) -> Vec<RunInfo> {
    timeout(PATIENCE, async {
        loop {
            let runs = client.automation_runs(automation, 10).await.unwrap();
            if !runs.is_empty() {
                return runs;
            }
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("a Run in time")
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_task_holding_computer_use_starts_claude_with_its_server() {
    let rig = rig(Options::default()).await;
    let plain = rig.task(Vec::new()).await;
    rig.run_a_turn(plain.id).await;
    let without = rig.harness.arguments();
    assert_eq!(rig.server(), None, "{without:?}");

    let (_task, _shim) = rig.granted().await;
    let with = rig.harness.arguments();

    let server = rig.server().unwrap();
    assert_eq!(server["command"], MCP);
    assert!(
        server["env"]["CONCIERGE_CU_SOCKET"]
            .as_str()
            .unwrap()
            .ends_with("/concierge/computer-use.sock")
    );
    for arguments in [&without, &with] {
        assert!(
            !arguments
                .iter()
                .any(|argument| argument.starts_with("--strict-mcp-config")),
            "{arguments:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn without_its_server_installed_a_task_gets_a_notice_and_no_mcp_config() {
    let rig = rig(Options {
        mcp: false,
        ..Options::default()
    })
    .await;
    let task = rig.task(vec![Grant::ComputerUse]).await;

    rig.run_a_turn(task.id).await;

    assert_eq!(rig.server(), None);
    let history = rig.client.history(task.id, None, 50).await.unwrap().entries;
    assert!(
        history.iter().any(|entry| matches!(&entry.kind,
            EntryKind::Notice { text, .. } if text.contains("Computer use isn't installed"))),
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_token_or_task_is_refused() {
    let rig = rig(Options::default()).await;
    let (task, _shim) = rig.granted().await;
    let server = rig.server().unwrap();
    let socket = server["env"]["CONCIERGE_CU_SOCKET"].as_str().unwrap();
    let token = server["env"]["CONCIERGE_CU_TOKEN"].as_str().unwrap();

    let wrong_token = Shim::connect_as(socket, task.to_string(), "f".repeat(64)).await;
    let other = rig.task(Vec::new()).await;
    let wrong_task = Shim::connect_as(socket, other.id.to_string(), token.to_owned()).await;

    for refused in [wrong_token, wrong_task] {
        let Err(reason) = refused else {
            panic!("expected a refusal");
        };
        assert!(
            reason.contains("Computer use stopped this request"),
            "{reason}"
        );
    }
    assert_eq!(rig.backend.calls(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_app_to_show_the_overlay_computer_use_refuses_and_touches_nothing() {
    let rig = rig(Options {
        overlay_patience: Duration::from_secs(1),
        ..Options::default()
    })
    .await;
    let (_task, mut shim) = rig.granted().await;

    let failure = shim.call(ToolCall::Screenshot).await.unwrap_err();

    assert_eq!(
        failure.message,
        "Computer use needs the Concierge app open to show its overlay."
    );
    assert_eq!(rig.backend.calls(), []);
    assert_eq!(rig.switch.armed(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_denied_consent_fails_the_rest_of_the_turn_and_touches_nothing() {
    let rig = rig(Options::default()).await;
    let (_task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();

    let call = shim.spawn(ToolCall::Screenshot);
    consent(&rig.client, &mut host, false).await;
    let (mut shim, denied) = call.await.unwrap();
    let again = shim.call(ToolCall::Screenshot).await;

    for result in [denied, again] {
        let failure = result.unwrap_err();
        assert!(failure.message.contains("didn't allow"), "{failure}");
    }
    assert_eq!(rig.backend.calls(), []);
    assert_eq!(rig.switch.armed(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_consent_nobody_answers_in_time_is_denied() {
    let rig = rig(Options {
        consent_patience: Duration::from_millis(300),
        ..Options::default()
    })
    .await;
    let (task, mut shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();

    let failure = shim.call(ToolCall::Screenshot).await.unwrap_err();

    assert!(failure.message.contains("Nobody answered"), "{failure}");
    let Update::ComputerUseConsent { request, .. } = next_update(&mut host).await else {
        panic!("expected a consent question");
    };
    assert_eq!(
        next_update(&mut host).await,
        Update::ComputerUseConsentResolved { task, request }
    );
    assert_eq!(rig.backend.calls(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_overlay_no_app_shows_fails_closed() {
    let rig = rig(Options {
        overlay_patience: Duration::from_secs(1),
        ..Options::default()
    })
    .await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();

    let call = shim.spawn(ToolCall::Screenshot);
    consent(&rig.client, &mut host, true).await;
    assert_eq!(next_update(&mut host).await, shown(task));
    let (_shim, result) = call.await.unwrap();

    let failure = result.unwrap_err();
    assert!(failure.message.contains("didn't show"), "{failure}");
    assert_eq!(next_update(&mut host).await, hidden(task));
    assert_eq!(rig.backend.calls(), []);
    assert_eq!(rig.switch.armed(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_lasts_its_turn_and_the_next_turn_asks_again() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();

    let mut shim = start_session(&rig, &mut host, shim).await;
    // The rest of the turn asks nothing.
    let moved = shim.call(ToolCall::PointerMove { x: 3, y: 4 }).await;
    assert_eq!(
        moved,
        Ok(ToolOutput::Text {
            text: "Moved the pointer to (3, 4).".to_owned()
        })
    );
    assert_eq!(rig.switch.armed(), 1);
    assert_eq!(
        rig.backend.calls(),
        [
            FakeCall::StartSession,
            FakeCall::Capture,
            FakeCall::PointerMove { x: 3, y: 4 }
        ]
    );

    rig.run_a_turn(task).await;

    assert_eq!(next_update(&mut host).await, hidden(task));
    eventually(|| rig.backend.open_sessions() == 0).await;
    eventually(|| rig.switch.armed() == 0).await;
    let shim = start_session(&rig, &mut host, shim).await;
    drop(shim);
    assert_eq!(rig.backend.open_sessions(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_host_leaving_mid_session_closes_it() {
    let rig = rig(Options::default()).await;
    let (_task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let mut shim = start_session(&rig, &mut host, shim).await;

    drop(host);

    eventually(|| rig.backend.open_sessions() == 0).await;
    let failure = shim.call(ToolCall::Screenshot).await.unwrap_err();
    assert!(failure.message.contains("app closed"), "{failure}");
    assert_eq!(rig.switch.armed(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn stop_closes_the_session_for_the_rest_of_the_turn() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let mut shim = start_session(&rig, &mut host, shim).await;

    rig.client.stop_computer_use(task).await.unwrap();

    assert_eq!(next_update(&mut host).await, hidden(task));
    eventually(|| rig.backend.open_sessions() == 0).await;
    let failure = shim.call(ToolCall::Screenshot).await.unwrap_err();
    assert!(
        failure.message.contains("stopped Computer use"),
        "{failure}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_kill_switch_fails_the_call_in_flight_closes_the_session_and_interrupts_the_turn() {
    let rig = rig(Options {
        scenario: &format!("{REPLY}{ANSWERS_UNTIL_STOPPED}"),
        ..Options::default()
    })
    .await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let mut subscription = rig.client.subscribe_task(task).await.unwrap();
    rig.client
        .send_message(task, "use the screen", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Status { .. })
    })
    .await;
    let shim = start_session(&rig, &mut host, shim).await;
    rig.backend.hang_captures();
    let stuck = shim.spawn(ToolCall::Screenshot);
    eventually(|| rig.switch.armed() == 1).await;

    assert_eq!(rig.switch.fire(), 1);

    let (_shim, result) = timeout(PATIENCE, stuck).await.unwrap().unwrap();
    assert_eq!(result.unwrap_err().message, "Stopped by the kill switch.");
    assert_eq!(next_update(&mut host).await, hidden(task));
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert!(
        updates.contains(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        }),
        "{updates:?}"
    );
    assert!(
        updates.iter().any(|update| matches!(update,
            Update::Entry { entry } if matches!(&entry.kind,
                EntryKind::Notice { text, .. } if text.contains("kill switch")))),
        "{updates:?}"
    );
    eventually(|| rig.backend.open_sessions() == 0).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_waiting_for_one_task_keeps_another_out() {
    let rig = rig(Options::default()).await;
    let (first, shim) = rig.granted().await;
    let (_second, mut other) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();

    let asking = shim.spawn(ToolCall::Screenshot);
    let Update::ComputerUseConsent { task, request } = next_update(&mut host).await else {
        panic!("expected a consent question");
    };
    assert_eq!(task, first);
    let busy = other.call(ToolCall::Screenshot).await.unwrap_err();

    assert!(busy.message.contains("Only one can at a time"), "{busy}");
    rig.client
        .answer_computer_use_consent(task, request, false)
        .await
        .unwrap();
    let (_shim, denied) = asking.await.unwrap();
    assert!(denied.is_err());
    assert_eq!(rig.backend.calls(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_connection_that_hosts_the_prompt_may_answer_it() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let stranger = rig.harness.client().await;

    let call = shim.spawn(ToolCall::Screenshot);
    let Update::ComputerUseConsent { request, .. } = next_update(&mut host).await else {
        panic!("expected a consent question");
    };
    let refused = stranger
        .answer_computer_use_consent(task, request.clone(), true)
        .await
        .unwrap_err();
    let unacknowledged = stranger.overlay_shown(task).await.unwrap_err();

    for message in [refusal(refused), refusal(unacknowledged)] {
        assert!(message.contains("Only the Concierge app"), "{message}");
    }
    assert!(
        request.starts_with("cu-") && request.len() > 40,
        "{request}"
    );
    rig.client
        .answer_computer_use_consent(task, request, false)
        .await
        .unwrap();
    let (_shim, denied) = call.await.unwrap();
    assert!(denied.unwrap_err().message.contains("didn't allow"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_kill_switch_that_cant_be_bound_fails_closed() {
    let rig = rig(Options::default()).await;
    let (_task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    rig.switch
        .refuse("the desktop has no Global Shortcuts portal");

    let call = shim.spawn(ToolCall::Screenshot);
    consent(&rig.client, &mut host, true).await;
    let (_shim, result) = call.await.unwrap();

    let failure = result.unwrap_err();
    assert!(failure.message.contains("kill switch"), "{failure}");
    assert!(failure.message.contains("Global Shortcuts"), "{failure}");
    assert_eq!(rig.backend.calls(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_fails_to_start_after_the_overlay_hides_it_and_unbinds() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    rig.backend
        .refuse_sessions("You declined the desktop's screen sharing dialog.");

    let call = shim.spawn(ToolCall::Screenshot);
    consent(&rig.client, &mut host, true).await;
    assert_eq!(next_update(&mut host).await, shown(task));
    rig.client.overlay_shown(task).await.unwrap();
    let (_shim, result) = call.await.unwrap();

    assert!(
        result.unwrap_err().message.contains("declined"),
        "the backend's reason reaches Claude"
    );
    assert_eq!(next_update(&mut host).await, hidden(task));
    eventually(|| rig.switch.armed() == 0).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn interrupting_while_consent_waits_withdraws_the_question() {
    let rig = rig(Options {
        scenario: &format!("{REPLY}{ANSWERS_UNTIL_STOPPED}"),
        ..Options::default()
    })
    .await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let mut subscription = rig.client.subscribe_task(task).await.unwrap();
    rig.client
        .send_message(task, "use the screen", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Status { .. })
    })
    .await;

    let call = shim.spawn(ToolCall::Screenshot);
    let Update::ComputerUseConsent { request, .. } = next_update(&mut host).await else {
        panic!("expected a consent question");
    };
    rig.client.interrupt(task).await.unwrap();

    assert_eq!(
        next_update(&mut host).await,
        Update::ComputerUseConsentResolved { task, request }
    );
    let (_shim, result) = timeout(PATIENCE, call).await.unwrap().unwrap();
    assert!(result.unwrap_err().message.contains("interrupted"));
    assert_eq!(rig.backend.calls(), []);
    assert_eq!(rig.switch.armed(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lost_kill_switch_stops_the_session_and_the_turn() {
    let rig = rig(Options {
        scenario: &format!("{REPLY}{ANSWERS_UNTIL_STOPPED}"),
        ..Options::default()
    })
    .await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let mut subscription = rig.client.subscribe_task(task).await.unwrap();
    rig.client
        .send_message(task, "use the screen", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, |update| {
        matches!(update, Update::Status { .. })
    })
    .await;
    let shim = start_session(&rig, &mut host, shim).await;
    rig.backend.hang_captures();
    let stuck = shim.spawn(ToolCall::Screenshot);
    eventually(|| rig.switch.armed() == 1).await;

    assert_eq!(rig.switch.lose(), 1);

    let (_shim, result) = timeout(PATIENCE, stuck).await.unwrap().unwrap();
    let failure = result.unwrap_err();
    assert!(
        failure.message.contains("kill switch stopped working"),
        "{failure}"
    );
    assert_eq!(next_update(&mut host).await, hidden(task));
    let updates = updates_until(&mut subscription, turn_finished).await;
    assert!(
        updates.contains(&Update::TurnFinished {
            outcome: TurnOutcome::Interrupted
        }),
        "{updates:?}"
    );
    eventually(|| rig.backend.open_sessions() == 0).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_the_mcp_server_should_have_refused_never_reaches_the_screen() {
    let rig = rig(Options::default()).await;
    let (_task, mut shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();

    let control = shim
        .call(ToolCall::TypeText {
            text: "a\u{7}".to_owned(),
        })
        .await
        .unwrap_err();
    let chord = shim
        .call(ToolCall::Key {
            chord: "hyper+x".to_owned(),
        })
        .await
        .unwrap_err();

    assert!(control.message.contains("control character"), "{control}");
    assert!(chord.message.contains("isn't a key"), "{chord}");
    assert!(
        timeout(Duration::from_millis(100), host.next())
            .await
            .is_err(),
        "no consent was asked"
    );
    assert_eq!(rig.backend.calls(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn while_a_session_runs_nothing_widens_and_other_tasks_prompts_wait() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let other = rig
        .client
        .create_task_at(AccessLevel::HomeAccess, ApprovalMode::Ask, None, Vec::new())
        .await
        .unwrap();
    let kept = rig.harness.folder("Receipts");
    let wider = rig.harness.folder("Taxes");
    let project = rig
        .client
        .create_project("Home", vec![kept.clone()])
        .await
        .unwrap();
    rig.client.attach_folder(other.id, &kept).await.unwrap();
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let _shim = start_session(&rig, &mut host, shim).await;

    let refused = [
        rig.client
            .set_access_level(other.id, AccessLevel::FullAccess)
            .await,
        rig.client
            .set_approval_mode(other.id, ApprovalMode::Auto)
            .await,
        rig.client.set_approval_mode(task, ApprovalMode::Auto).await,
        rig.client
            .set_approval_mode(other.id, ApprovalMode::NeverAsk)
            .await,
        rig.client
            .set_grant(other.id, Grant::BrowserControl, true)
            .await,
        rig.client.attach_folder(other.id, &wider).await,
        rig.client
            .attach_project_folder(project.id, &wider)
            .await
            .map(drop),
    ];
    for result in refused {
        let message = refusal(result.unwrap_err());
        assert!(message.contains("can be widened"), "{message}");
    }
    let answered = rig
        .client
        .answer_permission(other.id, "p1", PermissionAnswer::Allow)
        .await
        .unwrap_err();
    assert!(
        refusal(answered).contains("only that Task's permission prompts"),
        "another Task's prompt is refused"
    );
    // The session's own Task may answer: there is just nothing waiting.
    let own = rig
        .client
        .answer_permission(task, "p1", PermissionAnswer::Allow)
        .await
        .unwrap_err();
    assert!(matches!(own, ClientError::Daemon(failure)
        if failure.kind == FailureKind::UnknownPermissionRequest));
    // Lowering always works.
    rig.client
        .set_access_level(other.id, AccessLevel::FolderAccess)
        .await
        .unwrap();
    rig.client.detach_folder(other.id, &kept).await.unwrap();
    rig.client
        .detach_project_folder(project.id, &kept)
        .await
        .unwrap();

    rig.client.stop_computer_use(task).await.unwrap();
    assert_eq!(next_update(&mut host).await, hidden(task));
    rig.client
        .set_approval_mode(other.id, ApprovalMode::Auto)
        .await
        .unwrap();
    rig.client.attach_folder(other.id, &wider).await.unwrap();
}

/// A running session refuses changes to what Tasks get; reading the Connectors
/// is always fine.
#[tokio::test(flavor = "multi_thread")]
async fn while_a_session_runs_the_connectors_tasks_get_hold_still() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let project = rig.client.create_project("Home", Vec::new()).await.unwrap();
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let _shim = start_session(&rig, &mut host, shim).await;
    let off = || {
        vec![ConnectorChangeSpec {
            connector: Some("linear".to_owned()),
            setting: Some(ConnectorSetting::Off),
        }]
    };

    for scope in [
        ConnectorScope::Defaults,
        ConnectorScope::Project {
            project: project.id,
        },
        ConnectorScope::Task { task },
    ] {
        let refused = rig
            .client
            .set_connectors(scope, false, off())
            .await
            .unwrap_err();
        let message = refusal(refused);
        assert!(
            message.contains("the Connectors Tasks get can't change"),
            "{scope:?}: {message}"
        );
    }
    let created = rig
        .client
        .create_automation_in(
            automation("Limited", TriggerSpec::TerminalCommand),
            Some(off()),
            None,
        )
        .await
        .unwrap_err();
    assert!(refusal(created).contains("no work can start or change outside its Task"));
    rig.client
        .connectors(ConnectorScope::Defaults)
        .await
        .unwrap();

    rig.client.stop_computer_use(task).await.unwrap();
    assert_eq!(next_update(&mut host).await, hidden(task));
    rig.client
        .set_connectors(ConnectorScope::Defaults, false, off())
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn while_a_session_runs_this_machine_signs_in_to_no_account() {
    let rig = rig(Options::default()).await;
    let (_task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let _shim = start_session(&rig, &mut host, shim).await;
    let (server, email) = (
        "https://sync.example.com".to_owned(),
        "a@example.com".to_owned(),
    );
    let sent = rig.client.send_account_code(server, email).await;
    assert!(refusal(sent.unwrap_err()).contains("can't be signed in to an Account"));
    let signed_in = rig.client.sign_in_account("123456".to_owned()).await;
    assert!(refusal(signed_in.unwrap_err()).contains("can't be signed in to an Account"));
    // Reading where it stands and giving up a code always go through.
    rig.client.accounts().await.unwrap();
    rig.client.cancel_account_sign_in().await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn while_a_session_runs_no_machine_signs_out_of_an_account() {
    let rig = rig(Options::default()).await;
    let (_task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let _shim = start_session(&rig, &mut host, shim).await;
    // Signing out drops the Account's things here, and signing out its
    // last Machine deletes it on the server (ADR 0097, 0098).
    let account = concierge_core::AccountId::from_uuid(uuid::Uuid::from_u128(0xacc));
    let machine = concierge_core::MachineId::from_uuid(uuid::Uuid::from_u128(0xd0));

    let signed_out = rig.client.sign_out_account(account).await;
    assert!(refusal(signed_out.unwrap_err()).contains("can be signed out of an Account"));
    let other = rig.client.sign_out_machine(account, machine).await;
    assert!(refusal(other.unwrap_err()).contains("can be signed out of an Account"));
}

#[tokio::test(flavor = "multi_thread")]
async fn while_a_session_runs_no_work_starts_or_changes_outside_its_task() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let other = rig.task(Vec::new()).await;
    let digest = rig
        .client
        .create_automation(automation("Digest", TriggerSpec::TerminalCommand))
        .await
        .unwrap();
    let paused = rig
        .client
        .create_automation(automation("Paused", TriggerSpec::TerminalCommand))
        .await
        .unwrap();
    rig.client
        .set_automation_enabled(paused.id, false)
        .await
        .unwrap();
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let _shim = start_session(&rig, &mut host, shim).await;

    let refused = [
        rig.client
            .send_message(other.id, "go", Vec::new())
            .await
            .map(drop),
        rig.client.create_task(ApprovalMode::Ask).await.map(drop),
        rig.client.run_automation_now(digest.id).await.map(drop),
        rig.client.trigger_automation(digest.id).await.map(drop),
        rig.client
            .create_automation(automation("Another", TriggerSpec::TerminalCommand))
            .await
            .map(drop),
        rig.client
            .update_automation(
                digest.id,
                automation("Renamed", TriggerSpec::TerminalCommand),
            )
            .await
            .map(drop),
        rig.client
            .set_automation_enabled(paused.id, true)
            .await
            .map(drop),
    ];
    for result in refused {
        let message = refusal(result.unwrap_err());
        assert!(
            message.contains("no work can start or change outside its Task"),
            "{message}"
        );
    }
    assert_eq!(rig.client.list_tasks(false).await.unwrap().len(), 2);
    assert_eq!(rig.client.automation_runs(digest.id, 10).await.unwrap(), []);
    // Turning an Automation off is always safe.
    rig.client
        .set_automation_enabled(digest.id, false)
        .await
        .unwrap();

    // The session's own Task still takes messages. Its turn ending ends
    // the session, and the rest works again.
    rig.run_a_turn(task).await;
    assert_eq!(next_update(&mut host).await, hidden(task));
    rig.run_a_turn(other.id).await;
    rig.client
        .set_automation_enabled(paused.id, true)
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_trigger_the_daemon_fires_still_starts_its_run_during_a_session() {
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let woken = rig
        .client
        .create_automation(automation("Morning", TriggerSpec::LoginOrWake))
        .await
        .unwrap();
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let _shim = start_session(&rig, &mut host, shim).await;

    rig.harness.wake();

    let runs = first_runs(&rig.client, woken.id).await;
    assert_eq!(runs[0].cause, RunCause::LoginOrWake);
    assert_ne!(runs[0].task, task);
    // The session goes on: the Run is the Trigger's work, not the pointer's.
    assert!(
        timeout(Duration::from_millis(100), host.next())
            .await
            .is_err(),
        "the overlay stays"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn while_a_session_runs_nothing_moves_to_another_account() {
    let rig = rig(Options::default()).await;
    let (_task, shim) = rig.granted().await;
    let project = rig.client.create_project("Home", Vec::new()).await.unwrap();
    let mut host = rig.client.subscribe_computer_use().await.unwrap();
    let _shim = start_session(&rig, &mut host, shim).await;

    let refused = rig
        .client
        .move_to_account(
            concierge_client::AccountThing::Project { id: project.id },
            concierge_core::AccountChoice::ThisMachineOnly,
        )
        .await
        .unwrap_err();

    let message = refusal(refused);
    assert!(
        message.contains("nothing can move to another Account"),
        "{message}"
    );
}
