//! The agent's Questions as lines: waiting, answered as one panel,
//! dismissed or withdrawn, and which `ensemblr_ask_user_question` call the
//! panel stands in for.

use std::collections::HashSet;

use ensemblr_core::timeline::{EntryKind, QuestionItem, TimelineSeq};
use ensemblr_ui::timeline::{Answered, Asked, Questions};
use gpui::SharedString;
use serde_json::Value;

use super::Facts;
use super::turns::millis;
use crate::model::chat::timeline::rows::EntryRow;
use crate::strings::chat::timeline as words;

/// The control tool that asks the user Questions, as the last segment of
/// a call's name reads it.
const ASK_TOOL: &str = "ensemblr_ask_user_question";

/// Questions at `row`: waiting, answered, dismissed, or withdrawn.
///
/// `request` is the request's id, `questions` what was asked, `facts` what
/// the Session still holds pending.
pub(super) fn asked(
    row: &EntryRow,
    request: &str,
    questions: &[QuestionItem],
    facts: &Facts<'_>,
) -> Questions {
    let answered = answer_of(row);
    let waiting = facts.detail.is_none_or(|detail| {
        detail
            .questions
            .iter()
            .any(|question| question.request == request)
    });
    match answered {
        Some((answers, false, at)) => Questions::Answered(Answered {
            title: words::answered_questions(
                answers.iter().filter(|answer| answer.is_some()).count(),
                questions.len(),
            )
            .into(),
            asked: questions
                .iter()
                .enumerate()
                .map(|(index, question)| {
                    block(question, answers.get(index).and_then(Option::as_deref))
                })
                .collect(),
            declined: false,
            took: took(row, at),
        }),
        Some((_, true, at)) => closed(words::dismissed_questions(questions.len()), took(row, at)),
        None if waiting => Questions::Waiting(words::WAITING_ANSWER.into()),
        None => closed(words::withdrawn_questions(questions.len()), None),
    }
}

/// The answers `row`'s request got, whether they were declined, and when.
fn answer_of(row: &EntryRow) -> Option<(&[Option<String>], bool, i64)> {
    row.followers
        .iter()
        .find_map(|follower| match &follower.kind {
            EntryKind::QuestionAnswered {
                answers, declined, ..
            } => Some((answers.as_slice(), *declined, follower.at)),
            _ => None,
        })
}

/// A panel that is its head alone.
fn closed(title: String, took: Option<std::time::Duration>) -> Questions {
    Questions::Answered(Answered {
        title: title.into(),
        asked: Vec::new(),
        declined: true,
        took,
    })
}

/// How long the user took: from the ask to `answered_at`.
fn took(row: &EntryRow, answered_at: i64) -> Option<std::time::Duration> {
    let span = answered_at - row.entry.at;
    (span >= 0).then(|| millis(span))
}

/// `question` with the `answer` the agent got, as its panel block.
fn block(question: &QuestionItem, answer: Option<&str>) -> Asked {
    Asked {
        header: Some(question.header.trim())
            .filter(|header| !header.is_empty())
            .map(|header| SharedString::from(header.to_owned())),
        question: question.question.clone().into(),
        picks: answer
            .map(|answer| picks(answer, question))
            .unwrap_or_default()
            .into_iter()
            .map(SharedString::from)
            .collect(),
        notes: None,
    }
}

/// The picks an `answer` holds: one for a Question that takes one, and for
/// a multi-select each option's label that leads the rest, then whatever
/// the user wrote, as the daemon joined them with ", ".
fn picks(answer: &str, question: &QuestionItem) -> Vec<String> {
    if !question.multi_select {
        return vec![answer.to_owned()];
    }
    let mut picks = Vec::new();
    let mut rest = answer;
    while !rest.is_empty() {
        let label = question
            .options
            .iter()
            .map(|option| option.label.as_str())
            .filter(|label| leads(rest, label))
            .max_by_key(|label| label.len());
        let Some(label) = label else {
            picks.push(rest.to_owned());
            break;
        };
        picks.push(label.to_owned());
        rest = rest
            .strip_prefix(label)
            .unwrap_or_default()
            .trim_start_matches(", ");
    }
    picks
}

/// Whether `label` is the first item of `rest`, a list joined by ", ".
fn leads(rest: &str, label: &str) -> bool {
    rest.strip_prefix(label)
        .is_some_and(|after| after.is_empty() || after.starts_with(", "))
}

/// The seqs of the `ensemblr_ask_user_question` calls in `group` whose
/// Questions were answered or dismissed in a panel of their own: the panel
/// replaces the call's line.
pub(super) fn answered_calls(group: &[(usize, &EntryRow)]) -> HashSet<TimelineSeq> {
    let panels: Vec<Vec<&str>> = group
        .iter()
        .filter(|(_, row)| answer_of(row).is_some())
        .filter_map(|(_, row)| match &row.entry.kind {
            EntryKind::QuestionAsked { questions, .. } => Some(
                questions
                    .iter()
                    .map(|question| question.question.as_str())
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    group
        .iter()
        .filter_map(|(_, row)| match &row.entry.kind {
            EntryKind::ToolCall { tool, input, .. }
                if tool.ends_with(ASK_TOOL) && panels.contains(&asked_in(input)) =>
            {
                Some(row.entry.seq)
            }
            _ => None,
        })
        .collect()
}

/// The Questions' texts in an `ensemblr_ask_user_question` call's input,
/// trimmed as the daemon trims them.
fn asked_in(input: &Value) -> Vec<&str> {
    input
        .get("questions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|question| question.get("question").and_then(Value::as_str))
        .map(str::trim)
        .collect()
}

#[cfg(test)]
mod tests;
