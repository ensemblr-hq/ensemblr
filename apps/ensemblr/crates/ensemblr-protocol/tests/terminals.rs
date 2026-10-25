//! Phase 9's wire: every terminal request, answer and code survives a
//! round trip through its shared enum, under the tags step 0 froze; a
//! prompt's answer never shows in `Debug`; and a frame at the largest grid
//! fits a wire frame only within the daemon's byte budget.
#![expect(
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken sample"
)]

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::{
    CellPx, CursorShape, CursorView, Frame, GridSize, Input, Key, LinkSpan, Modes, Mods,
    MouseButton, MouseFormat, MouseInput, MouseKind, MouseReport, Palette, Row, Run, ScrollOp,
    ScrollView, Secret, SelectKind, SelectOp, SelectionView, Side, SpawnFailure, Style, TermColor,
    TerminalFont, TerminalId, TerminalKind, TerminalState, TuiHarness, Underline,
};
use ensemblr_protocol::frame::MAX_FRAME;
use ensemblr_protocol::{
    Dock, Failure, Request, RequestId, Response, ServerFrame, StartTerminal, TerminalFailure,
    TerminalInfo, TerminalOp, TerminalRequest, TerminalResponse, Update,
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

#[test]
fn every_start_reads_back() {
    let starts = [
        StartTerminal::Shell,
        StartTerminal::Setup,
        StartTerminal::Run {
            script: None,
            restart: true,
        },
        StartTerminal::Agent {
            harness: TuiHarness::Vibe,
        },
    ];
    for start in starts {
        round_trip(&Request::Terminal(TerminalRequest::Start {
            workspace: workspace(),
            start,
        }));
    }
}

#[test]
fn every_op_reads_back() {
    let held = Mods {
        ctrl: true,
        alt: false,
        shift: true,
    };
    let ops = [
        TerminalOp::Input {
            input: Input::Text("héllo".into()),
        },
        TerminalOp::Input {
            input: Input::Paste("a\nb".into()),
        },
        TerminalOp::Input {
            input: Input::Key {
                key: Key::F(12),
                mods: held,
            },
        },
        TerminalOp::Input {
            input: Input::Mouse(MouseInput {
                kind: MouseKind::Release,
                button: Some(MouseButton::WheelDown),
                line: 3,
                col: 7,
                mods: held,
            }),
        },
        TerminalOp::Input {
            input: Input::Focus(false),
        },
        TerminalOp::Resize {
            size: GridSize {
                cols: 120,
                rows: 30,
            },
            cell: CellPx {
                width: 9,
                height: 18,
            },
        },
        TerminalOp::Scroll {
            scroll: ScrollOp::Lines(-3),
        },
        TerminalOp::Scroll {
            scroll: ScrollOp::Pages(2),
        },
        TerminalOp::Scroll {
            scroll: ScrollOp::Top,
        },
        TerminalOp::Wheel {
            lines: -5,
            line: 4,
            col: 10,
            mods: Mods::default(),
        },
        TerminalOp::Select {
            select: SelectOp::Start {
                line: 1,
                col: 2,
                side: Side::Right,
                kind: SelectKind::Semantic,
            },
        },
        TerminalOp::Select {
            select: SelectOp::Update {
                line: 9,
                col: 0,
                side: Side::Left,
            },
        },
        TerminalOp::Select {
            select: SelectOp::All,
        },
        TerminalOp::Copy,
        TerminalOp::AnswerPrompt {
            value: Secret::new("hunter2".into()),
        },
    ];
    for op in ops {
        round_trip(&Request::Terminal(TerminalRequest::Op {
            terminal: terminal(),
            op,
        }));
    }
}

#[test]
fn a_subscription_names_its_palette_and_a_missing_flag_reads_as_off() {
    let palette = Palette {
        dark: true,
        fg: [230, 230, 230],
        bg: [20, 20, 22],
        cursor: [255, 200, 0],
        ansi: [[1, 2, 3]; 16],
    };
    round_trip(&Request::Terminal(TerminalRequest::Subscribe {
        terminal: terminal(),
        size: GridSize::DEFAULT,
        cell: CellPx::default(),
        palette: Some(palette),
    }));

    let stop: Request = serde_json::from_value(
        json!({"type": "terminal", "request": "stop", "terminal": TERMINAL}),
    )
    .expect("close defaults to false");
    let read: Request = serde_json::from_value(
        json!({"type": "terminal", "request": "read", "terminal": TERMINAL, "lines": 5}),
    )
    .expect("ansi defaults to false");

    assert_eq!(
        stop,
        Request::Terminal(TerminalRequest::Stop {
            terminal: terminal(),
            close: false
        })
    );
    assert_eq!(
        read,
        Request::Terminal(TerminalRequest::Read {
            terminal: terminal(),
            ansi: false,
            lines: 5
        })
    );
}

#[test]
fn junk_at_the_trust_boundary_is_refused() {
    for junk in [
        json!({"type": "terminal", "request": "op", "terminal": TERMINAL, "op": {"op": "format_disk"}}),
        json!({"type": "terminal", "request": "start", "workspace": WORKSPACE, "start": {"kind": "root"}}),
        json!({"type": "terminal", "request": "op", "terminal": "../../etc/passwd", "op": {"op": "copy"}}),
        json!({"type": "terminal", "request": "op", "terminal": TERMINAL,
               "op": {"op": "input", "input": {"key": {"key": "launch"}}}}),
    ] {
        assert!(
            serde_json::from_value::<Request>(junk.clone()).is_err(),
            "{junk}"
        );
    }
}

#[test]
fn every_terminal_answer_reads_back() {
    let answers = [
        TerminalResponse::List {
            terminals: vec![
                info(TerminalKind::Setup),
                info(TerminalKind::Run {
                    script: "dev".into(),
                }),
            ],
        },
        TerminalResponse::Subscribed {
            frame: Box::new(sample_frame()),
        },
        TerminalResponse::Copied { text: None },
        TerminalResponse::Answered { answered: false },
        TerminalResponse::Text {
            text: "\u{1b}[31mred\u{1b}[0m\n".into(),
        },
    ];
    for answer in answers {
        round_trip(&Response::Terminal(answer));
    }
}

#[test]
fn every_terminal_code_reads_back_and_says_what_went_wrong() {
    let codes = [
        (
            TerminalFailure::UnknownTerminal {
                terminal: terminal(),
            },
            format!("no terminal {TERMINAL}"),
        ),
        (
            TerminalFailure::Conflict { holder: terminal() },
            format!("terminal {TERMINAL} already runs one"),
        ),
        (
            TerminalFailure::NoSetupScript,
            "no setup script is configured".to_owned(),
        ),
        (
            TerminalFailure::NoRunScripts,
            "no run scripts are configured".to_owned(),
        ),
        (
            TerminalFailure::UnknownRunScript { name: "dev".into() },
            "no run script \"dev\"".to_owned(),
        ),
        (
            TerminalFailure::NotAvailableLocally {
                name: "cloud-only".into(),
            },
            "\"cloud-only\" isn't available on this machine".to_owned(),
        ),
        (
            TerminalFailure::ReadOnly,
            "the terminal is read only".to_owned(),
        ),
        (
            TerminalFailure::Exited,
            "the terminal's process has ended".to_owned(),
        ),
        (TerminalFailure::Busy, "the terminal is busy".to_owned()),
        (
            TerminalFailure::PasteTooLarge { limit: 4_194_304 },
            "the paste is over 4194304 bytes".to_owned(),
        ),
        (
            TerminalFailure::SpawnFailed {
                failure: SpawnFailure::PtyUnavailable,
            },
            "the terminal didn't start (PtyUnavailable)".to_owned(),
        ),
        (
            TerminalFailure::AgentsDisabled,
            "terminal agents are off".to_owned(),
        ),
        (
            TerminalFailure::HarnessNotFound {
                harness: TuiHarness::Codex,
            },
            "codex isn't installed".to_owned(),
        ),
    ];
    for (code, said) in codes {
        let failure = Failure::Terminal(code);
        let written = round_trip(&failure);
        assert_eq!(written["code"], "terminal", "{written}");
        assert_eq!(failure.to_string(), said);
    }
}

#[test]
fn a_detail_carries_its_dock_and_each_terminal_state_reads_back() {
    let dock = Dock {
        terminals: vec![
            info(TerminalKind::Agent {
                harness: TuiHarness::Claude,
            }),
            TerminalInfo {
                state: TerminalState::Failed {
                    failure: SpawnFailure::ShellMissing,
                },
                ..info(TerminalKind::Shell { ordinal: 1 })
            },
            TerminalInfo {
                state: TerminalState::Exited {
                    code: None,
                    signal: Some(9),
                },
                prompt: Some("Password:".into()),
                port: Some(5173),
                ..info(TerminalKind::Run {
                    script: "web".into(),
                })
            },
        ],
        font: TerminalFont {
            family: "Hack".into(),
            size: 13,
        },
    };

    let written = round_trip(&dock);

    assert_eq!(written["terminals"][1]["state"]["state"], "failed");
    assert_eq!(written["terminals"][2]["kind"]["kind"], "run");
}

#[test]
fn an_answer_to_a_prompt_never_shows_in_the_ops_debug_either() {
    let op = TerminalOp::AnswerPrompt {
        value: Secret::new("correct horse".into()),
    };

    assert!(!format!("{op:?}").contains("correct horse"));
    assert!(
        !format!(
            "{:?}",
            Request::Terminal(TerminalRequest::Op {
                terminal: terminal(),
                op
            })
        )
        .contains("horse")
    );
}

/// `ensemblr_terminal::FRAME_BUDGET`: the most bytes of rows the daemon
/// puts in one frame. The protocol can't see the crate that owns it.
const FRAME_BUDGET: usize = 2 * 1024 * 1024;

/// The largest grid's row `line` with every cell in a style of its own and
/// a three-byte glyph: the most bytes a row can take.
fn worst_row(line: u16) -> Row {
    let runs = (0..GridSize::MAX_COLS)
        .map(|col| {
            let [high, low] = col.to_be_bytes();
            Run {
                col,
                text: "█".into(),
                style: Style {
                    fg: TermColor::Rgb(low, high, 255),
                    bg: TermColor::Rgb(255 - low, 254, high),
                    bold: true,
                    italic: true,
                    dim: true,
                    strike: true,
                    underline: Underline::Curly,
                },
                wide: false,
            }
        })
        .collect();
    Row {
        line,
        runs,
        links: Vec::new(),
    }
}

/// `rows` as the update frame the daemon writes, with every optional part.
fn update_of(rows: Vec<Row>) -> Vec<u8> {
    let frame = Frame {
        size: GridSize {
            cols: GridSize::MAX_COLS,
            rows: GridSize::MAX_ROWS,
        },
        full: true,
        rows,
        cursor: Some(CursorView {
            line: 499,
            col: 999,
            shape: CursorShape::HollowBlock,
            wide: true,
        }),
        selection: Some(SelectionView {
            start: (-100_000, 0),
            end: (499, 999),
            block: true,
        }),
        scroll: ScrollView {
            offset: u32::MAX,
            history: u32::MAX,
        },
        modes: Modes {
            alt_screen: true,
            app_cursor: true,
            bracketed_paste: true,
            alternate_scroll: true,
            focus_in_out: true,
            mouse: MouseReport::Motion,
            mouse_format: MouseFormat::Sgr,
        },
    };
    let update = ServerFrame::Update {
        subscription: RequestId(u64::MAX),
        update: Update::TerminalFrame {
            frame: Box::new(frame),
        },
    };
    serde_json::to_vec(&update).expect("it serializes")
}

#[test]
fn the_largest_grid_fits_a_wire_frame_only_within_the_daemons_budget() {
    let row = serde_json::to_vec(&worst_row(0))
        .expect("it serializes")
        .len();
    let whole = row * usize::from(GridSize::MAX_ROWS);
    let limit = usize::try_from(MAX_FRAME).expect("16 MiB fits");

    // Every row of the largest grid at once doesn't fit, so the clamp
    // alone can't keep a frame on the wire: the daemon's budget does.
    assert!(whole > limit, "{whole} bytes would fit {limit}");
    // The budget always takes at least one row, so a frame moves on.
    assert!(row < FRAME_BUDGET, "a row is {row} bytes");
    // A frame filled to the budget, one row over it at worst, fits.
    let rows = FRAME_BUDGET / row + 1;
    let budgeted = update_of((0..).take(rows).map(worst_row).collect());
    assert!(budgeted.len() < limit, "{} bytes", budgeted.len());
}

fn info(kind: TerminalKind) -> TerminalInfo {
    TerminalInfo {
        id: terminal(),
        kind,
        state: TerminalState::Running,
        title: None,
        prompt: None,
        port: None,
        restored: false,
    }
}

fn sample_frame() -> Frame {
    Frame {
        size: GridSize::DEFAULT,
        full: false,
        rows: vec![Row {
            line: 2,
            runs: vec![
                Run {
                    col: 0,
                    text: "see ".into(),
                    style: Style::default(),
                    wide: false,
                },
                Run {
                    col: 4,
                    text: "界".into(),
                    style: Style {
                        fg: TermColor::Ansi(196),
                        ..Style::default()
                    },
                    wide: true,
                },
            ],
            links: vec![LinkSpan {
                start: 7,
                end: 20,
                url: "https://a.b/".into(),
            }],
        }],
        cursor: Some(CursorView {
            line: 2,
            col: 6,
            shape: CursorShape::Beam,
            wide: false,
        }),
        selection: None,
        scroll: ScrollView {
            offset: 0,
            history: 1200,
        },
        modes: Modes::default(),
    }
}
