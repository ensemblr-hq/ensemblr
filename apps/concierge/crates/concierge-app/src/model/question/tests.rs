use concierge_client::{Question, QuestionAnswer, QuestionOption, QuestionPrompt, QuestionReply};

use super::{Answers as _, Confirmed, PreviewStyle, QuestionForm, Step, unwrapped};

fn option(label: &str) -> QuestionOption {
    QuestionOption {
        label: label.to_owned(),
        description: String::new(),
        preview: None,
        recommended: label.ends_with("(Recommended)"),
    }
}

fn question(header: &str, multi_select: bool, labels: &[&str]) -> Question {
    Question {
        question: format!("Which {header}?"),
        header: header.to_owned(),
        multi_select,
        options: labels.iter().map(|label| option(label)).collect(),
    }
}

fn form(questions: Vec<Question>) -> QuestionForm {
    super::form(QuestionPrompt {
        request: "q1".to_owned(),
        questions,
    })
}

fn format() -> Question {
    question(
        "Format",
        false,
        &["Summary (Recommended)", "Full report", "Spreadsheet"],
    )
}

fn sections() -> Question {
    question("Sections", true, &["Totals", "Charts", "Tax notes"])
}

fn replies(form: &QuestionForm) -> Vec<QuestionReply> {
    match form.answer() {
        QuestionAnswer::Answered { replies } => replies,
        QuestionAnswer::Declined => Vec::new(),
    }
}

#[test]
fn a_number_picks_its_option_and_enter_sends_a_lone_question() {
    let mut form = form(vec![format()]);

    form.press_number(2);
    assert_eq!(form.focus(), 1);

    assert_eq!(form.confirm(), Confirmed::Send);
    assert_eq!(
        replies(&form),
        [QuestionReply {
            picked: vec!["Full report".to_owned()],
            ..QuestionReply::default()
        }]
    );
}

#[test]
fn enter_picks_the_option_the_keyboard_is_on_in_a_single_choice() {
    let mut form = form(vec![format()]);
    form.press_number(1);

    form.move_focus(1);
    form.move_focus(1);
    assert_eq!(form.confirm(), Confirmed::Send);

    assert_eq!(replies(&form)[0].picked, ["Spreadsheet"]);
}

#[test]
fn the_keyboard_stays_inside_the_list_with_other_last() {
    let mut form = form(vec![format()]);

    form.move_focus(-1);
    assert_eq!(form.focus(), 0);
    form.move_focus(10);
    assert_eq!(form.focus(), 3);
    assert!(form.is_on_other());
}

#[test]
fn space_toggles_options_in_a_multi_select_question() {
    let mut form = form(vec![sections()]);

    form.toggle_focused();
    form.move_focus(2);
    form.toggle_focused();
    form.press_number(2);
    form.press_number(1);

    assert_eq!(form.summary(0).as_deref(), Some("Charts, Tax notes"));
    assert_eq!(replies(&form)[0].picked, ["Charts", "Tax notes"]);
}

#[test]
fn other_takes_the_place_of_the_pick_in_a_single_choice() {
    let mut form = form(vec![format()]);
    form.press_number(1);

    form.press_number(4);
    form.set_other("  Both, in one file ");

    assert_eq!(
        replies(&form),
        [QuestionReply {
            other: Some("Both, in one file".to_owned()),
            ..QuestionReply::default()
        }]
    );
    // Picking an option again drops Other, though its text stays typed.
    form.press_number(1);
    assert_eq!(replies(&form)[0].picked, ["Summary (Recommended)"]);
    assert_eq!(replies(&form)[0].other, None);
    assert_eq!(form.draft(0).unwrap().other(), "  Both, in one file ");
}

#[test]
fn other_joins_the_picks_in_a_multi_select_question() {
    let mut form = form(vec![sections()]);
    form.press_number(1);
    form.press_number(2);

    form.focus_on(3);
    form.set_other("Receipts");

    assert_eq!(form.summary(0).as_deref(), Some("Totals, Charts, Receipts"));
    assert_eq!(
        replies(&form),
        [QuestionReply {
            picked: vec!["Totals".to_owned(), "Charts".to_owned()],
            other: Some("Receipts".to_owned()),
            notes: None,
        }]
    );
}

#[test]
fn enter_on_an_empty_other_waits_for_text_in_a_single_choice() {
    let mut form = form(vec![format()]);
    form.press_number(4);

    assert_eq!(form.confirm(), Confirmed::Stayed);
    form.set_other("Plain text");
    assert_eq!(form.confirm(), Confirmed::Send);
    assert_eq!(replies(&form)[0].other.as_deref(), Some("Plain text"));
}

#[test]
fn several_questions_step_through_to_a_review_before_sending() {
    let mut form = form(vec![format(), sections()]);
    assert!(form.has_review());

    form.press_number(1);
    assert_eq!(form.step(), Step::Question(1));
    assert_eq!(form.confirm(), Confirmed::Moved);
    assert_eq!(form.step(), Step::Review);

    // The second was left unanswered, and says so on the review.
    assert_eq!(form.summary(0).as_deref(), Some("Summary"));
    assert_eq!(form.summary(1), None);
    assert_eq!(form.confirm(), Confirmed::Send);
    assert_eq!(
        replies(&form),
        [
            QuestionReply {
                picked: vec!["Summary (Recommended)".to_owned()],
                ..QuestionReply::default()
            },
            QuestionReply::default(),
        ]
    );
}

#[test]
fn arrows_and_the_review_reopen_a_question_with_its_answer_in_focus() {
    let mut form = form(vec![format(), sections()]);
    form.press_number(3);
    assert_eq!(form.step(), Step::Question(1));
    form.step_by(1);
    assert_eq!(form.step(), Step::Review);
    form.step_by(1);
    assert_eq!(form.step(), Step::Review);

    form.press_number(1);
    assert_eq!(form.step(), Step::Question(0));
    assert_eq!(form.focus(), 2);
    form.step_by(-5);
    assert_eq!(form.step(), Step::Question(0));
}

#[test]
fn a_lone_question_has_no_review() {
    let mut form = form(vec![format()]);

    form.go_to(Step::Review);
    form.step_by(1);

    assert_eq!(form.step(), Step::Question(0));
}

#[test]
fn a_note_goes_with_the_answer_trimmed() {
    let mut form = form(vec![format()]);
    form.press_number(1);
    assert!(!form.draft(0).unwrap().is_note_open());

    form.open_note();
    form.set_notes(" Keep it to a page ");

    assert!(form.draft(0).unwrap().is_note_open());
    assert_eq!(
        replies(&form)[0].notes.as_deref(),
        Some("Keep it to a page")
    );
}

#[test]
fn drawn_previews_are_monospace_and_the_rest_markdown() {
    assert_eq!(
        PreviewStyle::of("┌──────┐\n│ Logo │\n└──────┘"),
        PreviewStyle::Monospace
    );
    assert_eq!(
        PreviewStyle::of("+------+\n| Logo |\n+------+"),
        PreviewStyle::Monospace
    );
    assert_eq!(
        PreviewStyle::of("Name      Total\nACME      1,240"),
        PreviewStyle::Monospace
    );
    assert_eq!(
        PreviewStyle::of("```rust\nfn main() {}\n```"),
        PreviewStyle::Code
    );
    assert_eq!(
        PreviewStyle::of("Before:\n```\nold\n```\nAfter:\n```\nnew\n```"),
        PreviewStyle::Markdown
    );
    assert_eq!(
        PreviewStyle::of("**Bold** summary with\n- a list"),
        PreviewStyle::Markdown
    );
}

#[test]
fn a_padded_markdown_table_is_markdown_not_a_drawing() {
    let table = "| Vendor    | Amount    |\n| --------- | --------: |\n| Linear    |    €96.00 |";
    assert_eq!(PreviewStyle::of(table), PreviewStyle::Markdown);
}

#[test]
fn markdown_fenced_as_markdown_comes_out_of_its_fence() {
    let fenced = "```markdown\n# March 2026\n\n**Total: €1,419.12**\n```";
    assert_eq!(unwrapped(fenced), "# March 2026\n\n**Total: €1,419.12**");
    assert_eq!(PreviewStyle::of(fenced), PreviewStyle::Markdown);

    // Other code stays in its fence, on its panel.
    let code = "```csv\nvendor,amount\n```";
    assert_eq!(unwrapped(code), code);
    assert_eq!(PreviewStyle::of(code), PreviewStyle::Code);
}

#[test]
fn a_number_picks_and_moves_on_in_a_single_choice_with_more_to_come() {
    let mut form = form(vec![format(), sections(), format()]);
    assert!(form.number_moves_on());

    form.press_number(2);
    assert_eq!(form.step(), Step::Question(1));
    assert_eq!(form.summary(0).as_deref(), Some("Full report"));

    // Multi-select toggles and stays.
    assert!(!form.number_moves_on());
    form.press_number(1);
    assert_eq!(form.step(), Step::Question(1));

    // The last single choice goes on to the review.
    form.go_to(Step::Question(2));
    form.press_number(1);
    assert_eq!(form.step(), Step::Review);
}

#[test]
fn the_number_for_other_waits_for_its_text() {
    let mut form = form(vec![format(), sections()]);

    form.press_number(4);

    assert_eq!(form.step(), Step::Question(0));
    assert!(form.is_on_other());
}

#[test]
fn a_lone_question_picked_by_number_waits_for_enter() {
    let mut form = form(vec![format()]);

    form.press_number(2);

    assert!(!form.number_moves_on());
    assert_eq!(form.step(), Step::Question(0));
}

#[test]
fn typing_under_other_puts_the_keyboard_on_it_so_enter_keeps_it() {
    let mut form = form(vec![format()]);
    assert_eq!(form.focus(), 0);

    form.set_other("Both");
    assert!(form.is_on_other());
    assert_eq!(form.confirm(), Confirmed::Send);

    assert_eq!(
        replies(&form),
        [QuestionReply {
            other: Some("Both".to_owned()),
            ..QuestionReply::default()
        }]
    );
}
