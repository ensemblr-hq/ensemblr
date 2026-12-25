//! The card's state without its drawing: which Question is open, the choice
//! the keyboard is on, and the user's answers as far as they got.
//!
//! Each Question lists the agent's options and then a free-text choice, a
//! field the card adds itself. With more than one Question the card steps
//! through them and ends on a review of every answer before it sends them.

use ensemblr_base::plain_label;

use super::{Question, Reply};

/// Where the card is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    /// On one Question, by its index.
    Question(usize),
    /// On the review of every answer, before sending them.
    Review,
}

/// What Enter did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Confirmed {
    /// Nothing: the free-text choice has the keyboard in a Question that
    /// isn't multi-select, and nothing is typed in it.
    Stayed,
    /// Went on to the next Question or the review.
    Moved,
    /// The answers are ready to send.
    Send,
}

/// The user's answer to one Question so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Draft {
    /// The options picked, by index, in the order the agent listed them. At
    /// most one when the Question isn't multi-select.
    picked: Vec<usize>,
    /// What is typed under the free-text choice.
    other: String,
    /// Whether the free-text choice is chosen. Only counts with something
    /// typed.
    other_chosen: bool,
    /// The note the user is adding to the answer.
    notes: String,
    /// Whether the note's field is open.
    note_open: bool,
}

impl Draft {
    /// The options picked, by index, in the agent's order.
    pub(super) fn picked(&self) -> &[usize] {
        &self.picked
    }

    /// Whether option `index` is picked.
    pub(super) fn is_picked(&self, index: usize) -> bool {
        self.picked.contains(&index)
    }

    /// Whether the free-text choice is chosen with something typed in it.
    fn has_other(&self) -> bool {
        self.other_chosen && !self.other.trim().is_empty()
    }

    /// Whether the free-text choice is chosen, typed in or not.
    pub(super) const fn is_other_chosen(&self) -> bool {
        self.other_chosen
    }

    /// What is typed under the free-text choice.
    pub(super) fn other(&self) -> &str {
        &self.other
    }

    /// The note, as typed.
    pub(super) fn notes(&self) -> &str {
        &self.notes
    }

    /// Whether the note's field is open: the user opened it or wrote one.
    pub(super) fn is_note_open(&self) -> bool {
        self.note_open || !self.notes.trim().is_empty()
    }

    /// Whether the Question has an answer.
    pub(super) fn is_answered(&self) -> bool {
        !self.picked.is_empty() || self.has_other()
    }

    /// The reply this draft makes to `question`: the labels exactly as the
    /// agent wrote them, and the text and note without the spaces around
    /// them.
    fn reply(&self, question: &Question) -> Reply {
        Reply {
            picked: self
                .picked
                .iter()
                .filter_map(|&n| question.options.get(n))
                .map(|option| option.label.clone())
                .collect(),
            other: self.other_chosen.then(|| trimmed(&self.other)).flatten(),
            notes: trimmed(&self.notes),
        }
    }

    /// Picks choice `choice` of a Question that offers `options` options and
    /// is `multi_select`: one that isn't swaps its answer for it, the
    /// free-text choice included; a multi-select one toggles it.
    fn pick(&mut self, choice: usize, options: usize, multi_select: bool) {
        match (choice == options, multi_select) {
            (true, true) => self.other_chosen = !self.other_chosen,
            (true, false) => {
                self.picked.clear();
                self.other_chosen = true;
            }
            (false, true) => {
                if let Some(at) = self.picked.iter().position(|&n| n == choice) {
                    self.picked.remove(at);
                } else {
                    self.picked.push(choice);
                    self.picked.sort_unstable();
                }
            }
            (false, false) => {
                self.picked = vec![choice];
                self.other_chosen = false;
            }
        }
    }

    /// Where the keyboard goes when its Question, offering `options`
    /// options, opens: the first option picked, else the free-text choice
    /// when chosen, else the first option.
    fn first_choice(&self, options: usize) -> usize {
        self.picked
            .first()
            .copied()
            .unwrap_or(if self.other_chosen { options } else { 0 })
    }
}

/// `text` trimmed, or `None` when nothing is left.
fn trimmed(text: &str) -> Option<String> {
    Some(text.trim())
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}

/// The Questions of one request with the answers to them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Form {
    request: String,
    questions: Vec<Question>,
    drafts: Vec<Draft>,
    step: Step,
    /// The choice the keyboard is on in the open Question: an option's
    /// index, or the number of options for the free-text choice.
    focus: usize,
}

impl Form {
    /// The form for `questions`, answered under `request`, on its first
    /// Question with nothing picked.
    pub(super) fn new(request: String, questions: Vec<Question>) -> Self {
        let drafts = vec![Draft::default(); questions.len()];
        Self {
            request,
            questions,
            drafts,
            step: Step::Question(0),
            focus: 0,
        }
    }

    /// What the answers go back under.
    pub(super) fn request(&self) -> &str {
        &self.request
    }

    /// The Questions, in the agent's order.
    pub(super) fn questions(&self) -> &[Question] {
        &self.questions
    }

    /// Where the card is.
    pub(super) const fn step(&self) -> Step {
        self.step
    }

    /// The choice the keyboard is on in the open Question.
    pub(super) const fn focus(&self) -> usize {
        self.focus
    }

    /// The answer to Question `index` so far.
    pub(super) fn draft(&self, index: usize) -> Option<&Draft> {
        self.drafts.get(index)
    }

    /// One reply for each Question as it stands, in the agent's order.
    pub(super) fn replies(&self) -> Vec<Reply> {
        self.questions
            .iter()
            .zip(&self.drafts)
            .map(|(question, draft)| draft.reply(question))
            .collect()
    }

    /// Whether the card ends on a review: it asks more than one Question.
    pub(super) fn has_review(&self) -> bool {
        self.questions.len() > 1
    }

    /// The open Question, its index and its answer so far.
    pub(super) fn current(&self) -> Option<(usize, &Question, &Draft)> {
        let Step::Question(index) = self.step else {
            return None;
        };
        Some((index, self.questions.get(index)?, self.drafts.get(index)?))
    }

    /// The index the free-text choice has in the open Question's choices.
    pub(super) fn other_index(&self) -> Option<usize> {
        self.current()
            .map(|(_, question, _)| question.options.len())
    }

    /// Whether the keyboard is on the free-text choice.
    pub(super) fn is_on_other(&self) -> bool {
        self.other_index() == Some(self.focus)
    }

    /// Moves the keyboard `delta` choices down the open Question, staying
    /// inside its list.
    pub(super) fn move_focus(&mut self, delta: isize) {
        if let Some(last) = self.other_index() {
            self.focus = self.focus.saturating_add_signed(delta).min(last);
        }
    }

    /// Puts the keyboard on choice `choice` without picking it.
    pub(super) fn focus_on(&mut self, choice: usize) {
        if self.other_index().is_some_and(|last| choice <= last) {
            self.focus = choice;
        }
    }

    /// Picks choice `choice` of the open Question and puts the keyboard on
    /// it.
    pub(super) fn pick(&mut self, choice: usize) {
        let Step::Question(index) = self.step else {
            return;
        };
        let (Some(question), Some(draft)) = (self.questions.get(index), self.drafts.get_mut(index))
        else {
            return;
        };
        if choice > question.options.len() {
            return;
        }
        self.focus = choice;
        draft.pick(choice, question.options.len(), question.multi_select);
    }

    /// Picks the choice numbered `number` on screen, counting from one. In a
    /// Question that isn't multi-select an option picked that way also moves
    /// on to the next Question or the review, when there is one; the
    /// free-text choice waits for its text. On the review, opens Question
    /// `number`.
    pub(super) fn press_number(&mut self, number: usize) {
        let Some(choice) = number.checked_sub(1) else {
            return;
        };
        match self.step {
            Step::Question(index) => {
                let moves_on = self.number_moves_on()
                    && self.other_index().is_some_and(|other| choice < other);
                self.pick(choice);
                if moves_on {
                    self.go_to(self.next_step(index));
                }
            }
            Step::Review => {
                if choice < self.questions.len() {
                    self.go_to(Step::Question(choice));
                }
            }
        }
    }

    /// Whether a number picking an option of the open Question also moves on:
    /// it isn't multi-select, and another Question or the review comes after
    /// it.
    pub(super) fn number_moves_on(&self) -> bool {
        self.current()
            .is_some_and(|(_, question, _)| !question.multi_select && self.has_review())
    }

    /// Where the card goes on to from Question `index`: the next Question, or
    /// the review after the last.
    fn next_step(&self, index: usize) -> Step {
        if index + 1 < self.questions.len() {
            Step::Question(index + 1)
        } else {
            Step::Review
        }
    }

    /// Takes what is typed under the free-text choice. Typing chooses it and
    /// puts the keyboard on it, which in a Question that isn't multi-select
    /// drops the option picked; clearing the field unchooses it.
    pub(super) fn set_other(&mut self, text: &str) {
        let Step::Question(index) = self.step else {
            return;
        };
        let (Some(question), Some(draft)) = (self.questions.get(index), self.drafts.get_mut(index))
        else {
            return;
        };
        if draft.other == text {
            return;
        }
        text.clone_into(&mut draft.other);
        let typed = !text.trim().is_empty();
        draft.other_chosen = typed;
        if typed {
            if !question.multi_select {
                draft.picked.clear();
            }
            self.focus = question.options.len();
        }
    }

    /// Opens the open Question's note field.
    pub(super) fn open_note(&mut self) {
        if let Some(draft) = self.open_draft() {
            draft.note_open = true;
        }
    }

    /// Takes the note typed for the open Question.
    pub(super) fn set_notes(&mut self, text: &str) {
        if let Some(draft) = self.open_draft() {
            text.clone_into(&mut draft.notes);
        }
    }

    /// Enter. On a Question that isn't multi-select it picks the choice the
    /// keyboard is on, then goes on: to the next Question, to the review after
    /// the last, or, with one Question, straight to sending. On the review it
    /// sends.
    pub(super) fn confirm(&mut self) -> Confirmed {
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
        if self.has_review() {
            self.go_to(self.next_step(index));
            Confirmed::Moved
        } else {
            Confirmed::Send
        }
    }

    /// Opens `step`, with the keyboard on the open Question's answer, or its
    /// first option when it has none. A step the form has none of is left
    /// alone.
    pub(super) fn go_to(&mut self, step: Step) {
        let valid = match step {
            Step::Question(index) => index < self.questions.len(),
            Step::Review => self.has_review(),
        };
        if !valid {
            return;
        }
        self.step = step;
        self.focus = self.current().map_or(0, |(_, question, draft)| {
            draft.first_choice(question.options.len())
        });
    }

    /// Steps `delta` places through the Questions and the review, stopping at
    /// either end.
    pub(super) fn step_by(&mut self, delta: isize) {
        let count = self.questions.len() + usize::from(self.has_review());
        let at = match self.step {
            Step::Question(index) => index,
            Step::Review => self.questions.len(),
        };
        let next = at.saturating_add_signed(delta).min(count.saturating_sub(1));
        self.go_to(if next < self.questions.len() {
            Step::Question(next)
        } else {
            Step::Review
        });
    }

    /// What Question `index` is answered with, as the review shows it: the
    /// picked options' labels and the free text, joined with ", ". `None`
    /// while it is unanswered.
    pub(super) fn summary(&self, index: usize) -> Option<String> {
        let question = self.questions.get(index)?;
        let draft = self.drafts.get(index)?;
        let parts: Vec<&str> = draft
            .picked
            .iter()
            .filter_map(|&n| question.options.get(n))
            .map(|option| plain_label(&option.label))
            .chain(draft.has_other().then(|| draft.other.trim()))
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The draft of the open Question; `None` on the review.
    fn open_draft(&mut self) -> Option<&mut Draft> {
        let Step::Question(index) = self.step else {
            return None;
        };
        self.drafts.get_mut(index)
    }
}
