//! Subagents in the history: each one a card that keeps its own steps, its
//! state live while it runs, the same cards from the history alone, and the
//! rest of the Task view leaving their work to them.

use concierge_client::{
    Author, Entry, EntryId, EntryKind, HarnessModels, ModelOption, RunningSubagent, TaskInfo,
    TaskState, TaskStatus, TurnOutcome, Update,
};
use concierge_core::{Harness, MachineId};
use ensemblr_ui::harness_mark::Mark;
use ensemblr_ui::timeline::InCard;

use super::{
    Brief, SubagentState, is_stoppable, running_label, shown_steps, state, took, tool_calls,
};
use crate::model::harness::ModelLists;
use crate::model::quick::Answer;
use crate::model::rows::tests::{calls, says};
use crate::model::rows::{Fold, Row, Step, activity};
use crate::model::timeline::{Item, Timeline};

/// The last step of an opened card with no other under it.
const LAST: InCard = InCard::Last { stacked: false };

const MACHINE: &str = "0190f0e2-6c1e-7b1a-9f00-0000000000aa";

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
        cause: None,
    }
}

/// The timeline tests' Task state in `status`, with the Subagents started by
/// the calls `subagents` still running.
fn task_state(status: TaskStatus, subagents: &[&str]) -> TaskState {
    let base = crate::model::timeline::tests::state(None, Vec::new());
    TaskState {
        task: TaskInfo {
            status,
            ..base.task
        },
        subagents: subagents
            .iter()
            .map(|&call| RunningSubagent {
                call: call.to_owned(),
                stoppable: true,
            })
            .collect(),
        ..base
    }
}

/// Lays out `timeline` with `open_tools` opened and the turn state `live`.
fn shown(timeline: &Timeline, live: bool, open_tools: &[&str]) -> Vec<Row> {
    let open: Vec<_> = open_tools
        .iter()
        .map(|call| Fold::Call((*call).to_owned().into()))
        .collect();
    crate::model::rows::tests::rows_of(timeline, live, live, &open)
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

/// The row of the message at `item`, a step of an opened card in place
/// `in_card`.
fn step(item: usize, in_card: InCard) -> Row {
    Row::Item {
        item,
        step: Step::Card(in_card),
        answer: false,
    }
}

/// The row of the call at `item`, a step of an opened card in place `in_card`,
/// `done` or `cut_off`.
fn step_tool(item: usize, (done, cut_off): (bool, bool), in_card: InCard) -> Row {
    Row::Tool {
        item,
        done,
        open: false,
        step: Step::Card(in_card),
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
        running: vec![RunningSubagent {
            call: "a2".to_owned(),
            stoppable: true,
        }],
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
            step_tool(5, (false, false), LAST),
            Row::Working,
        ],
        "{rows:?}"
    );

    timeline.apply(Update::Entry {
        entry: entry(8, says(Author::Claude, "Beta has two parts."), Some("a2")),
    });
    let rows = shown(&timeline, true, &["a2"]);
    assert_eq!(
        rows[4..6],
        [step_tool(5, (false, false), InCard::Inside), step(6, LAST)],
        "{rows:?}"
    );

    timeline.apply(Update::Entry {
        entry: entry(9, returns("a2", "Beta is newer.", false), None),
    });
    let rows = shown(&timeline, true, &["a2"]);
    assert_eq!(
        rows[6],
        Row::SubagentEnd {
            item: 3,
            state: SubagentState::Done,
            stacked: false,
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
        running: vec![RunningSubagent {
            call: "a1".to_owned(),
            stoppable: true,
        }],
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
                step: Step::No,
                answer: false,
            },
            card(1, SubagentState::Done, 1, false, true),
            card(2, SubagentState::Failed, 0, false, true),
            card(3, SubagentState::Stopped, 1, true, false),
            step_tool(5, (false, true), LAST),
            Row::Item {
                item: 6,
                step: Step::No,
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
fn a_card_opened_between_others_keeps_the_frame_going_past_its_end() {
    let timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Check three things"), None),
            (starts("a1", "First"), None),
            (starts("a2", "Second"), None),
            (starts("a3", "Third"), None),
            (calls("r2", "Read"), Some("a2")),
            (calls("r3", "Read"), Some("a3")),
            (returns("a1", "Fine.", false), None),
            (returns("a2", "Couldn't.", true), None),
        ]),
        &task_state(TaskStatus::Idle, &[]),
    );

    let rows = shown(&timeline, false, &["a2", "a3"]);

    assert_eq!(
        rows[1..],
        [
            card(1, SubagentState::Done, 0, false, true),
            card(2, SubagentState::Failed, 1, true, false),
            step_tool(4, (false, true), InCard::Inside),
            Row::SubagentEnd {
                item: 2,
                state: SubagentState::Failed,
                stacked: true,
            },
            card(3, SubagentState::Stopped, 1, true, false),
            step_tool(5, (false, true), LAST),
        ],
        "{rows:?}"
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
                item,
                step: Step::No,
                ..
            }
            | Row::Tool {
                item,
                step: Step::No,
                ..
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
            step_tool(2, (true, false), InCard::Inside),
            step_tool(3, (false, false), InCard::Inside),
            step(4, LAST),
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
            step: Step::No,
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
    assert_eq!(
        Brief::of(call, &ModelLists::default()).description,
        "Subagent"
    );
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
        running: vec![RunningSubagent {
            call: "a2".to_owned(),
            stoppable: true,
        }],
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
        Brief::of(call, &ModelLists::default()),
        Brief {
            description: "Read alpha".to_owned(),
            kind: Some("general-purpose".to_owned()),
            mark: None,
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

/// Claude starts an agent with the call `call`, through Concierge.
fn starts_through_concierge(call: &str) -> EntryKind {
    EntryKind::ToolCall {
        call: call.to_owned(),
        tool: "mcp__concierge-agents__start_agent".to_owned(),
        input: r#"{"description": "Check the totals", "prompt": "Add them up."}"#.to_owned(),
    }
}

/// The call `call` set an agent on Codex to work, on `model`.
fn started(call: &str, model: Option<&str>) -> EntryKind {
    EntryKind::AgentStarted {
        call: call.to_owned(),
        harness: Harness::Codex,
        model: model.map(str::to_owned),
        description: "Check the totals".to_owned(),
    }
}

/// The model lists of a Machine whose Codex offers `value`, called `name`.
fn codex_offers(value: &str, name: &str) -> ModelLists {
    ModelLists {
        harnesses: vec![HarnessModels {
            harness: Harness::Codex,
            models: vec![ModelOption {
                value: value.to_owned(),
                display_name: name.to_owned(),
                description: String::new(),
                thinking_levels: None,
                is_default: false,
                default_level: None,
            }],
        }],
        ..ModelLists::default()
    }
}

#[test]
fn an_agent_on_another_harness_is_a_card_of_its_call_with_its_own_steps() {
    let mut timeline = Timeline::new(
        history(vec![
            (says(Author::User, "Check March"), None),
            (starts_through_concierge("a1"), None),
            (started("a1", Some("gpt-6.3-astra")), None),
        ]),
        &task_state(TaskStatus::Working, &["a1"]),
    );
    let card = 1;
    assert_eq!(timeline.items().len(), 2);
    assert_eq!(state(&timeline, card), SubagentState::Running);
    assert!(is_stoppable(&timeline, "a1"));

    for (sequence, kind, subagent) in [
        (4, says(Author::Claude, "Adding them up."), Some("a1")),
        (5, calls("b1", "Bash"), Some("a1")),
        (6, returns("b1", "4812", false), Some("a1")),
        (7, returns("a1", "They add up to 4812.", false), None),
    ] {
        timeline.apply(Update::Entry {
            entry: entry(sequence, kind, subagent),
        });
    }
    timeline.apply(Update::SubagentsChanged {
        running: Vec::new(),
    });

    assert_eq!(state(&timeline, card), SubagentState::Done);
    assert!(!is_stoppable(&timeline, "a1"));
    assert_eq!(tool_calls(&timeline, card), 1);
    assert_eq!(took(&timeline, card, SubagentState::Done, 0), Some(4_000));
    let Item::Tool(call) = &timeline.items()[card] else {
        unreachable!()
    };
    let named = codex_offers("gpt-6.3-astra", "GPT-6.3 Astra");
    assert_eq!(
        Brief::of(call, &named),
        Brief {
            description: "Check the totals".to_owned(),
            kind: Some("Codex · GPT-6.3 Astra".to_owned()),
            mark: Some(Mark::Codex),
        }
    );
}

#[test]
fn an_agent_on_its_harnesss_default_model_shows_the_harness_alone() {
    let timeline = Timeline::new(
        history(vec![
            (starts_through_concierge("a1"), None),
            (started("a1", None), None),
        ]),
        &task_state(TaskStatus::Working, &["a1"]),
    );
    let Item::Tool(call) = &timeline.items()[0] else {
        unreachable!()
    };
    let brief = Brief::of(call, &ModelLists::default());
    assert_eq!(brief.kind.as_deref(), Some("Codex"));
}

#[test]
fn an_agent_whose_call_is_on_an_unread_page_has_a_card_of_its_own() {
    let timeline = Timeline::new(
        history(vec![
            (started("lost", None), None),
            (calls("b1", "Bash"), Some("lost")),
        ]),
        &task_state(TaskStatus::Working, &["lost"]),
    );

    assert_eq!(timeline.owner(1), Some(0));
    let Item::Tool(call) = &timeline.items()[0] else {
        unreachable!()
    };
    assert_eq!(
        Brief::of(call, &ModelLists::default()).description,
        "Check the totals"
    );
}
