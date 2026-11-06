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
pub(crate) use ensemblr_ui::question::{Confirmed, Draft, Step};
use ensemblr_ui::question::{Form, Shape, trimmed};

/// The card's prompt for one [`PendingQuestion`]: `ensemblr_ui::question`'s
/// form, which Concierge's Question prompt steps through too.
pub(crate) type QuestionForm = Form<QuestionItem>;

/// The prompt for `pending`, on its first Question with nothing picked.
pub(crate) fn form(pending: &PendingQuestion) -> QuestionForm {
    Form::new(
        pending.request.clone(),
        pending.questions.clone(),
        |question| Shape {
            options: question.options.len(),
            multi_select: question.multi_select,
        },
    )
}

/// Whether the form has a step `delta` away from the one it is on: ⇥
/// steps there, else it leaves the card.
pub(crate) fn steps(form: &QuestionForm, delta: isize) -> bool {
    let count = form.questions().len() + usize::from(form.has_review());
    let at = form
        .current()
        .map_or(count.saturating_sub(1), |(index, _, _)| index);
    at.checked_add_signed(delta)
        .is_some_and(|next| next < count)
}

/// What a [`QuestionForm`] shows on its review and sends back.
pub(crate) trait Answers {
    /// What Question `index` is answered with, as the review shows it: the
    /// picked options' labels and the text under "Something else", joined
    /// with ", ". `None` while it is unanswered.
    fn summary(&self, index: usize) -> Option<String>;

    /// The answer to send: one reply per Question, in the agent's order.
    fn answer(&self) -> QuestionAnswer;
}

impl Answers for QuestionForm {
    fn summary(&self, index: usize) -> Option<String> {
        self.summary_with(index, |question, n| {
            question.options.get(n).map(|option| option.label.as_str())
        })
    }

    fn answer(&self) -> QuestionAnswer {
        let replies = self
            .answered()
            .map(|(question, draft)| reply(question, draft))
            .collect();
        QuestionAnswer::Replies { replies }
    }
}

/// The reply `draft` makes to `question`: the labels exactly as the agent
/// wrote them, and the text and note without the spaces around them.
fn reply(question: &QuestionItem, draft: &Draft) -> QuestionReply {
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

#[cfg(test)]
mod tests {
    use ensemblr_client::{PendingQuestion, QuestionAnswer, QuestionReply};
    use ensemblr_core::timeline::{QuestionChoice, QuestionItem};

    use super::{Answers as _, Confirmed, QuestionForm, Step};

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
        super::form(&PendingQuestion {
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
    fn tab_steps_only_while_there_is_a_step_to_go_to() {
        let lone = form(vec![layout()]);
        assert!(!super::steps(&lone, 1), "one Question: Tab leaves the card");
        assert!(!super::steps(&lone, -1));
        let two = form(vec![layout(), collapse()]);
        assert!(super::steps(&two, 1), "on to the second Question");
        assert!(!super::steps(&two, -1), "Shift+Tab on the first leaves");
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
