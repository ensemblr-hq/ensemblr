//! The fold of a timeline into the Task view's rows: what folds, what stays
//! in view, where Outputs go, and what the working row says.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::LazyLock;

use concierge_client::{Author, Entry, EntryId, EntryKind, PermissionPrompt, TurnOutcome, Update};
use concierge_core::{MachineId, OutputChange};

use super::{
    Activity, Fold, OutputFile, Row, WorkSummary, activity, changed, rows, tally, turn_began,
};
use crate::model::timeline::Timeline;

/// What the work row of `summary` says, as the shared timeline words it.
fn worked(summary: &WorkSummary) -> String {
    ensemblr_ui::timeline::words::worked(&ensemblr_ui::timeline::WorkLine {
        worked: summary.took.map(std::time::Duration::from_millis),
        calls: summary.tools,
        ..ensemblr_ui::timeline::WorkLine::default()
    })
}

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

/// The history `kinds` makes, the nth entry written at n seconds.
fn timeline(kinds: Vec<EntryKind>) -> Timeline {
    let mut timeline = Timeline::default();
    for (sequence, kind) in (1..).zip(kinds) {
        add(&mut timeline, sequence, kind);
    }
    timeline
}

/// Adds the entry `kind` to `timeline`, written at `sequence` seconds.
fn add(timeline: &mut Timeline, sequence: u64, kind: EntryKind) {
    timeline.apply(Update::Entry {
        entry: Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence,
            },
            at: sequence * 1_000,
            kind,
            subagent: None,
        },
    });
}

fn finish(timeline: &mut Timeline) {
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Completed,
    });
}

fn says(author: Author, text: &str) -> EntryKind {
    EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    }
}

fn calls(call: &str, tool: &str) -> EntryKind {
    EntryKind::ToolCall {
        call: call.to_owned(),
        tool: tool.to_owned(),
        input: "{}".to_owned(),
    }
}

fn returns(call: &str, failed: bool) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: "ok".to_owned(),
        failed,
        refused: false,
    }
}

fn writes(path: &str, change: OutputChange) -> EntryKind {
    EntryKind::Output {
        path: path.into(),
        change,
        work_file: false,
    }
}

/// A Work file the Task created, such as a browser's snapshot.
fn works(path: &str) -> EntryKind {
    EntryKind::Output {
        path: path.into(),
        change: OutputChange::Created,
        work_file: true,
    }
}

/// A turn: the user asks, Claude says it'll look, runs two tools, the
/// second failing, and answers.
fn finished_turn() -> Vec<EntryKind> {
    vec![
        says(Author::User, "Sort my invoices"),
        says(Author::Claude, "Looking."),
        calls("c1", "Bash"),
        returns("c1", false),
        calls("c2", "Read"),
        returns("c2", true),
        says(Author::Claude, "Done."),
    ]
}

fn fold<'a>(
    live: bool,
    open_turns: &'a HashSet<usize>,
    open_tools: &'a HashSet<String>,
) -> Fold<'a> {
    Fold {
        live,
        working: live,
        open_turns,
        open_tools,
        open_lines: &NO_OPEN_LINES,
        source_lines: &NO_OPEN_LINES,
        all_files: &NO_TURNS,
        gone: &NOTHING_GONE,
    }
}

/// No Outputs with their first lines opened.
static NO_OPEN_LINES: LazyLock<HashSet<(usize, PathBuf)>> = LazyLock::new(HashSet::new);
/// No turns with all their Outputs shown.
static NO_TURNS: LazyLock<HashSet<usize>> = LazyLock::new(HashSet::new);

/// No Outputs gone.
static NOTHING_GONE: LazyLock<HashSet<PathBuf>> = LazyLock::new(HashSet::new);

fn shown(timeline: &Timeline, live: bool) -> Vec<Row> {
    rows(timeline, &fold(live, &HashSet::new(), &HashSet::new()))
}

fn item(item: usize) -> Row {
    Row::Item {
        item,
        step: false,
        answer: false,
    }
}

/// Claude's answer to a turn that is over.
fn answer(item: usize) -> Row {
    Row::Item {
        item,
        step: false,
        answer: true,
    }
}

fn tool(item: usize, step: bool) -> Row {
    Row::Tool {
        item,
        done: true,
        open: false,
        step,
        cut_off: false,
    }
}

#[test]
fn a_finished_turn_folds_its_work_behind_one_row_and_keeps_the_answer() {
    let timeline = timeline(finished_turn());

    assert_eq!(
        shown(&timeline, false),
        [
            item(0),
            Row::Work {
                turn: 0,
                summary: WorkSummary {
                    tools: 2,
                    took: Some(6_000),
                    failure: None,
                },
                open: false,
            },
            answer(4),
        ]
    );
}

#[test]
fn the_turn_claude_is_on_shows_every_step_and_that_it_is_working() {
    let timeline = timeline(finished_turn());

    assert_eq!(
        shown(&timeline, true),
        [
            item(0),
            item(1),
            tool(2, false),
            tool(3, false),
            item(4),
            Row::Working
        ]
    );
}

#[test]
fn an_opened_turn_shows_its_steps_under_its_row() {
    let timeline = timeline(finished_turn());
    let open_turns = HashSet::from([0]);

    let rows = rows(&timeline, &fold(false, &open_turns, &HashSet::new()));

    assert_eq!(rows.len(), 6);
    assert!(matches!(rows[1], Row::Work { open: true, .. }));
    assert_eq!(
        rows[2..],
        [
            Row::Item {
                item: 1,
                step: true,
                answer: false,
            },
            tool(2, true),
            tool(3, true),
            answer(4),
        ]
    );
}

#[test]
fn a_turn_without_tool_calls_has_nothing_to_fold() {
    let timeline = timeline(vec![
        says(Author::User, "Hi"),
        says(Author::Claude, "Hello"),
    ]);

    assert_eq!(shown(&timeline, false), [item(0), answer(1)]);
}

#[test]
fn an_earlier_turn_is_over_while_claude_works_on_the_next() {
    let mut timeline = timeline(finished_turn());
    finish(&mut timeline);
    add(&mut timeline, 8, says(Author::User, "And March?"));
    add(&mut timeline, 9, calls("c3", "Bash"));

    let rows = shown(&timeline, true);

    assert!(matches!(rows[1], Row::Work { turn: 0, .. }));
    assert_eq!(
        rows[3..],
        [
            item(5),
            Row::Tool {
                item: 6,
                done: false,
                open: false,
                step: false,
                cut_off: false,
            },
            Row::Working,
        ]
    );
}

#[test]
fn a_message_sent_while_claude_works_leaves_its_turn_open() {
    let mut timeline = timeline(vec![
        says(Author::User, "Sort my invoices"),
        calls("c1", "Bash"),
    ]);
    add(&mut timeline, 3, says(Author::User, "And March too"));

    let rows = shown(&timeline, true);

    assert!(
        !rows.iter().any(|row| matches!(row, Row::Work { .. })),
        "{rows:?}"
    );
    assert_eq!(turn_began(&timeline), Some(1_000));
    assert_eq!(activity(&timeline, true).label(), "Running a command");

    finish(&mut timeline);
    let rows = shown(&timeline, true);
    assert!(matches!(rows[1], Row::Work { turn: 0, .. }), "{rows:?}");
    assert_eq!(turn_began(&timeline), Some(3_000));
}

#[test]
fn claudes_last_words_stay_out_of_the_fold_when_a_tool_call_came_after_them() {
    let timeline = timeline(vec![
        says(Author::User, "Tidy up"),
        says(Author::Claude, "Looking."),
        calls("c1", "Bash"),
        returns("c1", false),
        says(Author::Claude, "All tidy."),
        calls("c2", "TodoWrite"),
        returns("c2", false),
    ]);
    let open_turns = HashSet::from([0]);

    assert_eq!(shown(&timeline, false)[2..], [answer(3)]);
    let opened = rows(&timeline, &fold(false, &open_turns, &HashSet::new()));
    assert_eq!(
        opened[2..],
        [
            Row::Item {
                item: 1,
                step: true,
                answer: false,
            },
            tool(2, true),
            tool(4, true),
            answer(3),
        ]
    );
}

#[test]
fn what_the_user_changes_after_a_turn_doesnt_lengthen_it() {
    let mut kinds = finished_turn();
    kinds.push(EntryKind::Archived);
    let timeline = timeline(kinds);

    assert!(matches!(
        shown(&timeline, false)[1],
        Row::Work {
            summary: WorkSummary {
                took: Some(6_000),
                ..
            },
            ..
        }
    ));
}

#[test]
fn a_turns_outputs_come_together_at_its_end_each_file_once() {
    let timeline = timeline(vec![
        says(Author::User, "Make a chart"),
        calls("c1", "Write"),
        returns("c1", false),
        writes("/s/chart.png", OutputChange::Created),
        says(Author::Claude, "Here it is."),
        writes("/s/data.csv", OutputChange::Changed),
        writes("/s/chart.png", OutputChange::Changed),
        says(Author::User, "Brighter"),
        writes("/s/chart.png", OutputChange::Changed),
    ]);

    let rows = shown(&timeline, false);

    assert_eq!(
        rows[3],
        Row::Outputs {
            turn: 0,
            files: vec![
                OutputFile {
                    path: "/s/chart.png".into(),
                    change: OutputChange::Created,
                    revision: 3,
                    open: false,
                    source: false,
                    gone: false,
                },
                OutputFile {
                    path: "/s/data.csv".into(),
                    change: OutputChange::Changed,
                    revision: 1,
                    open: false,
                    source: false,
                    gone: false,
                },
            ],
            all: false,
        }
    );
    assert_eq!(
        rows[5],
        Row::Outputs {
            turn: 6,
            files: vec![OutputFile {
                path: "/s/chart.png".into(),
                change: OutputChange::Changed,
                revision: 3,
                open: false,
                source: false,
                gone: false,
            }],
            all: false,
        }
    );
}

#[test]
fn a_turns_card_leaves_its_work_files_out_of_the_count_and_the_chips() {
    let timeline = timeline(vec![
        says(Author::User, "Fill in the form"),
        works("/s/.playwright-cli/page-1.yml"),
        writes("/s/report.md", OutputChange::Created),
        works("/s/.work/console-1.log"),
        says(Author::User, "Again"),
        works("/s/.playwright-cli/page-2.yml"),
    ]);

    let cards: Vec<(usize, Vec<PathBuf>, String)> = shown(&timeline, false)
        .into_iter()
        .filter_map(|row| match row {
            Row::Outputs { turn, files, .. } => Some((
                turn,
                files.iter().map(|file| file.path.clone()).collect(),
                tally(&files),
            )),
            _ => None,
        })
        .collect();

    // The second turn made only Work files, so it has no card at all.
    assert_eq!(
        cards,
        [(
            0,
            vec![PathBuf::from("/s/report.md")],
            "1 file created".to_owned()
        )]
    );
}

#[test]
fn an_output_that_is_gone_keeps_its_chip_marked_gone() {
    let timeline = timeline(vec![
        says(Author::User, "Chart it"),
        writes("/s/chart.png", OutputChange::Created),
        writes("/s/notes.md", OutputChange::Created),
    ]);
    let (open_turns, open_tools) = (HashSet::new(), HashSet::new());
    let gone = HashSet::from([PathBuf::from("/s/chart.png")]);
    let fold = Fold {
        gone: &gone,
        ..fold(false, &open_turns, &open_tools)
    };

    let Some(Row::Outputs { files, .. }) = rows(&timeline, &fold).pop() else {
        panic!("no Outputs card");
    };

    let marked: Vec<(&str, bool)> = files
        .iter()
        .map(|file| (file.path.to_str().unwrap(), file.gone))
        .collect();
    assert_eq!(marked, [("/s/chart.png", true), ("/s/notes.md", false)]);
    // The card records what the turn did, so the gone file still counts.
    assert_eq!(tally(&files), "2 files created");
}

#[test]
fn a_files_first_lines_open_only_in_the_turn_the_user_opened_them_in() {
    let timeline = timeline(vec![
        says(Author::User, "Write it up"),
        writes("/s/notes.md", OutputChange::Created),
        says(Author::User, "Shorter"),
        writes("/s/notes.md", OutputChange::Changed),
    ]);
    let (open_turns, open_tools) = (HashSet::new(), HashSet::new());
    let open_lines = HashSet::from([(2, "/s/notes.md".into())]);
    let fold = Fold {
        open_lines: &open_lines,
        ..fold(false, &open_turns, &open_tools)
    };

    let rows = rows(&timeline, &fold);

    let opened: Vec<(usize, bool)> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Outputs { turn, files, .. } => Some((*turn, files[0].open)),
            _ => None,
        })
        .collect();
    assert_eq!(opened, [(0, false), (2, true)]);
}

#[test]
fn the_answer_being_written_streams_in_before_the_turns_outputs() {
    let mut timeline = timeline(vec![
        says(Author::User, "Write it up"),
        writes("/s/notes.md", OutputChange::Created),
    ]);
    timeline.apply(Update::Text {
        delta: "Here".to_owned(),
    });

    let rows = shown(&timeline, true);

    assert_eq!(rows[1], Row::Partial);
    assert!(matches!(rows[2], Row::Outputs { .. }));
    assert_eq!(rows[3], Row::Working);
}

#[test]
fn a_stopped_turn_folds_its_work_and_keeps_saying_it_stopped() {
    let mut timeline = timeline(vec![says(Author::User, "Go"), calls("c1", "Bash")]);
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Interrupted,
    });

    let rows = shown(&timeline, false);

    assert!(matches!(
        rows[1],
        Row::Work {
            summary: WorkSummary { tools: 1, .. },
            ..
        }
    ));
    assert_eq!(rows[2], item(2));
}

#[test]
fn the_work_row_says_how_long_claude_worked_and_why_the_turn_failed() {
    let summary = WorkSummary {
        tools: 6,
        took: Some(83_000),
        failure: Some("Claude took as many steps as it may.".to_owned()),
    };
    assert_eq!(worked(&summary), "Worked for 1m 23s · 6 tool calls");
    assert_eq!(
        summary.failure(),
        Some("Claude took as many steps as it may.")
    );

    let quick = WorkSummary {
        tools: 1,
        took: Some(400),
        failure: None,
    };
    assert_eq!(worked(&quick), "1 tool call");
    assert_eq!(quick.failure(), None);
}

#[test]
fn the_activity_follows_what_claude_is_doing() {
    let mut timeline = timeline(vec![says(Author::User, "Go")]);
    timeline.post("And then?", Vec::new(), 5_000);
    assert_eq!(activity(&timeline, false), Activity::Sending);
    assert_eq!(activity(&timeline, true), Activity::Thinking);

    timeline.apply(Update::Entry {
        entry: Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence: 10,
            },
            at: 10_000,
            kind: calls("c1", "Bash"),
            subagent: None,
        },
    });
    assert_eq!(activity(&timeline, true).label(), "Running a command");

    timeline.apply(Update::Text {
        delta: "So".to_owned(),
    });
    assert_eq!(activity(&timeline, true), Activity::Writing);

    timeline.apply(Update::PermissionRequested {
        prompt: PermissionPrompt {
            request: "r1".to_owned(),
            tool: "Write".to_owned(),
            display_name: None,
            description: None,
            input: "{}".to_owned(),
            reason: None,
            blocked_path: None,
            why: concierge_core::AskReason::ApprovalMode,
            trigger: None,
            allow_for_task: None,
        },
    });
    assert_eq!(activity(&timeline, true), Activity::Waiting);
}

#[test]
fn parallel_tool_calls_are_counted() {
    let timeline = timeline(vec![
        says(Author::User, "Go"),
        calls("c1", "Read"),
        calls("c2", "Grep"),
    ]);

    assert_eq!(activity(&timeline, true).label(), "Running 2 tools");
}

#[test]
fn a_turns_files_are_tallied_by_what_happened_to_them() {
    let file = |change| OutputFile {
        path: "/s/a".into(),
        change,
        revision: 1,
        open: false,
        source: false,
        gone: false,
    };
    assert_eq!(tally(&[file(OutputChange::Created)]), "1 file created");
    assert_eq!(
        tally(&[file(OutputChange::Changed), file(OutputChange::Changed)]),
        "2 files changed"
    );
    assert_eq!(
        tally(&[
            file(OutputChange::Created),
            file(OutputChange::Created),
            file(OutputChange::Changed),
        ]),
        "2 files created, 1 changed"
    );
}

#[test]
fn only_the_rows_that_differ_are_replaced() {
    let rows = [item(0), item(1), Row::Partial, Row::Working];

    assert_eq!(changed(&rows, &rows), None);
    // The answer landed where it streamed in.
    assert_eq!(
        changed(&rows, &[item(0), item(1), item(2), Row::Working]),
        Some((2..3, 1))
    );
    // The turn ended and its work folded.
    let folded = [
        item(0),
        Row::Work {
            turn: 0,
            summary: WorkSummary {
                tools: 1,
                took: None,
                failure: None,
            },
            open: false,
        },
        item(2),
    ];
    assert_eq!(
        changed(&[item(0), tool(1, false), item(2), Row::Working], &folded),
        Some((1..4, 2))
    );
    assert_eq!(changed(&[], &[Row::Working]), Some((0..0, 1)));
}

#[test]
fn a_turn_began_with_the_users_message() {
    let timeline = timeline(finished_turn());
    assert_eq!(turn_began(&timeline), Some(1_000));
    assert_eq!(turn_began(&Timeline::default()), None);
}

#[test]
fn answered_questions_stay_in_view_when_the_turn_folds() {
    let timeline = timeline(vec![
        says(Author::User, "Write the report"),
        says(Author::Claude, "One thing first."),
        calls("q1", "AskUserQuestion"),
        EntryKind::Questions {
            call: Some("q1".to_owned()),
            questions: Vec::new(),
            declined: true,
        },
        returns("q1", false),
        calls("c1", "Write"),
        returns("c1", false),
        says(Author::Claude, "Done."),
    ]);

    let rows = shown(&timeline, false);

    assert_eq!(rows.first(), Some(&item(0)));
    assert!(matches!(
        rows.get(1),
        Some(Row::Work {
            summary: WorkSummary { tools: 1, .. },
            ..
        })
    ));
    assert_eq!(rows.get(2..), Some(&[item(2), answer(4)][..]));
}

#[test]
fn a_call_whose_questions_wait_hides_behind_their_card() {
    let mut timeline = timeline(vec![
        says(Author::User, "Write the report"),
        calls("q1", "AskUserQuestion"),
    ]);
    assert_eq!(shown(&timeline, true), [item(0), Row::Working]);

    // Withdrawn: the call has a result and no Questions in the history.
    add(&mut timeline, 3, returns("q1", true));
    assert_eq!(
        shown(&timeline, true),
        [
            item(0),
            Row::Tool {
                item: 1,
                done: true,
                open: false,
                step: false,
                cut_off: false,
            },
            Row::Working,
        ]
    );
}

/// The items of `rows` marked as Claude's answer.
fn answers(rows: &[Row]) -> Vec<usize> {
    rows.iter()
        .filter_map(|row| match row {
            Row::Item {
                item, answer: true, ..
            } => Some(*item),
            _ => None,
        })
        .collect()
}

#[test]
fn only_claudes_last_message_of_a_finished_turn_is_its_answer() {
    let mut timeline = timeline(finished_turn());
    assert_eq!(answers(&shown(&timeline, true)), [] as [usize; 0]);

    finish(&mut timeline);
    add(&mut timeline, 8, says(Author::User, "And March?"));
    add(&mut timeline, 9, says(Author::Claude, "Checking March."));

    // The earlier turn is over; the one Claude is on has no answer yet.
    assert_eq!(answers(&shown(&timeline, true)), [4]);
    // Its words between tool calls never are, even with the work opened.
    let open_turns = HashSet::from([0]);
    let opened = rows(&timeline, &fold(true, &open_turns, &HashSet::new()));
    assert_eq!(answers(&opened), [4]);
}

#[test]
fn claudes_last_words_are_the_answer_when_tool_calls_came_after_them() {
    let timeline = timeline(vec![
        says(Author::User, "Tidy up"),
        says(Author::Claude, "Looking."),
        calls("c1", "Bash"),
        returns("c1", false),
        says(Author::Claude, "All tidy."),
        calls("c2", "TodoWrite"),
        returns("c2", false),
    ]);

    assert_eq!(answers(&shown(&timeline, false)), [3]);
}

#[test]
fn a_stopped_turn_answers_with_what_claude_said_last() {
    let mut said = timeline(vec![
        says(Author::User, "Go"),
        says(Author::Claude, "Starting."),
        calls("c1", "Bash"),
    ]);
    said.apply(Update::TurnFinished {
        outcome: TurnOutcome::Interrupted,
    });
    assert_eq!(answers(&shown(&said, false)), [1]);

    let mut silent = timeline(vec![says(Author::User, "Go"), calls("c1", "Bash")]);
    silent.apply(Update::TurnFinished {
        outcome: TurnOutcome::Interrupted,
    });
    assert_eq!(answers(&shown(&silent, false)), [] as [usize; 0]);
}

mod cut_off;
mod failures;
mod held;
mod pending;
mod prompts;
