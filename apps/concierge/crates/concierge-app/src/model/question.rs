//! Claude's Questions as the prompt shows them: which Question is open, the
//! choice the keyboard is on, and the user's answers as far as they got.
//! Plain data; `state::task` keeps one for the oldest Questions waiting, and
//! `ui::question` renders it.
//!
//! Each Question lists Claude's options and then "Other", a text field the
//! prompt adds itself. With more than one Question the prompt steps through
//! them and ends on a review of every answer before it sends them.

use concierge_client::{Question, QuestionAnswer, QuestionOption, QuestionPrompt, QuestionReply};
pub(crate) use ensemblr_ui::question::{Confirmed, Draft, Step};
use ensemblr_ui::question::{Form, Shape, trimmed};

/// The prompt for one [`QuestionPrompt`]: `ensemblr_ui::question`'s form,
/// which Ensemblr's question card steps through too.
pub(crate) type QuestionForm = Form<Question>;

/// The prompt for `prompt`, on its first Question with nothing picked.
pub(crate) fn form(prompt: QuestionPrompt) -> QuestionForm {
    Form::new(prompt.request, prompt.questions, |question| Shape {
        options: question.options.len(),
        multi_select: question.multi_select,
    })
}

/// What a [`QuestionForm`] shows on its review and sends back.
pub(crate) trait Answers {
    /// What Question `index` is answered with, as the review shows it: the
    /// picked options' labels and the text under "Other", joined with ", ".
    /// `None` while it is unanswered.
    fn summary(&self, index: usize) -> Option<String>;

    /// The answer to send: one reply per Question, in Claude's order.
    fn answer(&self) -> QuestionAnswer;
}

impl Answers for QuestionForm {
    fn summary(&self, index: usize) -> Option<String> {
        self.summary_with(index, |question, n| {
            question.options.get(n).map(QuestionOption::plain_label)
        })
    }

    fn answer(&self) -> QuestionAnswer {
        let replies = self
            .answered()
            .map(|(question, draft)| reply(question, draft))
            .collect();
        QuestionAnswer::Answered { replies }
    }
}

/// The reply `draft` makes to `question`: the labels exactly as Claude
/// wrote them, and the text and note without the spaces around them.
fn reply(question: &Question, draft: &Draft) -> QuestionReply {
    QuestionReply {
        picked: draft
            .picked()
            .iter()
            .filter_map(|&n| question.options.get(n).map(|option| option.label.clone()))
            .collect(),
        other: if draft.is_other_chosen() {
            trimmed(draft.other())
        } else {
            None
        },
        notes: trimmed(draft.notes()),
    }
}

/// How an option's preview is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PreviewStyle {
    /// As Markdown, its code fences in monospace.
    Markdown,
    /// One fenced code block and nothing else: Markdown sets it on a panel
    /// of its own, so it needs no frame around it.
    Code,
    /// As it is, in monospace: a drawing whose spaces line it up.
    Monospace,
}

impl PreviewStyle {
    /// How to set `preview`, once [`unwrapped`]. Markdown unless it looks
    /// drawn: box-drawing characters, ASCII frames, or runs of spaces that
    /// line text up outside a Markdown table. A preview with code fences is
    /// Markdown, which sets them in monospace.
    pub(crate) fn of(preview: &str) -> Self {
        let preview = unwrapped(preview);
        let trimmed = preview.trim();
        if trimmed.matches("```").count() == 2
            && trimmed.starts_with("```")
            && trimmed.ends_with("```")
        {
            return Self::Code;
        }
        if preview.contains("```") {
            return Self::Markdown;
        }
        let drawn = preview.lines().any(|line| {
            let text = line.trim();
            line.chars().any(|c| ('\u{2500}'..='\u{259f}').contains(&c))
                || text.starts_with("+-")
                // A Markdown table pads its cells, and isn't drawn.
                || (text.contains("   ") && !text.starts_with('|'))
        });
        if drawn {
            Self::Monospace
        } else {
            Self::Markdown
        }
    }
}

/// `preview` as it is shown: Markdown fenced as a `markdown` or `md` code
/// block, as Claude sometimes sends a mockup of a document, comes out of
/// its fence so it reads as the document rather than as its source.
pub(crate) fn unwrapped(preview: &str) -> &str {
    let trimmed = preview.trim();
    if trimmed.matches("```").count() != 2 {
        return preview;
    }
    let Some((language, body)) = trimmed
        .strip_prefix("```")
        .and_then(|rest| rest.split_once('\n'))
    else {
        return preview;
    };
    let markdown = matches!(
        language.trim().to_ascii_lowercase().as_str(),
        "markdown" | "md"
    );
    match body.trim_end().strip_suffix("```") {
        Some(body) if markdown => body.trim_end(),
        _ => preview,
    }
}

#[cfg(test)]
mod tests;
