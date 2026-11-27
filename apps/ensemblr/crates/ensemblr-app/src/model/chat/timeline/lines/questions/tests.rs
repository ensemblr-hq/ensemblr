use ensemblr_core::permission::{ApprovalAnswer, AskReason};
use ensemblr_core::timeline::{EntryKind, QuestionChoice, QuestionItem, TimelineEntry};
use ensemblr_ui::timeline::{Answered, CallState, Entry, Questions};
use serde_json::json;

use super::picks;
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::lines::Source;
use crate::model::chat::timeline::lines::tests::{kinds, lines_of, prompt, row};
use crate::ui::snapshots::chat::fixtures::{entry_at, idle_detail};

const ASK: &str = "mcp__ensemblr__ensemblr_ask_user_question";

fn choice(label: &str) -> QuestionChoice {
    QuestionChoice {
        label: label.to_owned(),
        description: String::new(),
    }
}

fn item(header: &str, question: &str, multi_select: bool, labels: &[&str]) -> QuestionItem {
    QuestionItem {
        header: header.to_owned(),
        question: question.to_owned(),
        multi_select,
        options: labels.iter().map(|label| choice(label)).collect(),
    }
}

fn answered_at(seq: u64, at: i64, answers: &[Option<&str>], declined: bool) -> TimelineEntry {
    entry_at(
        seq,
        1,
        at,
        EntryKind::QuestionAnswered {
            request: "control-ask".to_owned(),
            answers: answers.iter().map(|a| a.map(str::to_owned)).collect(),
            declined,
        },
    )
}

fn asked_row(questions: Vec<QuestionItem>, followers: Vec<TimelineEntry>) -> Row {
    row(
        entry_at(
            3,
            1,
            1_000,
            EntryKind::QuestionAsked {
                request: "control-ask".to_owned(),
                questions,
            },
        ),
        followers,
    )
}

fn call_row(questions: &[&str]) -> Row {
    let asked: Vec<_> = questions
        .iter()
        .map(|question| json!({ "question": question }))
        .collect();
    row(
        entry_at(
            2,
            1,
            900,
            EntryKind::ToolCall {
                call: "c2".to_owned(),
                tool: ASK.to_owned(),
                input: json!({ "questions": asked }),
            },
        ),
        Vec::new(),
    )
}

fn answered(built: &ensemblr_ui::timeline::Line) -> &Answered {
    match &built.entry {
        Entry::Questions(Questions::Answered(answered)) => answered,
        other => panic!("not an answered panel: {other:?}"),
    }
}

#[test]
fn a_single_select_answer_is_one_pick_commas_and_all() {
    let question = item("", "Which?", false, &["Yes, keep them", "No"]);
    assert_eq!(picks("Yes, keep them", &question), ["Yes, keep them"]);
}

/// Legacy multi-select answers split only into one complete sequence of known options.
#[test]
fn a_legacy_multi_select_keeps_partial_and_ambiguous_joins_whole() {
    let question = item(
        "",
        "Which?",
        true,
        &["just check", "Clippy, strict", "Clippy"],
    );
    assert_eq!(
        picks("just check, Clippy, strict, my own, words", &question),
        ["just check, Clippy, strict, my own, words"],
    );
    assert_eq!(picks("Clippy", &question), ["Clippy"]);
    assert_eq!(
        picks("just check, Clippy, strict", &question),
        ["just check", "Clippy, strict"]
    );
    let ambiguous = item("", "Which?", true, &["A", "B", "A, B"]);
    assert_eq!(picks("A, B", &ambiguous), ["A, B"]);
}

#[test]
fn an_answered_set_is_one_panel_with_each_question_whole() {
    let questions = vec![
        item("Store", "Where should it live?", false, &["Here", "There"]),
        item("Checks", "Which checks?", true, &["a", "b", "c"]),
        item("", "Anything else?", false, &[]),
    ];
    let rows = [
        prompt(1, 1, false),
        call_row(&["Where should it live?", "Which checks?", "Anything else?"]),
        asked_row(
            questions,
            vec![answered_at(
                4,
                13_400,
                &[Some("Here"), Some("a, c"), None],
                false,
            )],
        ),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    assert_eq!(
        built.lines.len(),
        2,
        "the call's line gives way to the panel"
    );
    let panel = answered(&built.lines[1]);
    assert_eq!(panel.title, "You answered 2 of 3 questions");
    assert_eq!(panel.took, Some(std::time::Duration::from_millis(12_400)));
    let headers: Vec<_> = panel
        .asked
        .iter()
        .map(|asked| asked.header.as_deref())
        .collect();
    assert_eq!(headers, [Some("Store"), Some("Checks"), None]);
    assert_eq!(panel.asked[1].picks, ["a", "c"]);
    assert_eq!(panel.asked[2].picks.len(), 0);
}

#[test]
fn a_dismissed_set_is_the_head_alone() {
    let rows = [
        prompt(1, 1, false),
        asked_row(
            vec![item("", "Which?", false, &[])],
            vec![answered_at(4, 3_000, &[], true)],
        ),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    let panel = answered(&built.lines[1]);
    assert!(panel.declined && panel.asked.is_empty());
    assert_eq!(panel.title, "You dismissed 1 question");
}

#[test]
fn a_call_stays_until_its_questions_are_answered() {
    let rows = [
        prompt(1, 1, false),
        call_row(&["Which?"]),
        asked_row(vec![item("", "Which?", false, &[])], Vec::new()),
    ];
    let waiting = lines_of(&rows, Some(1), &idle_detail(), &[]);
    assert_eq!(
        kinds(&waiting).len(),
        3,
        "the call and the waiting line show"
    );
}

#[test]
fn a_call_with_other_questions_keeps_its_line() {
    let rows = [
        prompt(1, 1, false),
        call_row(&["Something else?"]),
        asked_row(
            vec![item("", "Which?", false, &[])],
            vec![answered_at(4, 3_000, &[Some("a")], false)],
        ),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    assert_eq!(built.lines.len(), 3);
}

/// Builds a named call with the same question text and an optional reply.
fn repeated_call(seq: u64, tool: &str, reply: Option<serde_json::Value>) -> Row {
    let call = format!("c{seq}");
    row(
        entry_at(
            seq,
            1,
            900,
            EntryKind::ToolCall {
                call: call.clone(),
                tool: tool.to_owned(),
                input: json!({"questions": [{"question": "Which?"}]}),
            },
        ),
        reply
            .into_iter()
            .map(|reply| {
                entry_at(
                    seq + 8,
                    1,
                    3200,
                    EntryKind::ToolResult {
                        call: call.clone(),
                        output: reply.to_string(),
                        is_error: false,
                        truncated: false,
                    },
                )
            })
            .collect(),
    )
}

/// Only the exact, earlier ask disappears. Identical later, foreign, busy and denied calls stay.
#[test]
fn one_answered_set_does_not_hide_its_neighbours() {
    let rows = [
        prompt(1, 1, false),
        repeated_call(
            2,
            ASK,
            Some(json!({
                "answers": [{"question": "Which?", "picked": ["A"]}],
                "cancelled": false
            })),
        ),
        repeated_call(3, "mcp__other__ensemblr_ask_user_question", None),
        repeated_call(
            4,
            ASK,
            Some(json!({"answers": [], "cancelled": false, "summary": "Busy"})),
        ),
        repeated_call(5, ASK, None),
        row(
            entry_at(
                6,
                1,
                1200,
                EntryKind::ApprovalRequested {
                    request: "approval".to_owned(),
                    tool: ASK.to_owned(),
                    input: json!({"questions": [{"question": "Which?"}]}),
                    reason: AskReason::default(),
                },
            ),
            vec![entry_at(
                7,
                1,
                1500,
                EntryKind::ApprovalAnswered {
                    request: "approval".to_owned(),
                    answer: ApprovalAnswer::Deny,
                },
            )],
        ),
        row(
            entry_at(
                8,
                1,
                1000,
                EntryKind::QuestionAsked {
                    request: "control-ask".to_owned(),
                    questions: vec![item("", "Which?", false, &["A"])],
                },
            ),
            vec![answered_at(9, 3000, &[Some("A")], false)],
        ),
        repeated_call(10, ASK, None),
    ];
    let built = lines_of(&rows, Some(1), &idle_detail(), &[]);
    let calls: Vec<_> = built
        .lines
        .iter()
        .filter_map(|line| {
            if let Entry::Tool(_) = line.entry
                && let Some(Source::Entry(seq)) = Source::of(&line.id)
            {
                Some(seq.0)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(calls, [3, 4, 5, 10]);
    let refused = built
        .lines
        .iter()
        .find_map(|line| match &line.entry {
            Entry::Tool(call) if call.state == CallState::Refused => Some(call),
            _ => None,
        })
        .expect("the denied ask remains visible");
    assert_eq!(refused.verb, "Didn't ask you");
}

/// A request ID selects the exact reply, even with a more recent identical call.
#[test]
fn the_paired_reply_disambiguates_multi_select_and_other_text() {
    let rows = [
        prompt(1, 1, false),
        repeated_call(
            2,
            ASK,
            Some(json!({
                "requestId": "control-ask",
                "answers": [{"question": "Which?", "picked": ["A", "B"], "other": "my own, words"}],
                "cancelled": false
            })),
        ),
        repeated_call(3, ASK, None),
        row(
            entry_at(
                4,
                1,
                1000,
                EntryKind::QuestionAsked {
                    request: "control-ask".to_owned(),
                    questions: vec![item("", "Which?", true, &["A", "B", "A, B"])],
                },
            ),
            vec![answered_at(5, 3000, &[Some("A, B, my own, words")], false)],
        ),
    ];
    let built = lines_of(&rows, None, &idle_detail(), &[]);
    assert_eq!(built.lines.len(), 3);
    let panel = answered(built.lines.last().unwrap());
    assert_eq!(panel.asked[0].picks, ["A", "B", "my own, words"]);
}
