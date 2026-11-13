//! Subagents in the history: each one a card that keeps its own steps, its
//! state live while it runs, the same cards from the history alone, and the
//! rest of the Task view leaving their work to them.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::LazyLock;

use concierge_client::{
    Author, Entry, EntryId, EntryKind, TaskInfo, TaskState, TaskStatus, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness, MachineId, TaskId};

use super::{
    Brief, SubagentState, running_label, shown_running, shown_steps, state, took, tool_calls,
};
use crate::model::quick::Answer;
use crate::model::rows::{Fold, Row, activity, rows};
use crate::model::timeline::{Item, Timeline};

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";
const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

/// An entry of the history, the nth written at n seconds, part of the
/// Subagent `subagent` started when there is one.
fn entry(sequence: u64, kind: EntryKind, subagent: Option<&str>) -> Entry {
    Entry {
        id: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence,
        },
        at: sequence * 1_000,
        kind,
        subagent: subagent.map(str::to_owned),
    }
}

/// The history `kinds` makes, each entry with the Subagent it is part of.
fn history(kinds: Vec<(EntryKind, Option<&str>)>) -> Vec<Entry> {
    (1..)
        .zip(kinds)
        .map(|(sequence, (kind, subagent))| entry(sequence, kind, subagent))
        .collect()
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

/// Claude starts a Subagent with the call `call`.
fn starts(call: &str, description: &str) -> EntryKind {
    EntryKind::ToolCall {
        call: call.to_owned(),
        tool: "Agent".to_owned(),
        input: serde_json::json!({
            "description": description,
            "subagent_type": "general-purpose",
            "prompt": "Look into it.",
        })
        .to_string(),
    }
}

fn returns(call: &str, output: &str, failed: bool) -> EntryKind {
    EntryKind::ToolResult {
        call: call.to_owned(),
        output: output.to_owned(),
        failed,
        refused: false,
    }
}

fn task_state(status: TaskStatus, subagents: &[&str]) -> TaskState {
    TaskState {
        task: TaskInfo {
            id: TASK.parse::<TaskId>().unwrap(),
            title: None,
            archived: false,
            pinned: None,
            project: None,
            folders: Vec::new(),
            read_only: Vec::new(),
            access: AccessLevel::FullAccess,
            grants: Vec::new(),
            approval_mode: ApprovalMode::Ask,
            model: None,
            thinking_level: None,
            harness: Harness::ClaudeCode,
            harness_missing: false,
            can_change_harness: false,
            status,
            created: 0,
            last_activity: 0,
            place: 0,
            places: Vec::new(),
            account: concierge_core::AccountChoice::ThisMachineOnly,
            can_change_account: false,
            ensemblr_projects: Vec::new(),
        },
        last_entry: None,
        partial: None,
        prompts: Vec::new(),
        questions: Vec::new(),
        options: concierge_client::ClaudeOptions::default(),
        context_window: None,
        subagents: subagents.iter().map(|&call| call.to_owned()).collect(),
        held: Vec::new(),
        waiting: Vec::new(),
        sharing: concierge_client::Sharing::default(),
        typing: Vec::new(),
    }
}

/// No Outputs with their first lines opened.
static NO_OPEN_LINES: LazyLock<HashSet<(usize, PathBuf)>> = LazyLock::new(HashSet::new);

/// The rows, with the turns and calls `open` opened.
fn shown(timeline: &Timeline, live: bool, open_tools: &[&str]) -> Vec<Row> {
    let open_tools: HashSet<String> = open_tools.iter().map(|&call| call.to_owned()).collect();
    rows(
        timeline,
        &Fold {
            live,
            working: live,
            open_turns: &HashSet::new(),
            open_tools: &open_tools,
            open_lines: &NO_OPEN_LINES,
            source_lines: &NO_OPEN_LINES,
            all_files: &HashSet::new(),
            gone: &HashSet::new(),
        },
    )
}

fn card(item: usize, state: SubagentState, tools: usize, open: bool, stacked: bool) -> Row {
    Row::Subagent {
        item,
        state,
        tools,
        open,
        stacked,
    }
}

fn step(item: usize) -> Row {
    Row::Item {
        item,
        step: true,
        answer: false,
    }
}

fn step_tool(item: usize, done: bool, cut_off: bool) -> Row {
    Row::Tool {
        item,
        done,
        open: false,
        step: true,
        cut_off,
    }
}

/// The user asks, Claude starts two Subagents together, and each calls a
/// tool. Neither has finished.
fn two_at_work() -> Timeline {
    Timeline::new(
        history(vec![
            (says(Author::User, "Compare alpha and beta"), None),
            (says(Author::Claude, "Reading both at once."), None),
            (starts("a1", "Read alpha"), None),
            (starts("a2", "Read beta"), None),
            (calls("r1", "Read"), Some("a1")),
            (calls("r2", "Read"), Some("a2")),
            (returns("r1", "alpha", false), Some("a1")),
        ]),
        &task_state(TaskStatus::Working, &["a1", "a2"]),
    )
}

#[test]
fn two_subagents_started_together_stack_as_two_live_cards() {
    let mut timeline = two_at_work();
    let rows = shown(&timeline, true, &[]);
    assert_eq!(
        rows[2..],
        [
            card(2, SubagentState::Running, 1, false, true),
            card(3, SubagentState::Running, 1, false, false),
            Row::Working,
        ],
        "{rows:?}"
    );
    assert_eq!(
        took(&timeline, 2, SubagentState::Running, 10_000),
        Some(7_000)
    );

    timeline.apply(Update::Entry {
        entry: entry(8, calls("g1", "Grep"), Some("a1")),
    });
    timeline.apply(Update::Entry {
        entry: entry(9, returns("a1", "Alpha is older.", false), None),
    });
    timeline.apply(Update::SubagentsChanged {
        running: vec!["a2".to_owned()],
    });
    let rows = shown(&timeline, true, &[]);
    assert_eq!(rows[2], card(2, SubagentState::Done, 2, false, true));
    assert_eq!(rows[3], card(3, SubagentState::Running, 1, false, false));
    assert_eq!(took(&timeline, 2, SubagentState::Done, 60_000), Some(6_000));
}

#[test]
fn an_opened_card_shows_its_steps_as_they_arrive_then_its_result() {
    let mut timeline = two_at_work();
    let rows = shown(&timeline, true, &["a2"]);
    assert_eq!(
        rows[3..],
        [
            card(3, SubagentState::Running, 1, true, false),
            step_tool(5, false, false),
            Row::Working,
        ],
        "{rows:?}"
    );

    timeline.apply(Update::Entry {
        entry: entry(8, says(Author::Claude, "Beta has two parts."), Some("a2")),
    });
    let rows = shown(&timeline, true, &["a2"]);
    assert_eq!(rows[5], step(6), "{rows:?}");

    timeline.apply(Update::Entry {
        entry: entry(9, returns("a2", "Beta is newer.", false), None),
    });
    let rows = shown(&timeline, true, &["a2"]);
    assert_eq!(
        rows[6],
        Row::SubagentEnd {
            item: 3,
            state: SubagentState::Done,
        },
        "{rows:?}"
    );
}

#[test]
fn a_turn_that_ended_while_subagents_run_keeps_them_running_and_claude_at_work() {
    let mut timeline = two_at_work();
    timeline.apply(Update::TurnFinished {
        outcome: TurnOutcome::Completed,
    });
    // The daemon keeps the Task working while they run.
    let rows = shown(&timeline, true, &[]);
    assert_eq!(rows[2], card(2, SubagentState::Running, 1, false, true));
    assert_eq!(rows[3], card(3, SubagentState::Running, 1, false, false));
    assert_eq!(rows.last(), Some(&Row::Working));
    assert_eq!(activity(&timeline, true).label(), "2 Subagents running");

    timeline.apply(Update::SubagentsChanged {
        running: vec!["a1".to_owned()],
    });
    assert_eq!(activity(&timeline, true).label(), "1 Subagent running");
}

#[test]
fn a_history_read_again_gives_the_same_cards_done_failed_and_stopped() {
    let entries = history(vec![
        (says(Author::User, "Check three things"), None),
        (starts("a1", "First"), None),
        (starts("a2", "Second"), None),
        (starts("a3", "Third"), None),
        (calls("r1", "Read"), Some("a1")),
        (calls("r3", "Bash"), Some("a3")),
        (returns("a1", "Fine.", false), None),
        (returns("a2", "Couldn't.", true), None),
        (says(Author::Claude, "One stopped."), None),
    ]);
    let read_again = Timeline::new(entries, &task_state(TaskStatus::Idle, &[]));
    let rows = shown(&read_again, false, &["a3"]);
    assert_eq!(
        rows,
        [
            Row::Item {
                item: 0,
                step: false,
                answer: false,
            },
            card(1, SubagentState::Done, 1, false, true),
            card(2, SubagentState::Failed, 0, false, true),
            card(3, SubagentState::Stopped, 1, true, false),
            step_tool(5, false, true),
            Row::Item {
                item: 6,
                step: false,
                answer: true,
            },
        ]
    );
    // Stopped, it took as long as its last step.
    assert_eq!(
        took(&read_again, 3, SubagentState::Stopped, 99_000),
        Some(2_000)
    );
}

#[test]
fn a_subagents_entries_never_show_as_rows_of_their_own() {
    let timeline = two_at_work();
    for (live, open) in [(true, false), (false, false), (false, true)] {
        let open: &[&str] = if open { &["a1", "a2"] } else { &[] };
        let rows = shown(&timeline, live, open);
        let top_level = rows.iter().filter_map(|row| match row {
            Row::Item {
                item, step: false, ..
            }
            | Row::Tool {
                item, step: false, ..
            } => Some(*item),
            _ => None,
        });
        for item in top_level {
            assert_eq!(timeline.owner(item), None, "{rows:?}");
        }
    }
}

#[test]
fn a_nested_subagents_entries_land_in_the_outer_card() {
    let timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Dig in"), None),
            (starts("a1", "Outer"), None),
            (starts("n1", "Inner"), Some("a1")),
            (calls("r1", "Read"), Some("n1")),
            (says(Author::Claude, "Inner read it."), Some("n1")),
            (returns("n1", "Inner done.", false), Some("a1")),
        ]),
        &task_state(TaskStatus::Working, &["a1"]),
    );
    for item in 2..=4 {
        assert_eq!(timeline.owner(item), Some(1));
    }
    assert_eq!(timeline.steps(1), [2, 3, 4]);
    assert_eq!(tool_calls(&timeline, 1), 2);
    let rows = shown(&timeline, true, &["a1"]);
    assert_eq!(
        rows[1..],
        [
            card(1, SubagentState::Running, 2, true, false),
            step_tool(2, true, false),
            step_tool(3, false, false),
            step(4),
            Row::Working,
        ],
        "{rows:?}"
    );
}

#[test]
fn a_last_message_that_says_what_the_result_says_shows_once() {
    let timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Summarise"), None),
            (starts("a1", "Summarise"), None),
            (calls("r1", "Read"), Some("a1")),
            (says(Author::Claude, "It's short.\n"), Some("a1")),
            (returns("a1", "It's short.", false), None),
        ]),
        &task_state(TaskStatus::Idle, &[]),
    );
    assert_eq!(shown_steps(&timeline, 1), [2]);
}

#[test]
fn a_finished_turns_work_leaves_its_subagents_out_and_their_cards_follow_it() {
    let timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Tidy up"), None),
            (says(Author::Claude, "Listing first."), None),
            (calls("c1", "Bash"), None),
            (returns("c1", "ok", false), None),
            (starts("a1", "Sort"), None),
            (calls("r1", "Read"), Some("a1")),
            (returns("a1", "Sorted.", false), None),
            (says(Author::Claude, "All tidy."), None),
        ]),
        &task_state(TaskStatus::Idle, &[]),
    );
    let rows = shown(&timeline, false, &[]);
    assert!(
        matches!(&rows[1], Row::Work { summary, .. } if summary.tools == 1),
        "{rows:?}"
    );
    assert_eq!(rows[2], card(3, SubagentState::Done, 1, false, false));
    assert_eq!(
        rows[3],
        Row::Item {
            item: 5,
            step: false,
            answer: true,
        }
    );
    assert_eq!(rows.len(), 4);
}

#[test]
fn a_subagent_whose_call_was_never_read_gets_a_card_where_its_work_begins() {
    let timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Go on"), None),
            (calls("r1", "Read"), Some("lost")),
            (returns("lost", "Found it.", false), None),
        ]),
        &task_state(TaskStatus::Idle, &[]),
    );
    assert!(matches!(&timeline.items()[1], Item::Tool(call) if call.call == "lost"));
    assert_eq!(timeline.owner(2), Some(1));
    assert_eq!(state(&timeline, 1), SubagentState::Done);
    let Item::Tool(call) = &timeline.items()[1] else {
        unreachable!()
    };
    assert_eq!(Brief::of(call).description, "Subagent");
}

#[test]
fn an_old_subagent_without_a_result_stays_stopped_while_a_later_turn_works() {
    // Read after the first turn ended: its Subagent was stopped.
    let mut timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Go"), None),
            (starts("a1", "Look"), None),
            (says(Author::User, "Now this"), None),
        ]),
        &task_state(TaskStatus::Working, &[]),
    );
    assert_eq!(state(&timeline, 1), SubagentState::Stopped);
    let rows = shown(&timeline, true, &[]);
    assert_eq!(rows[1], card(1, SubagentState::Stopped, 0, false, false));

    // The daemon says a new one is running before its call arrives.
    timeline.apply(Update::SubagentsChanged {
        running: vec!["a2".to_owned()],
    });
    timeline.apply(Update::Entry {
        entry: entry(4, starts("a2", "Look again"), None),
    });
    assert_eq!(state(&timeline, 1), SubagentState::Stopped);
    assert_eq!(state(&timeline, 3), SubagentState::Running);
}

#[test]
fn a_card_reads_its_description_and_kind_from_the_call() {
    let timeline = two_at_work();
    let Item::Tool(call) = &timeline.items()[2] else {
        unreachable!()
    };
    assert_eq!(
        Brief::of(call),
        Brief {
            description: "Read alpha".to_owned(),
            kind: Some("general-purpose".to_owned()),
        }
    );
    assert_eq!(running_label(3), "3 Subagents running");
}

#[test]
fn the_quick_panel_answers_with_claudes_words_not_a_subagents() {
    let timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Quick one"), None),
            (starts("a1", "Look"), None),
            (says(Author::Claude, "Subagent musing."), Some("a1")),
            (returns("a1", "Found.", false), None),
            (says(Author::Claude, "Here it is."), None),
        ]),
        &task_state(TaskStatus::Idle, &[]),
    );
    let answer = Answer::to_question(&timeline, 1);
    assert_eq!(answer.text, "Here it is.");
    assert_eq!(answer.tools, 1);
}

#[test]
fn a_pi_task_shows_no_subagents_running() {
    assert_eq!(shown_running(Harness::ClaudeCode, 2), 2);
    assert_eq!(shown_running(Harness::Codex, 2), 2);
    assert_eq!(shown_running(Harness::Pi, 2), 0);
}
