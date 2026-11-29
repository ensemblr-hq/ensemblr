//! The agent's Questions as lines: waiting, answered as one panel,
//! dismissed or withdrawn, and which `ensemblr_ask_user_question` call the
//! panel stands in for.

use std::collections::{HashMap, HashSet};

use ensemblr_core::timeline::{EntryKind, QuestionItem, TimelineSeq};
use ensemblr_ui::timeline::{Answered, Asked, Questions};
use gpui::SharedString;
use serde_json::Value;

use super::Facts;
use super::calls::{self, control};
use super::turns::millis;
use crate::model::chat::timeline::rows::EntryRow;
use crate::strings::chat::question_heads as words;
use crate::strings::chat::timeline::WAITING_ANSWER;
use crate::strings::control_calls::Op;

/// Questions at `row`: waiting, answered, dismissed, or withdrawn.
///
/// `request` is the request's id, `questions` what was asked, `facts` what
/// the Session still holds pending, and `reply` the paired Control reply if it arrived.
pub(super) fn asked(
    row: &EntryRow,
    request: &str,
    questions: &[QuestionItem],
    facts: &Facts<'_>,
    reply: Option<&Value>,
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
                    let answer = answers.get(index).and_then(Option::as_deref);
                    let structured =
                        reply.and_then(|reply| reply.get("answers")?.as_array()?.get(index));
                    block(question, answer, structured)
                })
                .collect(),
            declined: false,
            took: took(row, at),
        }),
        Some((_, true, at)) => closed(words::dismissed_questions(questions.len()), took(row, at)),
        None if waiting => Questions::Waiting(WAITING_ANSWER.into()),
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

/// The panel block for `question`, using its stored `answer` and any structured reply.
fn block(question: &QuestionItem, answer: Option<&str>, structured: Option<&Value>) -> Asked {
    Asked {
        header: Some(question.header.trim())
            .filter(|header| !header.is_empty())
            .map(|header| SharedString::from(header.to_owned())),
        question: question.question.clone().into(),
        picks: answer
            .map(|answer| {
                let picks = structured
                    .and_then(|reply| structured_picks(reply, question, answer))
                    .unwrap_or_else(|| vec![answer]);
                picks
                    .into_iter()
                    .map(|pick| pick.to_owned().into())
                    .collect()
            })
            .unwrap_or_default(),
        notes: None,
    }
}

/// Reads picks and custom text from the reply to `question` when they agree with its stored answer.
fn structured_picks<'a>(
    reply: &'a Value,
    question: &'a QuestionItem,
    answer: &str,
) -> Option<Vec<&'a str>> {
    if reply.get("question")?.as_str()? != question.question {
        return None;
    }
    let picked: HashSet<&str> = reply
        .get("picked")?
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<_>>()?;
    let other = reply
        .get("other")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty());
    let picks = question
        .options
        .iter()
        .map(|option| option.label.as_str())
        .filter(|label| picked.contains(label))
        .chain(other)
        .collect::<Vec<_>>();
    (picks.join(", ") == answer).then_some(picks)
}

/// A turn's answered panels and the exact Control call each one replaces.
#[derive(Debug, Default)]
pub(super) struct Pairings {
    pub(super) hidden: HashSet<TimelineSeq>,
    pub(super) replies: HashMap<TimelineSeq, Value>,
}

impl Pairings {
    /// Pairs each question set in `group` with at most one Control call, skipping `blocked` calls.
    pub(super) fn of(group: &[(usize, &EntryRow)], blocked: impl Fn(TimelineSeq) -> bool) -> Self {
        let mut calls: Vec<_> = group
            .iter()
            .filter(|(_, row)| !blocked(row.entry.seq))
            .filter_map(|(_, row)| AskCall::of(row))
            .collect();
        let mut paired = Self::default();
        for (_, row) in group {
            let EntryKind::QuestionAsked { request, questions } = &row.entry.kind else {
                continue;
            };
            let Some((_, declined, _)) = answer_of(row) else {
                continue;
            };
            let selected = calls
                .iter()
                .position(|call| call.request() == Some(request.as_str()))
                .or_else(|| {
                    request
                        .starts_with("control-")
                        .then(|| unique_legacy(&calls, row.entry.seq, questions, declined))
                        .flatten()
                });
            if let Some(index) = selected {
                let call = calls.remove(index);
                paired.hidden.insert(call.seq);
                paired.replies.insert(row.entry.seq, call.reply);
            }
        }
        paired
    }
}

/// Finds the sole legacy match in `calls` for the panel at `seq` with these
/// `questions` and dismissal flag `declined`, returning its index.
fn unique_legacy(
    calls: &[AskCall<'_>],
    seq: TimelineSeq,
    questions: &[QuestionItem],
    declined: bool,
) -> Option<usize> {
    let mut matching = calls
        .iter()
        .enumerate()
        .filter(|(_, call)| call.matches_legacy(seq, questions, declined));
    let (index, _) = matching.next()?;
    matching.next().is_none().then_some(index)
}

/// A Control call and its readable reply, eligible to own a question set.
struct AskCall<'a> {
    seq: TimelineSeq,
    input: &'a Value,
    reply: Value,
}

impl<'a> AskCall<'a> {
    /// Reads an exact Control ask from `row`, excluding failed and unanswered calls.
    fn of(row: &'a EntryRow) -> Option<Self> {
        let EntryKind::ToolCall { tool, input, .. } = &row.entry.kind else {
            return None;
        };
        if control::operation(tool) != Some(Op::AskUserQuestion) {
            return None;
        }
        let reply = match calls::result(&row.followers) {
            Some((_, output)) if output.is_error => return None,
            Some((_, output)) if !output.truncated => control::payload(output.text)?,
            _ => return None,
        };
        if reply.get("ok").and_then(Value::as_bool) == Some(false)
            || control::unanswered_questionnaire(&reply)
        {
            return None;
        }
        Some(Self {
            seq: row.entry.seq,
            input,
            reply,
        })
    }

    /// Returns the daemon request id if the reply identifies the question set.
    fn request(&self) -> Option<&str> {
        self.reply.get("requestId")?.as_str()
    }

    /// Whether this completed reply without an id matches the panel at `seq`.
    fn matches_legacy(&self, seq: TimelineSeq, questions: &[QuestionItem], declined: bool) -> bool {
        let Some(answers) = self.reply.get("answers").and_then(Value::as_array) else {
            return false;
        };
        let texts = || questions.iter().map(|question| question.question.as_str());
        self.seq < seq
            && self.request().is_none()
            && self.reply.get("cancelled").and_then(Value::as_bool) == Some(declined)
            && !questions.is_empty()
            && asked_in(self.input).into_iter().eq(texts())
            && if declined {
                answers.is_empty()
            } else {
                answers
                    .iter()
                    .map(|answer| answer.get("question").and_then(Value::as_str))
                    .eq(texts().map(Some))
            }
    }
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
