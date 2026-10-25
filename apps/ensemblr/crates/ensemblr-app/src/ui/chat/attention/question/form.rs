//! The Questions as the card shows them (Concierge's `model/question.rs`,
//! same owner, ADR 0102): which Question is open, the choice the keyboard is
//! on, and the user's answers as far as they got. Plain data, no GPUI.
//!
//! Each Question lists the agent's options and then "Something else…", a
//! text field the card adds itself. With more than one Question the card
//! steps through them and ends on a review of every answer before it sends
//! them.

use ensemblr_client::{PendingQuestion, QuestionAnswer, QuestionReply};
use ensemblr_core::timeline::QuestionItem;

/// Where the card is.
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
    /// Nothing: "Something else" has the keyboard in a Question that isn't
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
    /// The options picked, by index, in the order the agent listed them.
    /// At most one when the Question isn't multi-select.
    picked: Vec<usize>,
    /// What is typed under "Something else".
    other: String,
    /// Whether "Something else" is chosen. Counts only with text in it.
    other_chosen: bool,
    /// The note the user adds to the answer.
    notes: String,
    /// Whether the note's field is open.
    note_open: bool,
}

impl Draft {
    /// Whether option `index` is picked.
    pub(crate) fn is_picked(&self, index: usize) -> bool {
        self.picked.contains(&index)
    }

    /// Whether "Something else" is chosen with something typed in it.
    pub(crate) fn has_other(&self) -> bool {
        self.other_chosen && !self.other.trim().is_empty()
    }

    /// Whether "Something else" is chosen, typed in or not.
    pub(crate) const fn is_other_chosen(&self) -> bool {
        self.other_chosen
    }

    /// What is typed under "Something else".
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

/// The card's state for one [`PendingQuestion`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct QuestionForm {
    request: String,
    questions: Vec<QuestionItem>,
    drafts: Vec<Draft>,
    step: Step,
    /// The choice the keyboard is on in the open Question: an option's
    /// index, or the number of options for "Something else".
    focus: usize,
}

impl QuestionForm {
    /// The card for `pending`, on its first Question with nothing picked.
    pub(crate) fn new(pending: &PendingQuestion) -> Self {
        Self {
            request: pending.request.clone(),
            questions: pending.questions.clone(),
            drafts: vec![Draft::default(); pending.questions.len()],
            step: Step::Question(0),
            focus: 0,
        }
    }

    /// What the answers go back under.
    pub(crate) fn request(&self) -> &str {
        &self.request
    }

    pub(crate) fn questions(&self) -> &[QuestionItem] {
        &self.questions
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

    /// Whether the card ends on a review: it asks more than one Question.
    pub(crate) fn has_review(&self) -> bool {
        self.questions.len() > 1
    }

    /// The open Question, its index and its answer so far.
    pub(crate) fn current(&self) -> Option<(usize, &QuestionItem, &Draft)> {
        let Step::Question(index) = self.step else {
            return None;
        };
        Some((index, self.questions.get(index)?, self.drafts.get(index)?))
    }

    /// The index "Something else" has in the open Question's choices.
    pub(crate) fn other_index(&self) -> Option<usize> {
        self.current()
            .map(|(_, question, _)| question.options.len())
    }

    /// Whether the keyboard is on "Something else".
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
    /// "Something else" included; a multi-select one toggles it.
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

    /// Picks the choice numbered `number` on screen, from one. In a
    /// Question that isn't multi-select an option picked that way also moves
    /// on, when something comes after; "Something else" waits for its text.
    /// On the review, opens Question `number`.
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
                if choice < self.questions.len() {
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
            !question.multi_select && (index + 1 < self.questions.len() || self.has_review())
        })
    }

    /// Where the card goes on to from Question `index`.
    fn next_step(&self, index: usize) -> Step {
        if index + 1 < self.questions.len() {
            Step::Question(index + 1)
        } else {
            Step::Review
        }
    }

    /// Space: picks the choice the keyboard is on.
    pub(crate) fn toggle_focused(&mut self) {
        self.pick(self.focus);
    }

    /// Takes what is typed under "Something else". Typing chooses it and
    /// puts the keyboard on it, which in a Question that isn't multi-select
    /// drops the option picked; clearing the field unchooses it.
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

    /// Enter. On a Question that isn't multi-select it picks the choice the
    /// keyboard is on, then goes on: to the next Question, to the review
    /// after the last, or, with one Question, straight to sending. On the
    /// review it sends.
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
        if index + 1 < self.questions.len() || self.has_review() {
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
            Step::Question(index) => index < self.questions.len(),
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
    /// picked options' labels and the text under "Something else", joined
    /// with ", ". `None` while it is unanswered.
    pub(crate) fn summary(&self, index: usize) -> Option<String> {
        let question = self.questions.get(index)?;
        let draft = self.drafts.get(index)?;
        let parts: Vec<&str> = draft
            .picked
            .iter()
            .filter_map(|&n| question.options.get(n).map(|option| option.label.as_str()))
            .chain(draft.has_other().then(|| draft.other.trim()))
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    }

    /// The answer to send: one reply per Question, in the agent's order.
    pub(crate) fn answer(&self) -> QuestionAnswer {
        let replies = self
            .questions
            .iter()
            .zip(&self.drafts)
            .map(|(question, draft)| reply(question, draft))
            .collect();
        QuestionAnswer::Replies { replies }
    }

    fn open_draft(&mut self) -> Option<&mut Draft> {
        let Step::Question(index) = self.step else {
            return None;
        };
        self.drafts.get_mut(index)
    }
}

/// The reply `draft` makes to `question`: the labels exactly as the agent
/// wrote them, and the text and note without the spaces around them.
fn reply(question: &QuestionItem, draft: &Draft) -> QuestionReply {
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

#[cfg(test)]
mod tests {
    use ensemblr_client::{PendingQuestion, QuestionAnswer, QuestionReply};
    use ensemblr_core::timeline::{QuestionChoice, QuestionItem};

    use super::{Confirmed, QuestionForm, Step};

    fn question(header: &str, multi_select: bool, labels: &[&str]) -> QuestionItem {
        QuestionItem {
            question: format!("Which {header}?"),
            header: header.to_owned(),
            multi_select,
            options: labels
                .iter()
                .map(|label| QuestionChoice {
                    label: (*label).to_owned(),
                    description: String::new(),
                })
                .collect(),
        }
    }

    fn form(questions: Vec<QuestionItem>) -> QuestionForm {
        QuestionForm::new(&PendingQuestion {
            request: "q1".to_owned(),
            questions,
            parent_call: None,
        })
    }

    fn layout() -> QuestionItem {
        question("Layout", false, &["Columns", "Rows", "Grid"])
    }

    fn collapse() -> QuestionItem {
        question("Collapse", true, &["Canceled", "Done", "Backlog"])
    }

    fn replies(form: &QuestionForm) -> Vec<QuestionReply> {
        match form.answer() {
            QuestionAnswer::Replies { replies } => replies,
            QuestionAnswer::Decline => Vec::new(),
        }
    }

    #[test]
    fn a_number_picks_its_option_and_enter_sends_a_lone_question() {
        let mut form = form(vec![layout()]);
        form.press_number(2);
        assert_eq!(form.focus(), 1);
        assert_eq!(form.confirm(), Confirmed::Send);
        assert_eq!(replies(&form)[0].picked, ["Rows"]);
    }

    #[test]
    fn the_keyboard_stays_inside_the_list_with_something_else_last() {
        let mut form = form(vec![layout()]);
        form.move_focus(-1);
        assert_eq!(form.focus(), 0);
        form.move_focus(10);
        assert_eq!(form.focus(), 3);
        assert!(form.is_on_other());
    }

    #[test]
    fn space_and_numbers_toggle_in_a_multi_select_question() {
        let mut form = form(vec![collapse()]);
        form.toggle_focused();
        form.move_focus(2);
        form.toggle_focused();
        form.press_number(2);
        form.press_number(1);
        assert_eq!(form.summary(0).as_deref(), Some("Done, Backlog"));
    }

    #[test]
    fn something_else_takes_the_place_of_the_pick_in_a_single_choice() {
        let mut form = form(vec![layout()]);
        form.press_number(1);
        form.press_number(4);
        form.set_other("  Both ");
        assert_eq!(
            replies(&form),
            [QuestionReply {
                other: Some("Both".to_owned()),
                ..QuestionReply::default()
            }]
        );
        assert_eq!(form.confirm(), Confirmed::Send);
    }

    #[test]
    fn enter_on_an_empty_something_else_waits_for_text() {
        let mut form = form(vec![layout()]);
        form.press_number(4);
        assert_eq!(form.confirm(), Confirmed::Stayed);
    }

    #[test]
    fn several_questions_step_through_to_a_review_before_sending() {
        let mut form = form(vec![layout(), collapse()]);
        assert!(form.has_review());
        form.press_number(1);
        assert_eq!(form.step(), Step::Question(1));
        assert_eq!(form.confirm(), Confirmed::Moved);
        assert_eq!(form.step(), Step::Review);
        assert_eq!(form.summary(1), None);
        assert_eq!(form.confirm(), Confirmed::Send);
        assert_eq!(replies(&form).len(), 2);
        form.step_by(-5);
        assert_eq!(form.step(), Step::Question(0));
        assert_eq!(form.focus(), 0);
    }

    #[test]
    fn a_note_goes_with_the_answer_trimmed() {
        let mut form = form(vec![layout()]);
        form.press_number(1);
        form.open_note();
        form.set_notes(" Keep In review open ");
        assert!(form.draft(0).unwrap().is_note_open());
        assert_eq!(
            replies(&form)[0].notes.as_deref(),
            Some("Keep In review open")
        );
    }
}
