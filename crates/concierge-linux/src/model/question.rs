//! Claude's Questions as the prompt shows them: which Question is open, the
//! choice the keyboard is on, and the user's answers as far as they got.
//! Plain data; `state::task` keeps one for the oldest Questions waiting, and
//! `ui::question` renders it.
//!
//! Each Question lists Claude's options and then "Other", a text field the
//! prompt adds itself. With more than one Question the prompt steps through
//! them and ends on a review of every answer before it sends them.

use concierge_client::{Question, QuestionAnswer, QuestionOption, QuestionPrompt, QuestionReply};

/// Where the prompt is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// On one Question, by its index.
    Question(usize),
    /// On the review of every answer, before sending them.
    Review,
}

/// What Enter did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Confirmed {
    /// Nothing: "Other" has the keyboard in a Question that isn't
    /// multi-select, and nothing is typed in it.
    Stayed,
    /// Went on to the next Question or the review.
    Moved,
    /// The answers are ready to send.
    Send,
}

/// The user's answer to one Question so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Draft {
    /// The options picked, by index, in the order Claude listed them. At
    /// most one when the Question isn't multi-select.
    picked: Vec<usize>,
    /// What is typed under "Other".
    other: String,
    /// Whether "Other" is chosen. Only counts with something typed.
    other_chosen: bool,
    /// The note the user is adding to the answer.
    notes: String,
    /// Whether the note's field is open.
    note_open: bool,
}

impl Draft {
    /// Whether option `index` is picked.
    pub(crate) fn is_picked(&self, index: usize) -> bool {
        self.picked.contains(&index)
    }

    /// Whether "Other" is chosen with something typed in it.
    pub(crate) fn has_other(&self) -> bool {
        self.other_chosen && !self.other.trim().is_empty()
    }

    /// Whether "Other" is chosen, typed in or not.
    pub(crate) const fn is_other_chosen(&self) -> bool {
        self.other_chosen
    }

    /// What is typed under "Other".
    pub(crate) fn other(&self) -> &str {
        &self.other
    }

    /// The note, as typed.
    pub(crate) fn notes(&self) -> &str {
        &self.notes
    }

    /// Whether the note's field is open: the user opened it or wrote one.
    pub(crate) fn is_note_open(&self) -> bool {
        self.note_open || !self.notes.trim().is_empty()
    }

    /// Whether the Question has an answer.
    pub(crate) fn is_answered(&self) -> bool {
        !self.picked.is_empty() || self.has_other()
    }
}

/// The prompt for one [`QuestionPrompt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QuestionForm {
    prompt: QuestionPrompt,
    drafts: Vec<Draft>,
    step: Step,
    /// The choice the keyboard is on in the open Question: an option's
    /// index, or the number of options for "Other".
    focus: usize,
}

impl QuestionForm {
    /// The prompt for `prompt`, on its first Question with nothing picked.
    pub(crate) fn new(prompt: QuestionPrompt) -> Self {
        let drafts = vec![Draft::default(); prompt.questions.len()];
        Self {
            prompt,
            drafts,
            step: Step::Question(0),
            focus: 0,
        }
    }

    /// What the answers go back under.
    pub(crate) fn request(&self) -> &str {
        &self.prompt.request
    }

    pub(crate) fn questions(&self) -> &[Question] {
        &self.prompt.questions
    }

    pub(crate) const fn step(&self) -> Step {
        self.step
    }

    /// The choice the keyboard is on in the open Question.
    pub(crate) const fn focus(&self) -> usize {
        self.focus
    }

    /// The answer to Question `index` so far.
    pub(crate) fn draft(&self, index: usize) -> Option<&Draft> {
        self.drafts.get(index)
    }

    /// Whether the prompt ends on a review: it asks more than one Question.
    pub(crate) fn has_review(&self) -> bool {
        self.prompt.questions.len() > 1
    }

    /// The open Question, its index and its answer so far.
    pub(crate) fn current(&self) -> Option<(usize, &Question, &Draft)> {
        let Step::Question(index) = self.step else {
            return None;
        };
        Some((
            index,
            self.prompt.questions.get(index)?,
            self.drafts.get(index)?,
        ))
    }

    /// The index "Other" has in the open Question's choices.
    pub(crate) fn other_index(&self) -> Option<usize> {
        self.current()
            .map(|(_, question, _)| question.options.len())
    }

    /// Whether the keyboard is on "Other".
    pub(crate) fn is_on_other(&self) -> bool {
        self.other_index() == Some(self.focus)
    }

    /// Moves the keyboard `delta` choices down the open Question, staying
    /// inside its list.
    pub(crate) fn move_focus(&mut self, delta: isize) {
        if let Some(last) = self.other_index() {
            self.focus = self.focus.saturating_add_signed(delta).min(last);
        }
    }

    /// Puts the keyboard on choice `choice` without picking it.
    pub(crate) fn focus_on(&mut self, choice: usize) {
        if self.other_index().is_some_and(|last| choice <= last) {
            self.focus = choice;
        }
    }

    /// Picks choice `choice` of the open Question and puts the keyboard on
    /// it. A Question that isn't multi-select swaps its answer for it,
    /// "Other" included; a multi-select one toggles it.
    pub(crate) fn pick(&mut self, choice: usize) {
        let Some((index, question, _)) = self.current() else {
            return;
        };
        let multi = question.multi_select;
        let other = question.options.len();
        if choice > other {
            return;
        }
        self.focus = choice;
        let Some(draft) = self.drafts.get_mut(index) else {
            return;
        };
        match (choice == other, multi) {
            (true, true) => draft.other_chosen = !draft.other_chosen,
            (true, false) => {
                draft.picked.clear();
                draft.other_chosen = true;
            }
            (false, true) => {
                if let Some(at) = draft.picked.iter().position(|&n| n == choice) {
                    draft.picked.remove(at);
                } else {
                    draft.picked.push(choice);
                    draft.picked.sort_unstable();
                }
            }
            (false, false) => {
                draft.picked = vec![choice];
                draft.other_chosen = false;
            }
        }
    }

    /// Picks the choice numbered `number` on screen, counting from one. In
    /// a Question that isn't multi-select an option picked that way also
    /// moves on to the next Question or the review, when there is one;
    /// "Other" waits for its text. On the review, opens Question `number`.
    pub(crate) fn press_number(&mut self, number: usize) {
        let Some(choice) = number.checked_sub(1) else {
            return;
        };
        match self.step {
            Step::Question(index) => {
                let moves_on = self.number_moves_on()
                    && self
                        .current()
                        .is_some_and(|(_, question, _)| choice < question.options.len());
                self.pick(choice);
                if moves_on {
                    self.go_to(self.next_step(index));
                }
            }
            Step::Review => {
                if choice < self.prompt.questions.len() {
                    self.go_to(Step::Question(choice));
                }
            }
        }
    }

    /// Whether a number picking an option of the open Question also moves
    /// on: it isn't multi-select, and another Question or the review comes
    /// after it.
    pub(crate) fn number_moves_on(&self) -> bool {
        self.current().is_some_and(|(index, question, _)| {
            !question.multi_select && (index + 1 < self.prompt.questions.len() || self.has_review())
        })
    }

    /// Where the prompt goes on to from Question `index`: the next
    /// Question, or the review after the last.
    fn next_step(&self, index: usize) -> Step {
        if index + 1 < self.prompt.questions.len() {
            Step::Question(index + 1)
        } else {
            Step::Review
        }
    }

    /// Space: picks the choice the keyboard is on.
    pub(crate) fn toggle_focused(&mut self) {
        self.pick(self.focus);
    }

    /// Takes what is typed under "Other". Typing chooses it and puts the
    /// keyboard on it, which in a Question that isn't multi-select drops the
    /// option picked; clearing the field unchooses it.
    pub(crate) fn set_other(&mut self, text: &str) {
        let Some((index, question, _)) = self.current() else {
            return;
        };
        let multi = question.multi_select;
        let other = question.options.len();
        let Some(draft) = self.drafts.get_mut(index) else {
            return;
        };
        if draft.other == text {
            return;
        }
        text.clone_into(&mut draft.other);
        let typed = !text.trim().is_empty();
        draft.other_chosen = typed;
        if typed && !multi {
            draft.picked.clear();
        }
        if typed {
            self.focus = other;
        }
    }

    /// Opens the open Question's note field.
    pub(crate) fn open_note(&mut self) {
        if let Some(draft) = self.open_draft() {
            draft.note_open = true;
        }
    }

    /// Takes the note typed for the open Question.
    pub(crate) fn set_notes(&mut self, text: &str) {
        if let Some(draft) = self.open_draft() {
            text.clone_into(&mut draft.notes);
        }
    }

    /// Enter. On a Question that isn't multi-select it picks the choice
    /// the keyboard is on, then goes on: to the next Question, to the
    /// review after the last, or, with one Question, straight to sending.
    /// On the review it sends.
    pub(crate) fn confirm(&mut self) -> Confirmed {
        let Some((index, question, draft)) = self.current() else {
            return Confirmed::Send;
        };
        let on_other = self.focus == question.options.len();
        if on_other && !question.multi_select && draft.other.trim().is_empty() {
            return Confirmed::Stayed;
        }
        if !question.multi_select && (!on_other || !draft.has_other()) {
            self.pick(self.focus);
        }
        if index + 1 < self.prompt.questions.len() || self.has_review() {
            self.go_to(self.next_step(index));
            Confirmed::Moved
        } else {
            Confirmed::Send
        }
    }

    /// Opens `step`, with the keyboard on the open Question's answer, or
    /// its first option when it has none.
    pub(crate) fn go_to(&mut self, step: Step) {
        let valid = match step {
            Step::Question(index) => index < self.prompt.questions.len(),
            Step::Review => self.has_review(),
        };
        if !valid {
            return;
        }
        self.step = step;
        self.focus = self.current().map_or(0, |(_, question, draft)| {
            draft
                .picked
                .first()
                .copied()
                .unwrap_or(if draft.other_chosen {
                    question.options.len()
                } else {
                    0
                })
        });
    }

    /// Steps `delta` places through the Questions and the review, stopping
    /// at either end.
    pub(crate) fn step_by(&mut self, delta: isize) {
        let count = self.prompt.questions.len() + usize::from(self.has_review());
        let at = match self.step {
            Step::Question(index) => index,
            Step::Review => self.prompt.questions.len(),
        };
        let next = at.saturating_add_signed(delta).min(count.saturating_sub(1));
        self.go_to(if next < self.prompt.questions.len() {
            Step::Question(next)
        } else {
            Step::Review
        });
    }

    /// What Question `index` is answered with, as the review shows it: the
    /// picked options' labels and the text under "Other", joined with ", ".
    /// `None` while it is unanswered.
    pub(crate) fn summary(&self, index: usize) -> Option<String> {
        let question = self.prompt.questions.get(index)?;
        let draft = self.drafts.get(index)?;
        let parts: Vec<&str> = draft
            .picked
            .iter()
            .filter_map(|&n| question.options.get(n).map(QuestionOption::plain_label))
            .chain(draft.has_other().then(|| draft.other.trim()))
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The answer to send: one reply per Question, in Claude's order.
    pub(crate) fn answer(&self) -> QuestionAnswer {
        let replies = self
            .prompt
            .questions
            .iter()
            .zip(&self.drafts)
            .map(|(question, draft)| reply(question, draft))
            .collect();
        QuestionAnswer::Answered { replies }
    }

    fn open_draft(&mut self) -> Option<&mut Draft> {
        let Step::Question(index) = self.step else {
            return None;
        };
        self.drafts.get_mut(index)
    }
}

/// The reply `draft` makes to `question`: the labels exactly as Claude
/// wrote them, and the text and note without the spaces around them.
fn reply(question: &Question, draft: &Draft) -> QuestionReply {
    let trimmed = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
    QuestionReply {
        picked: draft
            .picked
            .iter()
            .filter_map(|&n| question.options.get(n).map(|option| option.label.clone()))
            .collect(),
        other: if draft.other_chosen {
            trimmed(&draft.other)
        } else {
            None
        },
        notes: trimmed(&draft.notes),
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
