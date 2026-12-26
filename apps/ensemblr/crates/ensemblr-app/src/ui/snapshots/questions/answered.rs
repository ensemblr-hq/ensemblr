//! The answered questionnaire's scenes: what the timeline shows once the
//! user answered `ensemblr_ask_user_question`, as one panel in place of the
//! call's line: a long question, a multi-select, a blank answer, and a
//! questionnaire the user dismissed.

use std::sync::Arc;

use ensemblr_core::timeline::{EntryKind, QuestionChoice, QuestionItem, TimelineEntry};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use serde_json::json;

use super::super::chat::{fixtures, timeline};
use super::super::{Chromes, Scene};
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::rows::EntryRow;

/// The tool a questionnaire's call goes by.
const ASK_TOOL: &str = "mcp__ensemblr__ensemblr_ask_user_question";

/// This part's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("questions-answered", answered),
        scene("questions-dismissed", dismissed),
    ]
}

/// An option with no description.
fn choice(label: &str) -> QuestionChoice {
    QuestionChoice {
        label: label.to_owned(),
        description: String::new(),
        preview: None,
    }
}

/// The three Questions of a round: one with a long text, a multi-select
/// and one the user left blank.
fn round() -> Vec<QuestionItem> {
    vec![
        QuestionItem {
            header: "Store".to_owned(),
            question: "Where should the timeline's attachments live once a Session closes, and \
                       who keeps the copy when the Workspace is archived and its worktree is \
                       deleted from this Machine?"
                .to_owned(),
            multi_select: false,
            options: vec![choice("In the store"), choice("Beside the worktree")],
        },
        QuestionItem {
            header: "Checks".to_owned(),
            question: "Which checks should block the merge on this branch?".to_owned(),
            multi_select: true,
            options: vec![
                choice("just check"),
                choice("Clippy, strict"),
                choice("rust-doctor"),
                choice("The bench"),
            ],
        },
        QuestionItem {
            header: "Rollout".to_owned(),
            question: "Ship the new layout behind a setting, or for everyone in 0.3?".to_owned(),
            multi_select: false,
            options: vec![choice("Behind a setting"), choice("For everyone")],
        },
    ]
}

/// The Question texts as the call's input carries them.
fn input(questions: &[QuestionItem]) -> serde_json::Value {
    json!({
        "questions": questions
            .iter()
            .map(|question| json!({ "question": question.question, "header": question.header }))
            .collect::<Vec<_>>(),
    })
}

/// Returns the Control reply for `request` with the `picks` per question.
/// When `declined` is true, the reply records a dismissal.
fn questionnaire_result(
    request: &str,
    questions: &[QuestionItem],
    picks: &[&[&str]],
    declined: bool,
) -> TimelineEntry {
    let structured: Vec<_> = questions
        .iter()
        .zip(picks)
        .map(|(question, labels)| json!({"question": question.question, "picked": labels}))
        .collect();
    fixtures::entry(
        5,
        1,
        EntryKind::ToolResult {
            call: "call-2".to_owned(),
            output: json!({
                "requestId": request,
                "answers": structured,
                "cancelled": declined,
            })
            .to_string(),
            is_error: false,
            truncated: false,
        },
    )
}

/// Returns a turn whose Control questionnaire got these `picks` for its
/// `questions` after 12 seconds, or was dismissed when `declined` is true.
fn rows(questions: Vec<QuestionItem>, picks: &[&[&str]], declined: bool) -> Vec<Row> {
    let request = "control-3";
    let answers = picks
        .iter()
        .map(|labels| (!labels.is_empty()).then(|| labels.join(", ")))
        .collect();
    let result = questionnaire_result(request, &questions, picks, declined);
    let call = |seq: u64, kind: EntryKind| fixtures::entry(seq, 1, kind);
    let ask: TimelineEntry = call(
        2,
        EntryKind::ToolCall {
            call: "call-2".to_owned(),
            tool: ASK_TOOL.to_owned(),
            input: input(&questions),
        },
    );
    let mut asked = call(
        3,
        EntryKind::QuestionAsked {
            request: request.to_owned(),
            questions,
        },
    );
    let mut reply = call(
        4,
        EntryKind::QuestionAnswered {
            request: request.to_owned(),
            answers,
            declined,
        },
    );
    asked.at = ask.at + 500;
    reply.at = asked.at + 12_400;
    let row = |entry, followers| {
        Row::Entry(Arc::new(EntryRow {
            entry,
            followers,
            steps: Vec::new(),
        }))
    };
    vec![
        fixtures::prompt(
            1,
            1,
            "Fan the store redesign out, then ask me what the reports leave open.",
        ),
        row(ask, vec![result]),
        row(asked, vec![reply]),
        fixtures::text(
            6,
            1,
            "Thanks. I'll keep the attachments in the store and leave the rollout for now.",
        ),
    ]
}

/// A round of three, the first answered, the second with two picks, the
/// third left blank.
fn answered(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let picks: &[&[&str]] = &[&["In the store"], &["just check", "Clippy, strict"], &[]];
    timeline::idle_with(rows(round(), picks, false), chrome, window, cx)
}

/// A round the user dismissed.
fn dismissed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    timeline::idle_with(rows(round(), &[], true), chrome, window, cx)
}
