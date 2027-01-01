//! Claude's Questions and the user's answers as the log writes them down.

use serde::{Deserialize, Serialize};

use crate::event::AnsweredQuestion;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredAnsweredQuestion {
    pub header: String,
    pub question: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

impl StoredAnsweredQuestion {
    /// `questions` as the log keeps them, in order.
    pub(super) fn from_questions(questions: &[AnsweredQuestion]) -> Vec<Self> {
        questions.iter().map(Self::from_question).collect()
    }

    pub(super) fn from_question(question: &AnsweredQuestion) -> Self {
        Self {
            header: question.header.clone(),
            question: question.question.clone(),
            answer: question.answer.clone(),
            notes: question.notes.clone(),
        }
    }

    pub(super) fn to_question(&self) -> AnsweredQuestion {
        AnsweredQuestion {
            header: self.header.clone(),
            question: self.question.clone(),
            answer: self.answer.clone(),
            notes: self.notes.clone(),
        }
    }

    /// The lines search finds `questions` by: each question, its answer
    /// and its note.
    pub fn searchable(questions: &[Self]) -> String {
        questions
            .iter()
            .flat_map(|question| {
                [
                    Some(&question.question),
                    question.answer.as_ref(),
                    question.notes.as_ref(),
                ]
            })
            .flatten()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join("\n")
    }
}
