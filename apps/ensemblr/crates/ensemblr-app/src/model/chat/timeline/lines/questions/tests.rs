use ensemblr_core::timeline::{EntryKind, QuestionChoice, QuestionItem, TimelineEntry};
use ensemblr_ui::timeline::{Answered, Entry, Questions};
use serde_json::json;

use super::picks;
use crate::model::chat::timeline::Row;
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
            request: "ask".to_owned(),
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
                request: "ask".to_owned(),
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

#[test]
fn a_multi_select_answer_splits_into_each_option_and_the_users_own_words() {
    let question = item(
        "",
        "Which?",
        true,
        &["just check", "Clippy, strict", "Clippy"],
    );
    assert_eq!(
        picks("just check, Clippy, strict, my own, words", &question),
        ["just check", "Clippy, strict", "my own, words"],
    );
    assert_eq!(picks("Clippy", &question), ["Clippy"]);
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
