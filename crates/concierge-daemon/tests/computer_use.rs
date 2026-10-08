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

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::sync::Arc;
use std::time::Duration;

use concierge_client::{
    Client, ComputerUseEvent, ComputerUseSubscription, EntryKind, TaskInfo, TurnOutcome, Update,
};
use concierge_computer_use::wire::{self, CallReply, CallRequest, Hello, HelloReply};
use concierge_computer_use::{
    Backend, FakeBackend, FakeCall, FakeKillSwitch, KillSwitch, ToolCall, ToolFailure, ToolOutput,
};
use concierge_core::{AccessLevel, ApprovalMode, Grant, TaskId};
use concierge_daemon::ComputerUseSetup;
use serde_json::Value;
use support::{
    Fake, HANDSHAKE, Harness, PATIENCE, REPLY, eventually, turn_finished, updates_until,
};
use tokio::io::BufReader;
use tokio::net::UnixStream;
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::task::JoinHandle;
use tokio::time::timeout;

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
}

impl Default for Options<'_> {
    fn default() -> Self {
        Self {
            scenario: "",
            mcp: true,
            consent_patience: PATIENCE,
        }
    }
}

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
            overlay_patience: Duration::from_secs(1),
        }),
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
                AccessLevel::FullAccess,
                ApprovalMode::Ask,
                None,
                Vec::new(),
                grants,
            )
            .await
            .unwrap()
    }

    /// Sends a message and waits for its turn to end, starting `claude`
    /// if it wasn't running.
    async fn run_a_turn(&self, task: TaskId) {
        let mut subscription = self.client.subscribe_task(task).await.unwrap();
        self.client.send_message(task, "go").await.unwrap();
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
        match wire::read_message(&mut reader).await.unwrap() {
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
        let reply: CallReply = timeout(PATIENCE, wire::read_message(&mut self.reader))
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
    } = next_update(host).await
    else {
        panic!("expected the overlay");
    };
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
    }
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
            EntryKind::Notice { text } if text.contains("Computer use isn't installed"))),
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
        assert!(reason.contains("token"), "{reason}");
    }
    assert_eq!(rig.backend.calls(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_app_to_show_the_overlay_computer_use_refuses_and_touches_nothing() {
    let rig = rig(Options::default()).await;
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
    let rig = rig(Options::default()).await;
    let (task, shim) = rig.granted().await;
    let mut host = rig.client.subscribe_computer_use().await.unwrap();

    let call = shim.spawn(ToolCall::Screenshot);
    consent(&rig.client, &mut host, true).await;
    assert_eq!(
        next_update(&mut host).await,
        Update::ComputerUseOverlay {
            task,
            visible: true
        }
    );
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
        .send_message(task, "use the screen")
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
                EntryKind::Notice { text } if text.contains("kill switch")))),
        "{updates:?}"
    );
    eventually(|| rig.backend.open_sessions() == 0).await;
}
