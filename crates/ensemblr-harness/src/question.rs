//! Claude asking the user Questions: Claude Code's `AskUserQuestion` tool.
//!
//! The tool reaches the session as a permission request. It is answered by
//! allowing it with the answers added to its input, the way the TypeScript
//! Agent SDK documents it: the original `questions`, an `answers` object
//! keyed by question text whose values are the picked labels (or the text
//! the user wrote) joined with ", ", and an `annotations` object, keyed the
//! same way, with the user's `notes` and the `preview` of the option they
//! picked. Claude Code turns those into the tool's result. Shapes read from
//! the TypeScript Agent SDK 0.3.296's `sdk-tools.d.ts`.

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::permission::{PermissionDecision, PermissionRequestId};

/// The name of Claude Code's tool that asks the user Questions, which every
/// Harness records its Questions under (ADR 0038, 0089).
pub const QUESTION_TOOL: &str = "AskUserQuestion";

/// What Claude is told when the user declines to answer.
pub const DECLINED: &str = "The user declined to answer these questions. Carry on without \
                            their answers, or ask in plain words if you can't.";

/// Claude asks the user one or more Questions and waits for the answers.
/// Answer it with [`QuestionRequest::answer`] or [`QuestionRequest::decline`]
/// and [`Session::answer_permission`](crate::Session::answer_permission).
#[derive(Debug, Clone, PartialEq)]
pub struct QuestionRequest {
    /// What to answer it under. Claude Code withdraws it with a
    /// [`PermissionCancelled`](crate::Event::PermissionCancelled) like any
    /// permission request.
    pub id: PermissionRequestId,
    /// The Questions, in the order Claude asked them.
    pub questions: Vec<Question>,
    /// The id of the tool call in the conversation.
    pub tool_use_id: Option<String>,
    /// The tool's input as Claude wrote it; the answer repeats it.
    pub input: Map<String, Value>,
}

/// One Question with the options Claude offers for it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Question {
    /// The whole question. The answer is keyed by it.
    pub question: String,
    /// A short label for it, shown as a chip.
    #[serde(default, deserialize_with = "string_or_empty")]
    pub header: String,
    /// Whether the user may pick more than one option.
    #[serde(default, rename = "multiSelect")]
    pub multi_select: bool,
    /// The options, the one Claude recommends first. Claude never offers
    /// "Other"; whoever asks the user adds it.
    #[serde(default)]
    pub options: Vec<QuestionOption>,
}

/// One option of a [`Question`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct QuestionOption {
    /// What the option is called. An answer names it by this label.
    pub label: String,
    /// What picking it means.
    #[serde(default, deserialize_with = "string_or_empty")]
    pub description: String,
    /// A mockup, code snippet or comparison to show while the option has
    /// focus, in the format the session asked for: Markdown.
    #[serde(default, deserialize_with = "string_or_none")]
    pub preview: Option<String>,
}

/// The user's reply to one [`Question`]. Nothing picked and no text leaves
/// the Question unanswered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    /// The labels of the options picked.
    pub picked: Vec<String>,
    /// What the user wrote instead of, or besides, picking an option.
    pub other: Option<String>,
    /// A note the user added to the answer.
    pub notes: Option<String>,
}

/// The answers to a [`QuestionRequest`], ready for Claude.
#[derive(Debug, Clone, PartialEq)]
pub struct Answers {
    /// What Claude is told each Question's answer is, in the order asked;
    /// `None` for one left unanswered.
    pub answers: Vec<Option<String>>,
    /// The answer to the request that carries them.
    pub decision: PermissionDecision,
}

/// Why replies don't fit the Questions they answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReplyError {
    /// There isn't one reply for each Question.
    #[error("The agent asked {expected} questions, but {given} replies came.")]
    Count {
        /// How many Questions Claude asked.
        expected: usize,
        /// How many replies came.
        given: usize,
    },
    /// A reply picks an option the Question doesn't have.
    #[error("“{label}” isn't one of the options for “{question}”.")]
    UnknownOption {
        /// The Question.
        question: String,
        /// The label that matched none of its options.
        label: String,
    },
    /// A reply to a Question that takes one answer gives more.
    #[error("“{question}” takes one answer: an option or your own.")]
    OneAnswer {
        /// The Question.
        question: String,
    },
}

impl QuestionRequest {
    /// Reads an `AskUserQuestion` call's input. `None` when it isn't an
    /// object with at least one readable Question, so the call goes to the
    /// user as an ordinary permission request instead.
    ///
    /// Another backend, such as Codex's, builds its Questions by writing
    /// them in this input's shape.
    #[must_use]
    pub fn read(
        id: PermissionRequestId,
        input: &Value,
        tool_use_id: Option<String>,
    ) -> Option<Self> {
        let Value::Object(input) = input else {
            return None;
        };
        let questions = Vec::<Question>::deserialize(input.get("questions")?).ok()?;
        if questions.is_empty() {
            return None;
        }
        Some(Self {
            id,
            questions,
            tool_use_id,
            input: input.clone(),
        })
    }

    /// Answers the Questions with `replies`, one for each in the order
    /// asked: Claude Code runs the tool with the answers in its input.
    ///
    /// # Errors
    ///
    /// A [`ReplyError`] when the replies don't fit the Questions.
    pub fn answer(&self, replies: &[Reply]) -> Result<Answers, ReplyError> {
        if replies.len() != self.questions.len() {
            return Err(ReplyError::Count {
                expected: self.questions.len(),
                given: replies.len(),
            });
        }
        let mut answers = Vec::with_capacity(replies.len());
        let mut answered = Map::new();
        let mut annotations = Map::new();
        for (question, reply) in self.questions.iter().zip(replies) {
            let chosen = question.chosen(reply)?;
            let answer = chosen.answer();
            if let Some(answer) = &answer {
                answered.insert(question.question.clone(), answer.clone().into());
            }
            if let Some(annotation) = chosen.annotation() {
                annotations.insert(question.question.clone(), annotation);
            }
            answers.push(answer);
        }
        let mut input = self.input.clone();
        input.insert("answers".to_owned(), Value::Object(answered));
        if !annotations.is_empty() {
            input.insert("annotations".to_owned(), Value::Object(annotations));
        }
        Ok(Answers {
            answers,
            decision: PermissionDecision::Allow {
                updated_input: Some(Value::Object(input)),
            },
        })
    }

    /// Declines to answer: the tool doesn't run, Claude is told
    /// [`DECLINED`], and the turn goes on.
    #[must_use]
    pub fn decline(&self) -> PermissionDecision {
        PermissionDecision::deny(DECLINED)
    }

    /// Refuses to put the Questions to the user at all: the tool doesn't
    /// run, and the agent is told `message`, what to do instead (Ensemblr's
    /// AFK). Claude Code reads it as the denial's message; Pi's driver
    /// hands it to its extension as `{"refused": message}`, which returns
    /// it as the tool's text; Codex's answer carries no text
    /// ([`Session::refusal_reaches_model`](crate::Session::refusal_reaches_model)).
    #[must_use]
    pub fn refuse(&self, message: &str) -> PermissionDecision {
        PermissionDecision::deny(message)
    }
}

/// A reply checked against its Question.
struct Chosen<'a> {
    /// The options picked, in the order Claude offered them.
    picked: Vec<&'a QuestionOption>,
    other: Option<&'a str>,
    notes: Option<&'a str>,
}

impl Question {
    fn chosen<'a>(&'a self, reply: &'a Reply) -> Result<Chosen<'a>, ReplyError> {
        if let Some(label) = reply
            .picked
            .iter()
            .find(|label| !self.options.iter().any(|option| &option.label == *label))
        {
            return Err(ReplyError::UnknownOption {
                question: self.question.clone(),
                label: label.clone(),
            });
        }
        let wanted: BTreeSet<&str> = reply.picked.iter().map(String::as_str).collect();
        let picked: Vec<&QuestionOption> = self
            .options
            .iter()
            .filter(|option| wanted.contains(option.label.as_str()))
            .collect();
        let other = written(reply.other.as_deref());
        if !self.multi_select && picked.len() + usize::from(other.is_some()) > 1 {
            return Err(ReplyError::OneAnswer {
                question: self.question.clone(),
            });
        }
        Ok(Chosen {
            picked,
            other,
            notes: written(reply.notes.as_deref()),
        })
    }
}

impl Chosen<'_> {
    /// The labels picked and the text written, joined with ", ".
    fn answer(&self) -> Option<String> {
        let parts: Vec<&str> = self
            .picked
            .iter()
            .map(|option| option.label.as_str())
            .chain(self.other)
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The user's note, and the preview of the one option picked when
    /// nothing else was.
    fn annotation(&self) -> Option<Value> {
        let mut annotation = Map::new();
        if let ([option], None) = (self.picked.as_slice(), self.other)
            && let Some(preview) = &option.preview
        {
            annotation.insert("preview".to_owned(), preview.as_str().into());
        }
        if let Some(notes) = self.notes {
            annotation.insert("notes".to_owned(), notes.into());
        }
        (!annotation.is_empty()).then_some(Value::Object(annotation))
    }
}

/// `text` trimmed, or `None` when nothing is left.
fn written(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

fn string_or_none<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(text) if !text.trim().is_empty() => Some(text),
        _ => None,
    })
}

fn string_or_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    Ok(string_or_none(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
mod tests;
