//! The lines the `timeline-*` gallery draws: every entry kind and state of
//! the shared timeline, in Concierge's words, and one Ensemblr session in
//! Ensemblr's, as climb 4's target.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_ui::timeline::{
    Answer, Answered, Approval, ApprovalCard, ApprovalOutcome, Asked, Attachment, CallInput,
    CallState, Changes, Checkpoint, Choice, ChoiceStyle, DiffLine, DiffSide, Entry, Failure,
    FileDiff, FileLines, FileTile, Id, Line, Notice, Picture, Printed, Prompt, PromptState,
    Questions, Recovery, RichResult, Stored, SubAgent, SubAgentResult, TaskItem, TaskList,
    TaskState, TestRun, Thinking, TileChange, TileKind, ToolCall, ToolKind, Why, WhyTone, WorkLine,
    Working,
};
use gpui::RenderImage;
use image::{Frame, RgbaImage};

/// A line keyed `key`.
pub(super) fn line(key: &str, entry: Entry) -> Line {
    Line::new(Id::new(key.to_owned(), 0), entry)
}

/// A prompt saying `text`.
pub(super) fn prompt(key: &str, text: &str) -> Line {
    line(
        key,
        Entry::Prompt(Prompt {
            text: text.to_owned().into(),
            ..Prompt::default()
        }),
    )
}

/// A final answer saying `markdown`.
pub(super) fn answer(key: &str, markdown: &str) -> Line {
    line(
        key,
        Entry::Answer(Answer {
            markdown: markdown.to_owned().into(),
            last: true,
            latest: true,
            ..Answer::default()
        }),
    )
}

/// A call of `kind` that reads `verb target`, in `state`.
fn call(kind: ToolKind, (verb, target): (&str, Option<&str>), state: CallState) -> ToolCall {
    let mut call = ToolCall::new(kind, verb.to_owned());
    call.target = target.map(|target| target.to_owned().into());
    call.state = state;
    call
}

/// One call of each kind in `state`, worded as Concierge words it.
pub(super) fn every_kind(state: &CallState) -> Vec<Line> {
    let running = matches!(state, CallState::Running | CallState::AwaitingApproval);
    let tense = |now: &'static str, then: &'static str| if running { now } else { then };
    let calls = [
        (
            ToolKind::Read,
            tense("Reading", "Read"),
            Some("2026/march.pdf"),
        ),
        (
            ToolKind::Write,
            tense("Creating", "Created"),
            Some("totals.csv"),
        ),
        (
            ToolKind::Edit,
            tense("Changing", "Changed"),
            Some("notes/summary.md"),
        ),
        (
            ToolKind::Search,
            tense("Searching for", "Searched for"),
            Some("“invoice”"),
        ),
        (
            ToolKind::Shell,
            tense("Running a command", "Ran a command"),
            None,
        ),
        (
            ToolKind::Web,
            tense("Searching the web for", "Searched the web for"),
            Some("ECB rates March 2026"),
        ),
        (
            ToolKind::Mcp {
                server: "Gmail".into(),
            },
            tense("Searching Gmail for", "Searched Gmail for"),
            Some("invoices"),
        ),
        (
            ToolKind::SubAgent,
            tense("Asking a helper:", "Asked a helper:"),
            Some("Read the receipts"),
        ),
    ];
    calls
        .into_iter()
        .enumerate()
        .map(|(n, (kind, verb, target))| {
            let mut call = call(kind, (verb, target), state.clone());
            call.duration = Some(Duration::from_millis(400 + 900 * n as u64));
            line(&format!("call-{n}"), Entry::Tool(call))
        })
        .collect()
}

/// A read, opened to its details: its raw input behind Details and the
/// start of its output.
pub(super) fn opened_call() -> Line {
    let mut read = call(
        ToolKind::Read,
        ("Read", Some("2026/march.pdf")),
        CallState::Done,
    );
    read.input =
        CallInput::Json("{\n  \"file_path\": \"/home/ada/Taxes/2026/march.pdf\"\n}".into());
    read.output_head =
        Some("March 2026 · 14 invoices\nACME GmbH  €1,240.00\nNordwind AG  €980.00".into());
    read.target_full = Some("/home/ada/Taxes/2026/march.pdf".into());
    read.open = true;
    line("opened", Entry::Tool(read))
}

/// A failed call, opened to why.
pub(super) fn failed_opened() -> Line {
    let mut shell = call(
        ToolKind::Shell,
        ("Ran a command", None),
        CallState::Failed {
            reason: Some("python3: can't open file 'sum.py': No such file or directory".into()),
        },
    );
    shell.input = CallInput::Command("python3 sum.py totals.csv".into());
    shell.open = true;
    line("failed-opened", Entry::Tool(shell))
}

/// Thinking, folded, opened and still streaming.
pub(super) fn thinking() -> Vec<Line> {
    let text = "The invoices are in two folders. March's are PDFs; I'll read each and sum the totals. Then I'll check the VAT column against the bank statement.";
    let thought = |key: &str, open: bool, streaming: bool| {
        line(
            key,
            Entry::Thinking(Thinking {
                text: text.into(),
                took: (!streaming).then(|| Duration::from_secs(12)),
                streaming,
                open,
            }),
        )
    };
    vec![
        prompt("p", "Sum up March's invoices"),
        thought("folded", false, false),
        thought("open", true, false),
        thought("streaming", false, true),
    ]
}

/// Prompts: plain, with files and a sender, long and cut with Show more,
/// held, and refused.
pub(super) fn prompts() -> Vec<Line> {
    let long: String = (1..=22)
        .map(|n| format!("{n}. Check invoice {n} against the bank statement"))
        .collect::<Vec<_>>()
        .join("\n");
    let with = |key: &str, text: &str, state| {
        line(
            key,
            Entry::Prompt(Prompt {
                text: text.to_owned().into(),
                state,
                ..Prompt::default()
            }),
        )
    };
    vec![
        line(
            "plain",
            Entry::Prompt(Prompt {
                text: "Sum up March's invoices and put the totals in a CSV".into(),
                stored: vec![Stored {
                    name: "Tax rules".into(),
                    preview: "Swiss VAT is 8.1%.\nReduced rate 2.6%.".into(),
                    path: "/home/ada/Taxes/Tax rules.txt".into(),
                }],
                attachments: vec![Attachment {
                    path: "/home/ada/Taxes/bank-march.csv".into(),
                    picture: None,
                    is_picture: false,
                    mentioned: false,
                    icon: ensemblr_ui::file_icon::file("bank-march.csv").into(),
                    label: None,
                }],
                sender: Some("ada@example.com".into()),
                ..Prompt::default()
            }),
        ),
        with("long", &long, PromptState::Sent),
        with(
            "held",
            "And April's too",
            PromptState::Held("Waits for Ada's MacBook to finish".into()),
        ),
        with(
            "refused",
            "Make the bars red",
            PromptState::Refused {
                reason: "Not sent: Concierge isn't connected.".into(),
                recoveries: vec![
                    recovery("retry", "Retry", ChoiceStyle::Outline),
                    recovery("edit", "Edit", ChoiceStyle::Ghost),
                ],
            },
        ),
    ]
}

fn recovery(id: &str, label: &str, style: ChoiceStyle) -> Recovery {
    Recovery {
        id: id.to_owned().into(),
        label: label.to_owned().into(),
        tooltip: None,
        style,
        disabled: false,
        menu: Vec::new(),
    }
}

const ANSWER: &str = "March came to **€14,820.40** over 14 invoices, 9% up on February.\n\n\
| Vendor | Invoices | Total |\n| --- | ---: | ---: |\n| ACME GmbH | 6 | €8,240.00 |\n| Nordwind AG | 5 | €4,980.40 |\n| Papeterie Roux | 3 | €1,600.00 |\n\n\
The totals are in `totals.csv`.";

/// Answers: a final one with its actions, and one a stop cut short.
pub(super) fn answers() -> Vec<Line> {
    vec![
        prompt("p", "Sum up March's invoices"),
        answer("a", ANSWER),
        prompt("p2", "And the VAT?"),
        line(
            "stopped",
            Entry::Answer(Answer {
                markdown: "The VAT on March's invoices comes to".into(),
                stopped: true,
                last: true,
                ..Answer::default()
            }),
        ),
    ]
}

/// A settled turn, its work folded or opened.
pub(super) fn settled(open: bool) -> Vec<Line> {
    let mut lines = vec![
        prompt("p", "Sum up March's invoices"),
        line(
            "w",
            Entry::Work(WorkLine {
                worked: Some(Duration::from_secs(9)),
                calls: 4,
                failed_calls: 1,
                failure: None,
                open,
            }),
        ),
    ];
    if open {
        let done = every_kind(&CallState::Done);
        lines.extend(done.into_iter().take(3).map(Line::as_step));
        lines.push(failed_opened().as_step());
    }
    lines.push(answer(
        "a",
        "March came to **€14,820.40** over 14 invoices.",
    ));
    lines.push(tiles());
    lines
}

/// A sub-agent of each state, stacked, and one opened to its steps and its
/// report.
pub(super) fn sub_agents() -> Vec<Line> {
    let card = |key: &str, asked: &str, state, open, stacked| {
        line(
            key,
            Entry::SubAgent(SubAgent {
                asked: asked.to_owned().into(),
                kind: Some("general-purpose".into()),
                steps: 14,
                took: Some(Duration::from_secs(131)),
                state,
                open,
                stacked,
            }),
        )
    };
    let mut lines = vec![
        prompt("p", "Check every receipt against the bank"),
        card(
            "s1",
            "Read the March receipts",
            CallState::Running,
            false,
            true,
        ),
        card(
            "s2",
            "Match the bank statement",
            CallState::Done,
            false,
            true,
        ),
        card(
            "s3",
            "Check the VAT rates",
            CallState::Failed { reason: None },
            false,
            false,
        ),
        card(
            "s4",
            "Find the missing invoice",
            CallState::Done,
            true,
            false,
        ),
    ];
    lines.extend(
        every_kind(&CallState::Done)
            .into_iter()
            .take(2)
            .map(Line::as_step),
    );
    lines.push(
        line(
            "s4",
            Entry::SubAgentResult(SubAgentResult::Reported {
                markdown: "Invoice **R-0412** from Papeterie Roux is missing; the bank shows €212.00 paid on 14 March.".into(),
                state: CallState::Done,
            }),
        )
        .as_step(),
    );
    lines
}

/// The task list, open while its turn runs and folded after.
pub(super) fn tasks() -> Vec<Line> {
    let item = |text: &str, state| TaskItem {
        text: text.to_owned().into(),
        state,
    };
    let items = vec![
        item("Read March's invoices", TaskState::Done),
        item("Sum the totals by vendor", TaskState::Done),
        item("Check the VAT column", TaskState::Doing),
        item("Write totals.csv", TaskState::ToDo),
    ];
    vec![
        prompt("p", "Sum up March's invoices"),
        line(
            "open",
            Entry::Tasks(TaskList {
                items: items.clone(),
                open: true,
            }),
        ),
        line("folded", Entry::Tasks(TaskList { items, open: false })),
    ]
}

/// The approval card waiting, Details open, and the lines of the ways it
/// ends.
pub(super) fn approvals() -> Vec<Line> {
    let card = ApprovalCard {
        request: "perm-1".into(),
        kind: ToolKind::Shell,
        title: "Delete the March drafts".into(),
        subtitle: Some("Claude wants to run a command".into()),
        position: Some((1, 2)),
        why: Some(Why {
            sentence: "This permanently deletes files.".into(),
            tone: WhyTone::Warning,
        }),
        trigger: Some("rm drafts/march-*.pdf".into()),
        reason: None,
        held: None,
        input: "{\n  \"command\": \"rm drafts/march-*.pdf\"\n}".into(),
        details_open: true,
        choices: vec![
            choice("deny", "Deny", ChoiceStyle::Outline),
            Choice {
                tooltip: Some("Allows every later \"rm\" in this Task without asking.".into()),
                ..choice(
                    "allow-for-task",
                    "Allow every \"rm\" in this Task",
                    ChoiceStyle::Outline,
                )
            },
            choice("allow", "Allow once", ChoiceStyle::Primary),
        ],
    };
    let resolved = |key: &str, outcome, word: &str, lasting: Option<&str>| {
        line(
            key,
            Entry::Approval(Approval::Resolved {
                outcome,
                word: word.to_owned().into(),
                sentence: "This permanently deletes files.".into(),
                trigger: Some("rm drafts/march-*.pdf".into()),
                sentence_after: None,
                lasting: lasting.map(|lasting| lasting.to_owned().into()),
            }),
        )
    };
    vec![
        resolved("r1", ApprovalOutcome::Allowed, "Allowed", None),
        resolved("r2", ApprovalOutcome::Denied, "Denied", None),
        resolved("r3", ApprovalOutcome::Withdrawn, "Withdrawn", None),
        resolved(
            "r4",
            ApprovalOutcome::Allowed,
            "Allowed",
            Some("Allowed for the rest of this Task: every later \"rm\"."),
        ),
        line("card", Entry::Approval(Approval::Pending(card))),
    ]
}

fn choice(id: &str, label: &str, style: ChoiceStyle) -> Choice {
    Choice {
        id: id.to_owned().into(),
        label: label.to_owned().into(),
        tooltip: None,
        style,
        disabled: false,
        loading: false,
    }
}

/// Questions: waiting, answered with a note and with none, and declined.
pub(super) fn questions() -> Vec<Line> {
    let asked = |question: &str, answer: Option<&str>, notes: Option<&str>| Asked {
        header: None,
        question: question.to_owned().into(),
        picks: answer
            .into_iter()
            .flat_map(|answer| answer.split(", "))
            .map(|pick| pick.to_owned().into())
            .collect(),
        notes: notes.map(|notes| notes.to_owned().into()),
    };
    vec![
        line(
            "answered",
            Entry::Questions(Questions::Answered(Answered {
                title: "You answered 3 questions".into(),
                took: None,
                asked: vec![
                    asked(
                        "Which months?",
                        Some("March, April"),
                        Some("April is still open"),
                    ),
                    asked("One table or one per vendor?", Some("One table"), None),
                    asked("Round to whole euros?", None, None),
                ],
                declined: false,
            })),
        ),
        line(
            "declined",
            Entry::Questions(Questions::Answered(Answered {
                title: "You declined to answer Claude's question".into(),
                took: None,
                asked: vec![asked("Which months?", None, None)],
                declined: true,
            })),
        ),
        line(
            "waiting",
            Entry::Questions(Questions::Waiting("Waiting for your answer".into())),
        ),
    ]
}

/// A bar chart in `colour` as a thumbnail, in the BGRA GPUI draws.
pub(super) fn chart([red, green, blue]: [u8; 3], bars: &[u32]) -> Picture {
    let (width, height) = (480_u32, 300_u32);
    let slot = width / u32::try_from(bars.len()).unwrap_or(1);
    let image = RgbaImage::from_fn(width, height, |x, y| {
        let bar = bars
            .get(usize::try_from(x / slot).unwrap_or(0))
            .copied()
            .unwrap_or(0);
        let inside = x % slot > slot / 5 && x % slot < slot * 4 / 5;
        if inside && height - y < bar * height / 100 {
            image::Rgba([blue, green, red, 255])
        } else {
            image::Rgba([251, 249, 248, 255])
        }
    });
    Arc::new(RenderImage::new(vec![Frame::new(image)]))
}

/// A turn's Outputs as tiles: two pictures, a text file opened to its first
/// lines, and a file found gone.
pub(super) fn tiles() -> Line {
    let tile = |name: &str, detail: &str, kind| FileTile {
        path: format!("/home/ada/Taxes/{name}").into(),
        name: name.to_owned().into(),
        detail: detail.to_owned().into(),
        kind,
        openable: true,
        faded: false,
        tooltip: format!("/home/ada/Taxes/{name}").into(),
        marker: None,
        change: TileChange::Created,
        missing: false,
    };
    let lines = [
        "vendor,invoices,total",
        "ACME GmbH,6,8240.00",
        "Nordwind AG,5,4980.40",
        "Papeterie Roux,3,1600.00",
    ];
    let mut gone = tile(
        "draft.pdf",
        "Missing",
        TileKind::File {
            icon: ensemblr_ui::file_icon::file("draft.pdf"),
            lines: None,
        },
    );
    gone.openable = false;
    gone.faded = true;
    gone.missing = true;
    line(
        "outputs",
        Entry::Changes(Changes::Files {
            tally: "3 files created, 1 changed".into(),
            tiles: vec![
                tile(
                    "revenue.png",
                    "Created",
                    TileKind::Picture(Some(chart([232, 128, 52], &[35, 48, 62, 58, 74, 88]))),
                ),
                tile(
                    "costs.png",
                    "Created",
                    TileKind::Picture(Some(chart([64, 120, 220], &[70, 64, 58, 61, 52, 47]))),
                ),
                tile(
                    "totals.csv",
                    "Created · CSV · 96 bytes",
                    TileKind::File {
                        icon: ensemblr_ui::file_icon::file("totals.csv"),
                        lines: Some(FileLines::Lines(
                            lines.iter().map(|line| (*line).into()).collect(),
                        )),
                    },
                ),
                gone,
            ],
            // The gallery's tiles, whole: the folded grid has scenes of
            // its own (`files`).
            all: true,
        }),
    )
}

/// A notice with its link, a checkpoint, what a command printed and a
/// failure with its recoveries, a rate limit counting down.
pub(super) fn notes() -> Vec<Line> {
    vec![
        line(
            "notice",
            Entry::Notice(Notice {
                text: "Claude couldn't reach 2 hosts its tools asked for.".into(),
                action: Some("Open network settings".into()),
                ..Notice::default()
            }),
        ),
        line(
            "compacted",
            Entry::Notice(Notice {
                text: "Context compacted".into(),
                action: None,
                ..Notice::default()
            }),
        ),
        line(
            "printed",
            Entry::Printed(Printed {
                label: "/mcp".into(),
                markdown: "**gmail** · connected\n\n**github** · needs sign-in".into(),
            }),
        ),
        line(
            "failure",
            Entry::Failure(Failure {
                title: "Claude hit its usage limit".into(),
                command: None,
                next: Some("The Task goes on once the limit lifts.".into()),
                recoveries: vec![
                    recovery("retry", "Try again", ChoiceStyle::Outline),
                    recovery("switch", "Use another model", ChoiceStyle::Outline),
                ],
                resets_at: Some(ensemblr_ui::snapshots::FROZEN_AT + 245_000),
                ..Failure::default()
            }),
        ),
    ]
}

/// The working row in its three moods, and older entries loading.
pub(super) fn working() -> Vec<Line> {
    let row = |key: &str, label: &str, needs_you: bool, elsewhere: bool| {
        line(
            key,
            Entry::Working(Working {
                label: label.to_owned().into(),
                elapsed: (!elsewhere).then(|| Duration::from_secs(55)),
                needs_you,
                elsewhere,
            }),
        )
    };
    vec![
        line("loading", Entry::Loading),
        prompt("p", "Sum up March's invoices"),
        row("working", "Running a command", false, false),
        row("waiting", "Waiting for your answer", true, false),
        row("elsewhere", "At work on Ada's MacBook", false, true),
    ]
}

/// An Ensemblr session through the shared module with Ensemblr's preset:
/// technical lines with durations, an edit with its counts and diff, a
/// test run, a checkpoint and a diff summary.
#[expect(
    clippy::too_many_lines,
    reason = "one session, spelled out line by line"
)]
pub(super) fn ensemblr() -> Vec<Line> {
    let timed = |mut call: ToolCall, ms: u64| {
        call.duration = Some(Duration::from_millis(ms));
        call
    };
    let read = timed(
        call(
            ToolKind::Read,
            ("Read", Some("src/totals.rs:10–40")),
            CallState::Done,
        ),
        40,
    );
    let mut edit = timed(
        call(
            ToolKind::Edit,
            ("Edit", Some("src/totals.rs")),
            CallState::Done,
        ),
        120,
    );
    edit.counts = Some((12, 3));
    let diff = vec![
        diff_line(DiffSide::Context, "fn total(rows: &[Row]) -> Money {"),
        diff_line(DiffSide::Removed, "    rows.iter().map(|r| r.amount).sum()"),
        diff_line(
            DiffSide::Added,
            "    rows.iter().filter(|r| !r.void).map(|r| r.amount).sum()",
        ),
        diff_line(DiffSide::Context, "}"),
    ];
    edit.input = CallInput::Diff(diff.clone());
    edit.rich = Some(RichResult::Diff(diff));
    edit.open = true;
    let mut tests = timed(
        call(
            ToolKind::Shell,
            ("Bash", Some("cargo test -p core")),
            CallState::Failed { reason: None },
        ),
        48_200,
    );
    tests.rich = Some(RichResult::Tests(TestRun {
        passed: 612,
        failed: 2,
        failures: vec![
            "totals::void_rows_are_left_out".into(),
            "totals::rounding".into(),
        ],
    }));
    tests.input = CallInput::Command("cargo test -p core".into());
    tests.open = true;
    let grep = timed(
        call(ToolKind::Search, ("Grep", Some("void")), CallState::Done),
        90,
    );
    let running = call(
        ToolKind::Shell,
        ("Bash", Some("cargo clippy --all-targets")),
        CallState::Running,
    );
    vec![
        line(
            "p",
            Entry::Prompt(Prompt {
                text: "Leave void rows out of the totals".into(),
                state: PromptState::Sending,
                can_branch: true,
                ..Prompt::default()
            }),
        ),
        line("read", Entry::Tool(read)),
        line("grep", Entry::Tool(grep)),
        line("edit", Entry::Tool(edit)),
        line("tests", Entry::Tool(tests)),
        line("running", Entry::Tool(running)),
        line(
            "checkpoint",
            Entry::Checkpoint(Checkpoint {
                label: "Checkpoint before the edit".into(),
                can_restore: true,
            }),
        ),
        answer(
            "a",
            "Void rows are left out now; two tests still expect them.",
        ),
        line(
            "diff",
            Entry::Changes(Changes::Diff(vec![
                FileDiff {
                    path: "src/totals.rs".into(),
                    added: 12,
                    removed: 3,
                },
                FileDiff {
                    path: "tests/totals.rs".into(),
                    added: 4,
                    removed: 0,
                },
            ])),
        ),
    ]
}

fn diff_line(side: DiffSide, text: &str) -> DiffLine {
    DiffLine {
        side,
        text: text.to_owned().into(),
    }
}
