//! Phase 9's wire: every terminal request, answer and code survives a
//! round trip through its shared enum, under the tags step 0 froze.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::{
    CellPx, Frame, GridSize, Input, Key, Modes, Mods, ScrollView, Secret, TerminalId, TerminalKind,
    TerminalState, TuiHarness,
};
use ensemblr_protocol::{
    Failure, Request, Response, StartTerminal, TerminalFailure, TerminalInfo, TerminalOp,
    TerminalRequest, TerminalResponse, Update,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const TERMINAL: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e";
const WORKSPACE: &str = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f";

fn terminal() -> TerminalId {
    TERMINAL.parse().expect("a sample id")
}

fn workspace() -> WorkspaceId {
    WORKSPACE.parse().expect("a sample id")
}

/// `value` as JSON, which reads back as itself.
fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(value: &T) -> Value {
    let written = serde_json::to_value(value).expect("it serializes");
    let read: T = serde_json::from_value(written.clone()).expect("it reads back");
    assert_eq!(&read, value);
    written
}

#[test]
fn a_terminal_request_nests_under_its_own_tag() {
    let stop = Request::Terminal(TerminalRequest::Stop {
        terminal: terminal(),
        close: true,
    });
    let start = Request::Terminal(TerminalRequest::Start {
        workspace: workspace(),
        start: StartTerminal::Run {
            script: Some("dev".into()),
            restart: false,
        },
    });
    let typed = Request::Terminal(TerminalRequest::Op {
        terminal: terminal(),
        op: TerminalOp::Input {
            input: Input::Key {
                key: Key::Char('c'),
                mods: Mods {
                    ctrl: true,
                    ..Mods::default()
                },
            },
        },
    });

    assert_eq!(
        round_trip(&stop),
        json!({"type": "terminal", "request": "stop", "terminal": TERMINAL, "close": true})
    );
    assert_eq!(
        round_trip(&start),
        json!({"type": "terminal", "request": "start", "workspace": WORKSPACE,
               "start": {"kind": "run", "script": "dev", "restart": false}})
    );
    assert_eq!(
        round_trip(&typed),
        json!({"type": "terminal", "request": "op", "terminal": TERMINAL,
               "op": {"op": "input", "input": {"key": {"key": {"char": "c"}, "mods": {"ctrl": true}}}}})
    );
}

#[test]
fn every_terminal_request_reads_back() {
    let requests = [
        TerminalRequest::List {
            workspace: workspace(),
        },
        TerminalRequest::Subscribe {
            terminal: terminal(),
            size: GridSize::DEFAULT,
            cell: CellPx {
                width: 8,
                height: 16,
            },
            palette: None,
        },
        TerminalRequest::Read {
            terminal: terminal(),
            ansi: false,
            lines: 100,
        },
        TerminalRequest::Start {
            workspace: workspace(),
            start: StartTerminal::Agent {
                harness: TuiHarness::Claude,
            },
        },
        TerminalRequest::Op {
            terminal: terminal(),
            op: TerminalOp::Copy,
        },
    ];
    for request in requests {
        round_trip(&Request::Terminal(request));
    }
}

#[test]
fn a_prompts_answer_never_shows_in_debug() {
    let answer = Request::Terminal(TerminalRequest::Op {
        terminal: terminal(),
        op: TerminalOp::AnswerPrompt {
            value: Secret::new("hunter2".into()),
        },
    });

    assert!(!format!("{answer:?}").contains("hunter2"));
    round_trip(&answer);
}

#[test]
fn a_terminal_answer_and_a_terminal_code_nest_under_their_own_tags() {
    let copied = Response::Terminal(TerminalResponse::Copied {
        text: Some("hello".into()),
    });
    let conflict = Failure::Terminal(TerminalFailure::Conflict { holder: terminal() });
    let unknown = Failure::Terminal(TerminalFailure::UnknownTerminal {
        terminal: terminal(),
    });

    assert_eq!(
        round_trip(&copied),
        json!({"type": "terminal", "answer": "copied", "text": "hello"})
    );
    assert_eq!(
        round_trip(&conflict),
        json!({"code": "terminal", "problem": "conflict", "holder": TERMINAL})
    );
    assert_eq!(
        round_trip(&unknown),
        json!({"code": "terminal", "problem": "unknown_terminal", "terminal": TERMINAL})
    );
    assert_eq!(
        conflict.to_string(),
        format!("terminal {TERMINAL} already runs one")
    );
}

#[test]
fn a_frame_update_and_a_terminals_info_read_back() {
    let frame = Update::TerminalFrame {
        frame: Box::new(Frame {
            size: GridSize::DEFAULT,
            full: true,
            rows: Vec::new(),
            cursor: None,
            selection: None,
            scroll: ScrollView::default(),
            modes: Modes::default(),
        }),
    };
    let info = Response::Terminal(TerminalResponse::Started {
        info: TerminalInfo {
            id: terminal(),
            kind: TerminalKind::Shell { ordinal: 2 },
            state: TerminalState::Exited {
                code: Some(0),
                signal: None,
            },
            title: Some("vim".into()),
            prompt: None,
            port: None,
            restored: true,
        },
    });

    assert_eq!(round_trip(&frame)["type"], "terminal_frame");
    round_trip(&info);
}
