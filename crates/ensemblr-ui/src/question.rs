//! An agent's Questions as both apps' prompts step through them: which
//! Question is open, the choice the keyboard is on, and the user's answers
//! as far as they got. Plain data, no GPUI: each app keeps a [`Form`] of
//! its own Question type and turns the drafts into its own reply.
//!
//! Each Question lists the agent's options and then a free-text choice
//! ("Other"), a field the prompt adds itself. With more than one Question
//! the prompt steps through them and ends on a review of every answer
//! before it sends them.

/// Where the prompt is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// On one Question, by its index.
    Question(usize),
    /// On the review of every answer, before sending them.
    Review,
}

/// What Enter did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirmed {
    /// Nothing: the free-text choice has the keyboard in a Question that
    /// isn't multi-select, and nothing is typed in it.
    Stayed,
    /// Went on to the next Question or the review.
    Moved,
    /// The answers are ready to send.
    Send,
}

/// What the prompt needs to know of one Question.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// How many options the agent listed; the free-text choice comes after.
    pub options: usize,
    /// Whether several choices can be picked.
    pub multi_select: bool,
}

/// What a [`Draft`] answers, in the parts each app's reply carries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reply {
    /// The labels of the options picked, exactly as the agent wrote them.
    pub picked: Vec<String>,
    /// The free text, trimmed, when its choice is chosen and something is
    /// typed.
    pub other: Option<String>,
    /// The note, trimmed, when there is one.
    pub notes: Option<String>,
}

/// The user's answer to one Question so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    /// The options picked, by index, in the order the agent listed them.
    /// At most one when the Question isn't multi-select.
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
    #[must_use]
    pub fn picked(&self) -> &[usize] {
        &self.picked
    }

    /// Whether option `index` is picked.
    #[must_use]
    pub fn is_picked(&self, index: usize) -> bool {
        self.picked.contains(&index)
    }

    /// Whether the free-text choice is chosen with something typed in it.
    #[must_use]
    pub fn has_other(&self) -> bool {
        self.other_chosen && !self.other.trim().is_empty()
    }

    /// Whether the free-text choice is chosen, typed in or not.
    #[must_use]
    pub const fn is_other_chosen(&self) -> bool {
        self.other_chosen
    }

    /// What is typed under the free-text choice.
    #[must_use]
    pub fn other(&self) -> &str {
        &self.other
    }

    /// The note, as typed.
    #[must_use]
    pub fn notes(&self) -> &str {
        &self.notes
    }

    /// Whether the note's field is open: the user opened it or wrote one.
    #[must_use]
    pub fn is_note_open(&self) -> bool {
        self.note_open || !self.notes.trim().is_empty()
    }

    /// Whether the Question has an answer.
    #[must_use]
    pub fn is_answered(&self) -> bool {
        !self.picked.is_empty() || self.has_other()
    }

    /// The reply this draft makes; `label` names option `n` as the agent
    /// wrote it.
    #[must_use]
    pub fn answer(&self, label: impl Fn(usize) -> Option<String>) -> Reply {
        Reply {
            picked: self.picked.iter().filter_map(|&n| label(n)).collect(),
            other: if self.other_chosen {
                trimmed(&self.other)
            } else {
                None
            },
            notes: trimmed(&self.notes),
        }
    }

    /// Picks choice `choice` of a Question shaped `shape`: one that isn't
    /// multi-select swaps its answer for it, the free-text choice included;
    /// a multi-select one toggles it.
    fn pick(&mut self, choice: usize, shape: Shape) {
        match (choice == shape.options, shape.multi_select) {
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

    /// Where the keyboard goes when its Question opens: the first option
    /// picked, else the free-text choice when chosen, else the first option.
    fn first_choice(&self, shape: Shape) -> usize {
        self.picked
            .first()
            .copied()
            .unwrap_or(if self.other_chosen { shape.options } else { 0 })
    }
}

/// The prompt for one request's Questions, of the app's type `Q`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form<Q> {
    request: String,
    questions: Vec<Q>,
    shapes: Vec<Shape>,
    drafts: Vec<Draft>,
    step: Step,
    /// The choice the keyboard is on in the open Question: an option's
    /// index, or the number of options for the free-text choice.
    focus: usize,
}

impl<Q> Form<Q> {
    /// The prompt for `questions`, answered under `request`, on its first
    /// Question with nothing picked; `shape` says what each one offers.
    pub fn new(request: String, questions: Vec<Q>, shape: impl Fn(&Q) -> Shape) -> Self {
        let shapes = questions.iter().map(shape).collect();
        let drafts = vec![Draft::default(); questions.len()];
        Self {
            request,
            questions,
            shapes,
            drafts,
            step: Step::Question(0),
            focus: 0,
        }
    }

    /// What the answers go back under.
    #[must_use]
    pub fn request(&self) -> &str {
        &self.request
    }

    /// The Questions, in the agent's order.
    #[must_use]
    pub fn questions(&self) -> &[Q] {
        &self.questions
    }

    /// Where the prompt is.
    #[must_use]
    pub const fn step(&self) -> Step {
        self.step
    }

    /// The choice the keyboard is on in the open Question.
    #[must_use]
    pub const fn focus(&self) -> usize {
        self.focus
    }

    /// The answer to Question `index` so far.
    #[must_use]
    pub fn draft(&self, index: usize) -> Option<&Draft> {
        self.drafts.get(index)
    }

    /// Every Question with its answer so far, in the agent's order.
    pub fn answered(&self) -> impl Iterator<Item = (&Q, &Draft)> {
        self.questions.iter().zip(&self.drafts)
    }

    /// Whether the prompt ends on a review: it asks more than one Question.
    #[must_use]
    pub fn has_review(&self) -> bool {
        self.questions.len() > 1
    }

    /// The open Question, its index and its answer so far.
    #[must_use]
    pub fn current(&self) -> Option<(usize, &Q, &Draft)> {
        let Step::Question(index) = self.step else {
            return None;
        };
        Some((index, self.questions.get(index)?, self.drafts.get(index)?))
    }

    /// The open Question's index, shape and answer so far.
    fn open(&self) -> Option<(usize, Shape, &Draft)> {
        let Step::Question(index) = self.step else {
            return None;
        };
        Some((index, *self.shapes.get(index)?, self.drafts.get(index)?))
    }

    /// The index the free-text choice has in the open Question's choices.
    #[must_use]
    pub fn other_index(&self) -> Option<usize> {
        self.open().map(|(_, shape, _)| shape.options)
    }

    /// Whether the keyboard is on the free-text choice.
    #[must_use]
    pub fn is_on_other(&self) -> bool {
        self.other_index() == Some(self.focus)
    }

    /// Moves the keyboard `delta` choices down the open Question, staying
    /// inside its list.
    pub fn move_focus(&mut self, delta: isize) {
        if let Some(last) = self.other_index() {
            self.focus = self.focus.saturating_add_signed(delta).min(last);
        }
    }

    /// Puts the keyboard on choice `choice` without picking it.
    pub fn focus_on(&mut self, choice: usize) {
        if self.other_index().is_some_and(|last| choice <= last) {
            self.focus = choice;
        }
    }

    /// Picks choice `choice` of the open Question and puts the keyboard on
    /// it. A Question that isn't multi-select swaps its answer for it, the
    /// free-text choice included; a multi-select one toggles it.
    pub fn pick(&mut self, choice: usize) {
        let Some((index, shape, _)) = self.open() else {
            return;
        };
        if choice > shape.options {
            return;
        }
        self.focus = choice;
        if let Some(draft) = self.drafts.get_mut(index) {
            draft.pick(choice, shape);
        }
    }

    /// Picks the choice numbered `number` on screen, counting from one. In
    /// a Question that isn't multi-select an option picked that way also
    /// moves on to the next Question or the review, when there is one; the
    /// free-text choice waits for its text. On the review, opens Question
    /// `number`.
    pub fn press_number(&mut self, number: usize) {
        let Some(choice) = number.checked_sub(1) else {
            return;
        };
        match self.step {
            Step::Question(index) => {
                let moves_on = self.number_moves_on()
                    && self
                        .open()
                        .is_some_and(|(_, shape, _)| choice < shape.options);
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

    /// Whether a number picking an option of the open Question also moves
    /// on: it isn't multi-select, and another Question or the review comes
    /// after it.
    #[must_use]
    pub fn number_moves_on(&self) -> bool {
        self.open().is_some_and(|(index, shape, _)| {
            !shape.multi_select && (index + 1 < self.questions.len() || self.has_review())
        })
    }

    /// Where the prompt goes on to from Question `index`: the next
    /// Question, or the review after the last.
    fn next_step(&self, index: usize) -> Step {
        if index + 1 < self.questions.len() {
            Step::Question(index + 1)
        } else {
            Step::Review
        }
    }

    /// Space: picks the choice the keyboard is on.
    pub fn toggle_focused(&mut self) {
        self.pick(self.focus);
    }

    /// Takes what is typed under the free-text choice. Typing chooses it
    /// and puts the keyboard on it, which in a Question that isn't
    /// multi-select drops the option picked; clearing the field unchooses
    /// it.
    pub fn set_other(&mut self, text: &str) {
        let Some((index, shape, _)) = self.open() else {
            return;
        };
        let Some(draft) = self.drafts.get_mut(index) else {
            return;
        };
        if draft.other == text {
            return;
        }
        text.clone_into(&mut draft.other);
        let typed = !text.trim().is_empty();
        draft.other_chosen = typed;
        if typed && !shape.multi_select {
            draft.picked.clear();
        }
        if typed {
            self.focus = shape.options;
        }
    }

    /// Opens the open Question's note field.
    pub fn open_note(&mut self) {
        if let Some(draft) = self.open_draft() {
            draft.note_open = true;
        }
    }

    /// Takes the note typed for the open Question.
    pub fn set_notes(&mut self, text: &str) {
        if let Some(draft) = self.open_draft() {
            text.clone_into(&mut draft.notes);
        }
    }

    /// Enter. On a Question that isn't multi-select it picks the choice
    /// the keyboard is on, then goes on: to the next Question, to the
    /// review after the last, or, with one Question, straight to sending.
    /// On the review it sends.
    pub fn confirm(&mut self) -> Confirmed {
        let Some((index, shape, draft)) = self.open() else {
            return Confirmed::Send;
        };
        let on_other = self.focus == shape.options;
        if on_other && !shape.multi_select && draft.other.trim().is_empty() {
            return Confirmed::Stayed;
        }
        if !shape.multi_select && (!on_other || !draft.has_other()) {
            self.pick(self.focus);
        }
        if index + 1 < self.questions.len() || self.has_review() {
            self.go_to(self.next_step(index));
            Confirmed::Moved
        } else {
            Confirmed::Send
        }
    }

    /// Opens `step`, with the keyboard on the open Question's answer, or
    /// its first option when it has none.
    pub fn go_to(&mut self, step: Step) {
        let valid = match step {
            Step::Question(index) => index < self.questions.len(),
            Step::Review => self.has_review(),
        };
        if !valid {
            return;
        }
        self.step = step;
        self.focus = self
            .open()
            .map_or(0, |(_, shape, draft)| draft.first_choice(shape));
    }

    /// Steps `delta` places through the Questions and the review, stopping
    /// at either end.
    pub fn step_by(&mut self, delta: isize) {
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
    /// labels `label` gives the picked options and the free text, joined
    /// with ", ". `None` while it is unanswered.
    pub fn summary_with<'a>(
        &'a self,
        index: usize,
        label: impl Fn(&'a Q, usize) -> Option<&'a str>,
    ) -> Option<String> {
        let question = self.questions.get(index)?;
        let draft = self.drafts.get(index)?;
        let parts: Vec<&str> = draft
            .picked
            .iter()
            .filter_map(|&n| label(question, n))
            .chain(draft.has_other().then(|| draft.other.trim()))
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    fn open_draft(&mut self) -> Option<&mut Draft> {
        let Step::Question(index) = self.step else {
            return None;
        };
        self.drafts.get_mut(index)
    }
}

/// `text` trimmed, or `None` when nothing is left: how a reply carries
/// the free text and the note.
#[must_use]
pub fn trimmed(text: &str) -> Option<String> {
    Some(text.trim().to_owned()).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{Draft, Reply, Shape};

    #[test]
    fn a_reply_carries_the_labels_picked_and_the_text_and_note_trimmed() {
        let shape = Shape {
            options: 2,
            multi_select: true,
        };
        let mut draft = Draft::default();
        draft.pick(1, shape);
        draft.pick(2, shape);
        draft.other = "  mine \n".to_owned();
        draft.notes = " ".to_owned();
        let labels = ["A", "B"];
        let reply = draft.answer(|n| labels.get(n).map(|label| (*label).to_owned()));
        assert_eq!(
            reply,
            Reply {
                picked: vec!["B".to_owned()],
                other: Some("mine".to_owned()),
                notes: None,
            }
        );
    }

    #[test]
    fn text_typed_under_an_unchosen_free_text_choice_isnt_sent() {
        let draft = Draft {
            other: "left over".to_owned(),
            ..Draft::default()
        };
        assert_eq!(draft.answer(|_| None).other, None);
    }
}
