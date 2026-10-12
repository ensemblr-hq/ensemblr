//! `Client` against a fake daemon on a temporary socket that speaks the
//! protocol frame by frame, so each test decides exactly what arrives when.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::PathBuf;
use std::time::Duration;

use concierge_client::{
    AutomationInfo, AutomationSpec, ClaudeCheck, ClaudeOptions, ClaudeStatus, Client, ClientError,
    Entry, EntryId, EntryKind, FileMatch, HistoryCursor, HistoryPage, Place, RunCause, RunInfo,
    RunState, SearchHit, SnippetPart, TaskEvent, TaskInfo, TaskState, TaskStatus, TriggerSpec,
    Update,
};
use concierge_core::{AccessLevel, ApprovalMode, AutomationId, MachineId, TaskId, ThinkingLevel};
use concierge_protocol::frame::{read_message, write_message};
use concierge_protocol::handshake::{Hello, HelloReply};
use concierge_protocol::{ClientFrame, Outcome, Request, RequestId, Response, ServerFrame};
use tempfile::TempDir;
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(10);

/// How many updates the client holds for a subscription that isn't read.
const UPDATE_BUFFER: usize = 1024;

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";
const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

/// A socket nothing has connected to yet.
struct FakeDaemon {
    _directory: TempDir,
    socket: PathBuf,
    listener: UnixListener,
}

impl FakeDaemon {
    fn bind() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let socket = directory.path().join("daemon.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        Self {
            _directory: directory,
            socket,
            listener,
        }
    }

    /// The next client, after its handshake.
    async fn accept(&self) -> Peer {
        let (mut stream, _) = self.listener.accept().await.unwrap();
        let _hello: Hello = read_message(&mut stream).await.unwrap().unwrap();
        let welcome = HelloReply::Welcome {
            protocol: concierge_client::PROTOCOL_VERSION,
            daemon: "fake".to_owned(),
        };
        write_message(&mut stream, &welcome).await.unwrap();
        Peer { stream }
    }
}

/// One connected client, seen from the daemon's side.
struct Peer {
    stream: UnixStream,
}

impl Peer {
    async fn request(&mut self) -> ClientFrame {
        read_message(&mut self.stream).await.unwrap().unwrap()
    }

    async fn respond(&mut self, id: RequestId, response: Response) {
        let frame = ServerFrame::Response {
            id,
            outcome: Outcome::Ok(response),
        };
        write_message(&mut self.stream, &frame).await.unwrap();
    }

    async fn update(&mut self, subscription: RequestId, update: Update) {
        let frame = ServerFrame::Update {
            subscription,
            update,
        };
        write_message(&mut self.stream, &frame).await.unwrap();
    }
}

fn task_id() -> TaskId {
    TASK.parse().unwrap()
}

fn task_info(title: &str) -> TaskInfo {
    TaskInfo {
        id: task_id(),
        title: Some(title.to_owned()),
        archived: false,
        pinned: None,
        place: 0,
        project: None,
        folders: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Ask,
        model: None,
        thinking_level: None,
        status: TaskStatus::Idle,
        created: 0,
        last_activity: 0,
    }
}

fn task_state(title: &str) -> TaskState {
    TaskState {
        task: task_info(title),
        last_entry: None,
        partial: None,
        prompts: Vec::new(),
        questions: Vec::new(),
        options: ClaudeOptions::default(),
        context_window: None,
        subagents: Vec::new(),
    }
}

fn entry(sequence: u64) -> Entry {
    let machine: MachineId = MACHINE.parse().unwrap();
    Entry {
        id: EntryId { machine, sequence },
        at: sequence,
        kind: EntryKind::Renamed {
            title: format!("entry {sequence}"),
        },
        subagent: None,
    }
}

fn text(delta: &str) -> Update {
    Update::Text {
        delta: delta.to_owned(),
    }
}

async fn within<T>(future: impl Future<Output = T>) -> T {
    timeout(PATIENCE, future).await.unwrap()
}

#[tokio::test]
async fn updates_that_arrive_before_the_subscribe_response_are_delivered() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::SubscribeTask { task: task_id() });
        peer.update(frame.id, text("early")).await;
        peer.respond(
            frame.id,
            Response::TaskSubscribed {
                state: Box::new(task_state("t")),
            },
        )
        .await;
        peer.update(frame.id, text("late")).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client.subscribe_task(task_id()).await.unwrap();
        let first = subscription.next().await.unwrap();
        let second = subscription.next().await.unwrap();
        (first, second)
    };

    let (_peer, (first, second)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first, TaskEvent::Update(text("early")));
    assert_eq!(second, TaskEvent::Update(text("late")));
}

#[tokio::test]
async fn each_response_goes_to_the_request_it_answers() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let first = peer.request().await;
        let second = peer.request().await;
        // Answer in the other order, each with a list that names the
        // request it answers.
        for frame in [second, first] {
            let Request::ListTasks { archived } = frame.request else {
                panic!("expected a task list request, got {:?}", frame.request);
            };
            let title = if archived { "archived" } else { "current" };
            peer.respond(
                frame.id,
                Response::Tasks {
                    tasks: vec![task_info(title)],
                },
            )
            .await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        tokio::join!(client.list_tasks(false), client.list_tasks(true))
    };

    let (_peer, (current, archived)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(current.unwrap()[0].title.as_deref(), Some("current"));
    assert_eq!(archived.unwrap()[0].title.as_deref(), Some("archived"));
}

#[tokio::test]
async fn history_until_reads_every_page_and_keeps_the_entries_up_to_last_oldest_first() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        for _ in 0..2 {
            let frame = peer.request().await;
            let Request::History { before, .. } = frame.request else {
                panic!("expected a history request, got {:?}", frame.request);
            };
            let page = match before {
                None => HistoryPage {
                    entries: vec![entry(5), entry(4), entry(3)],
                    older: Some(HistoryCursor::new("page 2".to_owned())),
                },
                Some(cursor) => {
                    assert_eq!(cursor.as_str(), "page 2");
                    HistoryPage {
                        entries: vec![entry(2), entry(1)],
                        older: None,
                    }
                }
            };
            peer.respond(frame.id, Response::History { page }).await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.history_until(task_id(), Some(entry(4).id)).await
    };

    let (_peer, history) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(history.unwrap(), [entry(1), entry(2), entry(3), entry(4)]);
}

#[tokio::test]
async fn history_until_an_entry_that_isnt_there_is_an_error() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let page = HistoryPage {
            entries: vec![entry(2), entry(1)],
            older: None,
        };
        peer.respond(frame.id, Response::History { page }).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.history_until(task_id(), Some(entry(9).id)).await
    };

    let (_peer, history) = within(async { tokio::join!(server, client) }).await;

    assert!(
        matches!(history, Err(ClientError::Unexpected)),
        "{history:?}"
    );
}

#[tokio::test]
async fn a_dropped_connection_is_reported_and_then_the_subscription_comes_back() {
    let daemon = FakeDaemon::bind();
    let server = async {
        for title in ["before", "after"] {
            let mut peer = daemon.accept().await;
            let frame = peer.request().await;
            assert_eq!(frame.request, Request::SubscribeTask { task: task_id() });
            peer.respond(
                frame.id,
                Response::TaskSubscribed {
                    state: Box::new(task_state(title)),
                },
            )
            .await;
            if title == "after" {
                return peer;
            }
            // Dropping the peer hangs up on the client.
        }
        unreachable!("the loop returns on its last round");
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client.subscribe_task(task_id()).await.unwrap();
        let first = subscription.next().await.unwrap();
        let second = subscription.next().await.unwrap();
        (first, second)
    };

    let (_peer, (first, second)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first, TaskEvent::Disconnected);
    assert_eq!(second, TaskEvent::Resubscribed(task_state("after")));
}

#[tokio::test]
async fn a_subscription_that_falls_too_far_behind_is_dropped_and_resubscribed() {
    let daemon = FakeDaemon::bind();
    let client = Client::connect(&daemon.socket, "test");
    let (mut peer, client) = within(async { tokio::join!(daemon.accept(), client) }).await;
    let client = client.unwrap();
    let opening = async {
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::TaskSubscribed {
                state: Box::new(task_state("t")),
            },
        )
        .await;
        frame.id
    };
    let (id, subscription) =
        within(async { tokio::join!(opening, client.subscribe_task(task_id())) }).await;
    let mut subscription = subscription.unwrap();

    // One more update than the client holds, and nobody reading them.
    for number in 0..=UPDATE_BUFFER {
        peer.update(id, text(&number.to_string())).await;
    }
    let unsubscribe = within(peer.request()).await;

    assert_eq!(
        unsubscribe.request,
        Request::Unsubscribe { subscription: id }
    );
    for number in 0..UPDATE_BUFFER {
        let event = within(subscription.next()).await.unwrap();
        assert_eq!(event, TaskEvent::Update(text(&number.to_string())));
    }
    assert_eq!(
        within(subscription.next()).await.unwrap(),
        TaskEvent::Disconnected
    );
    let reopening = async {
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::SubscribeTask { task: task_id() });
        peer.respond(
            frame.id,
            Response::TaskSubscribed {
                state: Box::new(task_state("again")),
            },
        )
        .await;
    };
    let ((), event) = within(async { tokio::join!(reopening, subscription.next()) }).await;
    assert_eq!(event.unwrap(), TaskEvent::Resubscribed(task_state("again")));
}

#[tokio::test]
async fn a_search_returns_the_hits_the_daemon_answers_with() {
    let daemon = FakeDaemon::bind();
    let hit = SearchHit {
        task: task_id(),
        entry: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 3,
        },
        at: 9,
        snippet: vec![SnippetPart::Match("invoice".to_owned())],
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let Request::Search { query, limit } = frame.request else {
            panic!("expected a search request, got {:?}", frame.request);
        };
        assert_eq!((query.as_str(), limit), ("invoice", 5));
        peer.respond(
            frame.id,
            Response::SearchResults {
                hits: vec![hit.clone()],
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.search("invoice", 5).await
    };

    let (_peer, hits) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(hits.unwrap(), vec![hit]);
}

#[tokio::test]
async fn find_files_returns_the_matches_the_daemon_answers_with() {
    let daemon = FakeDaemon::bind();
    let found = FileMatch {
        path: "/home/me/Taxes/receipt.pdf".into(),
        place: Place::Folder,
        shown: "receipt.pdf".to_owned(),
        mention: "/home/me/Taxes/receipt.pdf".to_owned(),
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::FindFiles {
                task: task_id(),
                query: "rec".to_owned(),
                limit: 10,
            }
        );
        let files = vec![found.clone()];
        peer.respond(frame.id, Response::Files { files }).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.find_files(task_id(), "rec", 10).await
    };

    let (_peer, files) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(files.unwrap(), vec![found]);
}

#[tokio::test]
async fn a_model_thinking_level_and_attachments_reach_the_daemon_as_asked() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let mut requests = Vec::new();
        for _ in 0..3 {
            let frame = peer.request().await;
            requests.push(frame.request);
            peer.respond(frame.id, Response::Done).await;
        }
        (peer, requests)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client
            .set_model(task_id(), Some("opus".to_owned()))
            .await
            .unwrap();
        client
            .set_thinking_level(task_id(), Some(ThinkingLevel::Xhigh))
            .await
            .unwrap();
        client
            .send_message(task_id(), "File this", vec!["/home/me/a.pdf".into()])
            .await
            .unwrap();
    };

    let ((_peer, requests), ()) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(
        requests,
        [
            Request::SetModel {
                task: task_id(),
                model: Some("opus".to_owned()),
            },
            Request::SetThinkingLevel {
                task: task_id(),
                level: Some(ThinkingLevel::Xhigh),
            },
            Request::SendMessage {
                task: task_id(),
                text: "File this".to_owned(),
                attachments: vec!["/home/me/a.pdf".into()],
            },
        ]
    );
}

#[tokio::test]
async fn a_claude_check_against_the_wrong_kind_of_answer_is_unexpected() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::CheckClaude);
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.check_claude().await
    };

    let (_peer, status) = within(async { tokio::join!(server, client) }).await;

    assert!(matches!(status, Err(ClientError::Unexpected)));
}

#[tokio::test]
async fn a_claude_check_returns_the_status_the_daemon_answers_with() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            Response::Claude {
                check: Box::new(ClaudeCheck {
                    status: ClaudeStatus::LoggedOut,
                    program: Some("/usr/bin/claude".into()),
                    version: Some("2.1.296".to_owned()),
                    oldest_supported: "2.1.290".to_owned(),
                    outdated: false,
                    account: None,
                    sign_in: None,
                    restarting: false,
                }),
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.check_claude().await
    };

    let (_peer, check) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(check.unwrap().status, ClaudeStatus::LoggedOut);
}

const AUTOMATION: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000a1";
const RUN: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000c1";

fn spec() -> AutomationSpec {
    AutomationSpec {
        name: "Receipts".to_owned(),
        prompt: "Sort the new receipts".to_owned(),
        project: None,
        folders: Vec::new(),
        access: AccessLevel::FolderAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::TerminalCommand,
    }
}

fn automation_info() -> AutomationInfo {
    AutomationInfo {
        id: AUTOMATION.parse().unwrap(),
        slug: "receipts".to_owned(),
        spec: spec(),
        home_machine: MACHINE.parse().unwrap(),
        enabled: true,
        armed: true,
        problem: None,
        next_run: None,
        last_run: None,
        webhook: None,
    }
}

fn run_info() -> RunInfo {
    RunInfo {
        id: RUN.parse().unwrap(),
        automation: AUTOMATION.parse().unwrap(),
        task: task_id(),
        cause: RunCause::RunNow,
        started: 7,
        title: None,
        task_deleted: false,
        status: TaskStatus::Working,
        outcome: None,
        state: RunState::Running,
    }
}

#[tokio::test]
async fn creating_an_automation_sends_the_spec_and_returns_the_automation() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::CreateAutomation {
                spec: spec(),
                connectors: None
            }
        );
        peer.respond(
            frame.id,
            Response::Automation {
                automation: Box::new(automation_info()),
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.create_automation(spec()).await
    };

    let (_peer, created) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(created.unwrap(), automation_info());
}

#[tokio::test]
async fn run_now_and_the_terminal_trigger_are_different_requests() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        for expected in [
            Request::RunAutomationNow { automation },
            Request::TriggerAutomation { automation },
        ] {
            let frame = peer.request().await;
            assert_eq!(frame.request, expected);
            peer.respond(frame.id, Response::Run { run: run_info() })
                .await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let now = client.run_automation_now(automation).await;
        let triggered = client.trigger_automation(automation).await;
        (now, triggered)
    };

    let (_peer, (now, triggered)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(now.unwrap(), run_info());
    assert_eq!(triggered.unwrap(), run_info());
}

#[tokio::test]
async fn an_automations_runs_come_back_as_the_daemon_lists_them() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::AutomationRuns {
                automation,
                limit: 5
            }
        );
        peer.respond(
            frame.id,
            Response::Runs {
                runs: vec![run_info()],
            },
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.automation_runs(automation, 5).await
    };

    let (_peer, runs) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(runs.unwrap(), vec![run_info()]);
}

#[tokio::test]
async fn the_run_of_a_task_is_asked_for_by_task_and_may_be_none() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        for answer in [Some(run_info()), None] {
            let frame = peer.request().await;
            assert_eq!(frame.request, Request::RunOfTask { task: task_id() });
            peer.respond(frame.id, Response::RunOfTask { run: answer })
                .await;
        }
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let first = client.run_of_task(task_id()).await;
        let second = client.run_of_task(task_id()).await;
        (first, second)
    };

    let (_peer, (first, second)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(first.unwrap(), Some(run_info()));
    assert_eq!(second.unwrap(), None);
}

#[tokio::test]
async fn turning_an_automation_off_and_placing_it_send_their_own_requests() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let off = AutomationInfo {
        enabled: false,
        armed: false,
        ..automation_info()
    };
    let answered = off.clone();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::SetAutomationEnabled {
                automation,
                enabled: false
            }
        );
        peer.respond(
            frame.id,
            Response::Automation {
                automation: Box::new(answered),
            },
        )
        .await;
        let frame = peer.request().await;
        assert_eq!(
            frame.request,
            Request::PlaceAutomation {
                automation,
                before: None
            }
        );
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let turned = client.set_automation_enabled(automation, false).await;
        let placed = client.place_automation(automation, None).await;
        (turned, placed)
    };

    let (_peer, (turned, placed)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(turned.unwrap(), off);
    placed.unwrap();
}

#[tokio::test]
async fn deleting_an_automation_against_the_wrong_kind_of_answer_is_unexpected() {
    let daemon = FakeDaemon::bind();
    let automation: AutomationId = AUTOMATION.parse().unwrap();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::DeleteAutomation { automation });
        peer.respond(frame.id, Response::Runs { runs: Vec::new() })
            .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.delete_automation(automation).await
    };

    let (_peer, deleted) = within(async { tokio::join!(server, client) }).await;

    assert!(matches!(deleted, Err(ClientError::Unexpected)));
}

#[tokio::test]
async fn the_client_reports_the_version_in_the_daemons_welcome() {
    let daemon = FakeDaemon::bind();
    let server = async { daemon.accept().await };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        client.daemon_version().await.unwrap()
    };

    let (_peer, version) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(version, "fake");
}

#[tokio::test]
async fn asking_for_a_restart_says_how_many_tasks_it_waits_for() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::RestartWhenIdle { now: false });
        peer.respond(frame.id, Response::Restarting { waiting: 3 })
            .await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::CancelRestart);
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let waiting = client.restart_daemon(false).await.unwrap();
        client.cancel_daemon_restart().await.unwrap();
        waiting
    };

    let (_peer, waiting) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(waiting, 3);
}

#[tokio::test]
async fn a_client_that_connects_later_sees_a_pending_restart() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::RestartStatus);
        peer.respond(frame.id, Response::Restarting { waiting: 1 })
            .await;
        let frame = peer.request().await;
        assert_eq!(frame.request, Request::RestartStatus);
        peer.respond(frame.id, Response::Done).await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let pending = client.daemon_restart_status().await.unwrap();
        let none = client.daemon_restart_status().await.unwrap();
        (pending, none)
    };

    let (_peer, (pending, none)) = within(async { tokio::join!(server, client) }).await;

    assert_eq!(pending, Some(1));
    assert_eq!(none, None);
}
