//! Questions Claude asks the user partway through a turn, and their answers
//! (ADR 0035).

use serde::{Deserialize, Serialize};

/// Claude asks the user one to four Questions at once and waits for the
/// answers: Claude Code's `AskUserQuestion` tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionPrompt {
    /// What to answer it under.
    pub request: String,
    /// The Questions, in the order Claude asked them. Answers go back in
    /// the same order.
    pub questions: Vec<Question>,
}

/// One Question with the options Claude offers for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// The whole question, such as "Which format should the report use?".
    pub question: String,
    /// A short label for it, shown as a chip, such as "Format". Claude Code
    /// asks for 12 characters at most; the daemon doesn't cut it.
    pub header: String,
    /// Whether the user may pick more than one option.
    pub multi_select: bool,
    /// The options, two to four, the one Claude recommends first. Claude
    /// never sends "Other": a client offers it itself, as a text field.
    pub options: Vec<QuestionOption>,
}

/// One option of a [`Question`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionOption {
    /// What the option is called, as Claude wrote it. A reply picks the
    /// option by this label.
    pub label: String,
    /// What picking it means.
    pub description: String,
    /// A mockup, code snippet or comparison to show while the option has
    /// focus, in Markdown. `None` when Claude gave none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    /// Whether Claude recommends it: its label ends in "(Recommended)".
    #[serde(default)]
    pub recommended: bool,
}

impl QuestionOption {
    /// The label without the "(Recommended)" Claude adds to the option it
    /// recommends, for a client that marks that option another way.
    #[must_use]
    pub fn plain_label(&self) -> &str {
        plain_label(&self.label)
    }
}

/// The suffix Claude adds to the label of the option it recommends.
pub const RECOMMENDED: &str = "(Recommended)";

/// `label` without a trailing [`RECOMMENDED`] and the space before it.
#[must_use]
pub fn plain_label(label: &str) -> &str {
    label.strip_suffix(RECOMMENDED).map_or(label, str::trim_end)
}

/// The user's answer to a [`QuestionPrompt`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum QuestionAnswer {
    /// The user answered.
    Answered {
        /// One reply for each Question, in the order Claude asked them.
        replies: Vec<QuestionReply>,
    },
    /// The user declined to answer. Claude is told so and goes on.
    Declined,
}

/// The user's reply to one [`Question`]. A reply with nothing picked and no
/// text leaves the Question unanswered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionReply {
    /// The labels of the options picked, from [`QuestionOption::label`]. At
    /// most one for a Question that isn't multi-select.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub picked: Vec<String>,
    /// What the user wrote under "Other". For a Question that isn't
    /// multi-select it takes the place of a picked option.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other: Option<String>,
    /// A note the user added to the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// How a [`QuestionPrompt`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionResolution {
    /// A client answered it.
    Answered,
    /// A client declined it.
    Declined,
    /// Claude Code took it back, or its process ended, before anyone
    /// answered.
    Withdrawn,
}

/// One Question as the Task's history keeps it, with what the user
/// answered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnsweredQuestion {
    /// The Question's chip label.
    pub header: String,
    /// The whole question.
    pub question: String,
    /// What Claude was told the user answered: the picked labels and the
    /// text under "Other", joined with ", ". `None` when the user left it
    /// unanswered or declined.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    /// The note the user added, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{QuestionAnswer, QuestionOption, QuestionReply, plain_label};

    #[test]
    fn the_recommended_suffix_comes_off_the_label_shown() {
        assert_eq!(plain_label("Summary (Recommended)"), "Summary");
        assert_eq!(plain_label("Summary"), "Summary");
        let option = QuestionOption {
            label: "Tabs(Recommended)".to_owned(),
            description: String::new(),
            preview: None,
            recommended: true,
        };
        assert_eq!(option.plain_label(), "Tabs");
    }

    #[test]
    fn an_answer_is_tagged_and_leaves_out_empty_fields() {
        let answer = QuestionAnswer::Answered {
            replies: vec![
                QuestionReply {
                    picked: vec!["Summary".to_owned()],
                    ..QuestionReply::default()
                },
                QuestionReply {
                    other: Some("Both".to_owned()),
                    notes: Some("short".to_owned()),
                    ..QuestionReply::default()
                },
            ],
        };
        assert_eq!(
            serde_json::to_value(&answer).unwrap(),
            json!({
                "answer": "answered",
                "replies": [
                    {"picked": ["Summary"]},
                    {"other": "Both", "notes": "short"},
                ],
            })
        );
        assert_eq!(
            serde_json::to_value(QuestionAnswer::Declined).unwrap(),
            json!({"answer": "declined"})
        );
    }
}
