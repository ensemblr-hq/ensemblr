//! The terminal requests (phase 9): each sends the request its name says
//! and reads the answer the daemon gives it, and a terminal subscription
//! comes back after a dropped connection with a full frame, at the size it
//! was last shown at.

use super::{FakeDaemon, within, workspace_id};
use ensemblr_client::{
    Client, ClientError, Failure, StartTerminal, TerminalEvent, TerminalFailure, TerminalInfo,
    TerminalOp,
};
use ensemblr_core::terminal::{
    CellPx, Frame, GridSize, Input, Modes, Row, Run, ScrollView, Secret, TerminalId, TerminalKind,
    TerminalState,
};
use ensemblr_protocol::{Request, Response, TerminalRequest, TerminalResponse, Update};

const TERMINAL: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000d1";

fn terminal_id() -> TerminalId {
    TERMINAL.parse().unwrap()
}

fn info() -> TerminalInfo {
    TerminalInfo {
        id: terminal_id(),
        kind: TerminalKind::Run {
            script: "dev".into(),
        },
        state: TerminalState::Running,
        title: None,
        prompt: Some("Password:".into()),
        port: Some(5173),
        command: None,
        restored: false,
        worktree: None,
    }
}

/// A frame whose one row says `text`.
fn frame(text: &str, full: bool) -> Frame {
    Frame {
        size: GridSize::DEFAULT,
        full,
        rows: vec![Row {
            line: 0,
            runs: vec![Run {
                col: 0,
                text: text.into(),
                ..Run::default()
            }],
            links: Vec::new(),
        }],
        cursor: None,
        selection: None,
        scroll: ScrollView::default(),
        modes: Modes::default(),
    }
}

fn answer(answer: TerminalResponse) -> Response {
    Response::Terminal(answer)
}

#[tokio::test]
async fn each_terminal_request_says_what_it_asks_and_reads_its_answer() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let answers = [
            answer(TerminalResponse::Started { info: info() }),
            answer(TerminalResponse::List {
                terminals: vec![info()],
            }),
            Response::Done,
            Response::Done,
            answer(TerminalResponse::Copied {
                text: Some("selected".into()),
            }),
            answer(TerminalResponse::Answered { answered: false }),
            answer(TerminalResponse::Text {
                text: "last lines\n".into(),
            }),
        ];
        let mut asked = Vec::new();
        for response in answers {
            let frame = peer.request().await;
            asked.push(frame.request);
            peer.respond(frame.id, response).await;
        }
        asked
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let start = StartTerminal::Run {
            script: Some("dev".into()),
            restart: true,
        };
        let started = client.start_terminal(workspace_id(), start).await.unwrap();
        let listed = client.list_terminals(workspace_id()).await.unwrap();
        let typed = TerminalOp::Input {
            input: Input::Text("ls\r".into()),
        };
        client.terminal_op(terminal_id(), typed).await.unwrap();
        client.stop_terminal(terminal_id(), true).await.unwrap();
        let copied = client.copy_terminal(terminal_id()).await.unwrap();
        let secret = Secret::new("hunter2".into());
        let answered = client
            .answer_terminal_prompt(terminal_id(), secret)
            .await
            .unwrap();
        let text = client.read_terminal(terminal_id(), true, 40).await.unwrap();
        (started, listed, copied, answered, text)
    };

    let (asked, (started, listed, copied, answered, text)) =
        Box::pin(within(async { tokio::join!(server, client) })).await;

    let terminal = |request| Request::Terminal(request);
    assert_eq!(
        asked,
        [
            terminal(TerminalRequest::Start {
                workspace: workspace_id(),
                start: StartTerminal::Run {
                    script: Some("dev".into()),
                    restart: true,
                },
                worktree: None,
            }),
            terminal(TerminalRequest::List {
                workspace: workspace_id()
            }),
            terminal(TerminalRequest::Op {
                terminal: terminal_id(),
                op: TerminalOp::Input {
                    input: Input::Text("ls\r".into()),
                },
            }),
            terminal(TerminalRequest::Stop {
                terminal: terminal_id(),
                close: true,
            }),
            terminal(TerminalRequest::Op {
                terminal: terminal_id(),
                op: TerminalOp::Copy,
            }),
            terminal(TerminalRequest::Op {
                terminal: terminal_id(),
                op: TerminalOp::AnswerPrompt {
                    value: Secret::new("hunter2".into()),
                },
            }),
            terminal(TerminalRequest::Read {
                terminal: terminal_id(),
                ansi: true,
                lines: 40,
            }),
        ]
    );
    assert_eq!(started, info());
    assert_eq!(listed, [info()]);
    assert_eq!(copied.as_deref(), Some("selected"));
    assert!(!answered);
    assert_eq!(text, "last lines\n");
}

#[tokio::test]
async fn a_terminal_refusal_is_its_code_and_a_wrong_answer_is_unexpected() {
    let daemon = FakeDaemon::bind();
    let server = async {
        let mut peer = daemon.accept().await;
        let frame = peer.request().await;
        let conflict = TerminalFailure::Conflict {
            holder: terminal_id(),
        };
        peer.refuse(frame.id, Failure::Terminal(conflict)).await;
        let frame = peer.request().await;
        peer.respond(frame.id, Response::Done).await;
        let frame = peer.request().await;
        peer.respond(
            frame.id,
            answer(TerminalResponse::Answered { answered: true }),
        )
        .await;
        peer
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let start = StartTerminal::Run {
            script: None,
            restart: false,
        };
        let refused = client.start_terminal(workspace_id(), start).await;
        let not_a_copy = client.copy_terminal(terminal_id()).await;
        let not_done = client.terminal_op(terminal_id(), TerminalOp::Copy).await;
        (refused, not_a_copy, not_done)
    };

    let (_peer, (refused, not_a_copy, not_done)) =
        within(async { tokio::join!(server, client) }).await;

    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::Terminal(TerminalFailure::Conflict { holder })))
                if holder == terminal_id()
        ),
        "{refused:?}"
    );
    assert!(
        matches!(not_a_copy, Err(ClientError::Unexpected)),
        "{not_a_copy:?}"
    );
    assert!(
        matches!(not_done, Err(ClientError::Unexpected)),
        "{not_done:?}"
    );
}

#[tokio::test]
async fn a_terminal_subscription_comes_back_with_a_full_frame_at_the_size_last_shown() {
    let daemon = FakeDaemon::bind();
    let shown = GridSize {
        cols: 120,
        rows: 30,
    };
    let cell = CellPx {
        width: 8,
        height: 17,
    };
    let server = async {
        let mut peer = daemon.accept().await;
        let first = peer.request().await;
        peer.update(
            first.id,
            Update::TerminalFrame {
                frame: Box::new(frame("early", false)),
            },
        )
        .await;
        peer.respond(
            first.id,
            answer(TerminalResponse::Subscribed {
                frame: Box::new(frame("first", true)),
            }),
        )
        .await;
        peer.update(
            first.id,
            Update::TerminalFrame {
                frame: Box::new(frame("next", false)),
            },
        )
        .await;
        // Hanging up; the client subscribes again on a new connection.
        drop(peer);
        let mut peer = daemon.accept().await;
        let again = peer.request().await;
        peer.respond(
            again.id,
            answer(TerminalResponse::Subscribed {
                frame: Box::new(frame("again", true)),
            }),
        )
        .await;
        (first.request, again.request, peer)
    };
    let client = async {
        let client = Client::connect(&daemon.socket, "test").await.unwrap();
        let mut subscription = client
            .subscribe_terminal(terminal_id(), GridSize::DEFAULT, CellPx::default(), None)
            .await
            .unwrap();
        let first = subscription.first().clone();
        let early = subscription.next().await.unwrap();
        let next = subscription.next().await.unwrap();
        subscription.remember(shown, cell, None);
        let dropped = subscription.next().await.unwrap();
        let back = subscription.next().await.unwrap();
        let kept = subscription.first().clone();
        (
            subscription.terminal(),
            first,
            [early, next, dropped, back],
            kept,
        )
    };

    let ((asked_first, asked_again, _peer), (terminal, first, events, kept)) =
        within(async { tokio::join!(server, client) }).await;

    let subscribe = |size, cell| {
        Request::Terminal(TerminalRequest::Subscribe {
            terminal: terminal_id(),
            size,
            cell,
            palette: None,
        })
    };
    assert_eq!(asked_first, subscribe(GridSize::DEFAULT, CellPx::default()));
    assert_eq!(asked_again, subscribe(shown, cell));
    assert_eq!(terminal, terminal_id());
    assert_eq!(first, frame("first", true));
    assert_eq!(
        events,
        [
            TerminalEvent::Frame(Box::new(frame("early", false))),
            TerminalEvent::Frame(Box::new(frame("next", false))),
            TerminalEvent::Disconnected,
            TerminalEvent::Resubscribed(Box::new(frame("again", true))),
        ]
    );
    assert_eq!(kept, frame("again", true));
}

#[tokio::test]
async fn dropping_a_terminal_subscription_unsubscribes() {
    let daemon = FakeDaemon::bind();
    let client = Client::connect(&daemon.socket, "test");
    let (mut peer, client) = within(async { tokio::join!(daemon.accept(), client) }).await;
    let client = client.unwrap();
    let opening = async {
        let asked = peer.request().await;
        peer.respond(
            asked.id,
            answer(TerminalResponse::Subscribed {
                frame: Box::new(frame("first", true)),
            }),
        )
        .await;
        asked.id
    };
    let subscribing =
        client.subscribe_terminal(terminal_id(), GridSize::DEFAULT, CellPx::default(), None);
    let (id, subscription) = within(async { tokio::join!(opening, subscribing) }).await;

    drop(subscription.unwrap());

    let unsubscribe = within(peer.request()).await;
    assert_eq!(
        unsubscribe.request,
        Request::Unsubscribe { subscription: id }
    );
}
