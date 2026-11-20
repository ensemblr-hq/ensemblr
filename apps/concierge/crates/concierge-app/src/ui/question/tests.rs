//! The card's keyboard: numbers, arrows and Space answer, "Other" takes
//! typing, Enter steps through to the review, and Esc leaves a field before
//! it declines.

use concierge_client::{Question, QuestionOption, QuestionPrompt, TaskInfo, TaskState, TaskStatus};
use concierge_core::{AccessLevel, ApprovalMode, TaskId};
use gpui::{
    AppContext as _, Entity, Focusable as _, KeyDownEvent, Keystroke, TestAppContext,
    VisualTestContext,
};
use tokio::runtime::Runtime;

use super::{Placement, QuestionCard};
use crate::model::question::{Answers as _, QuestionForm, Step};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::task::{TaskFeed, TaskModel};

const TASK: &str = "0190f0e2-6c1e-7b1a-9f00-000000000001";

fn question(header: &str, multi_select: bool, labels: &[&str]) -> Question {
    Question {
        question: format!("Which {header}?"),
        header: header.to_owned(),
        multi_select,
        options: labels
            .iter()
            .map(|label| QuestionOption {
                label: (*label).to_owned(),
                description: String::new(),
                preview: None,
                recommended: false,
            })
            .collect(),
    }
}

/// A card in a window of its own, for a Task asking `questions`, with no
/// daemon behind it.
fn card(
    questions: Vec<Question>,
    cx: &mut TestAppContext,
) -> (
    Entity<TaskModel>,
    Entity<QuestionCard>,
    &mut VisualTestContext,
    Runtime,
) {
    cx.update(gpui_component::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|_| AppState::new(io));
    let id = TASK.parse::<TaskId>().unwrap();
    let model = cx.new(|cx| TaskModel::new(id, app, cx));
    model.update(cx, |model, cx| {
        model.receive(
            TaskFeed::Attached {
                history: Vec::new(),
                state: Box::new(TaskState {
                    task: TaskInfo {
                        id,
                        title: None,
                        archived: false,
                        pinned: None,
                        project: None,
                        folders: Vec::new(),
                        read_only: Vec::new(),
                        access: AccessLevel::FullAccess,
                        grants: Vec::new(),
                        approval_mode: ApprovalMode::Ask,
                        model: None,
                        thinking_level: None,
                        harness: concierge_core::Harness::ClaudeCode,
                        harness_missing: false,
                        can_change_harness: false,
                        status: TaskStatus::AwaitingAnswer,
                        created: 0,
                        last_activity: 0,
                        place: 0,
                        places: Vec::new(),
                        account: concierge_core::AccountChoice::ThisMachineOnly,
                        can_change_account: false,
                        ensemblr_projects: Vec::new(),
                    },
                    last_entry: None,
                    partial: None,
                    prompts: Vec::new(),
                    questions: vec![QuestionPrompt {
                        request: "q1".to_owned(),
                        questions,
                    }],
                    options: concierge_client::ClaudeOptions::default(),
                    context_window: None,
                    subagents: Vec::new(),
                    held: Vec::new(),
                    waiting: Vec::new(),
                    sharing: concierge_client::Sharing::default(),
                    typing: Vec::new(),
                }),
            },
            cx,
        );
    });
    let mut card = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            QuestionCard::new(
                model.clone(),
                Placement::MainWindow,
                Box::new(|_, _| true),
                window,
                cx,
            )
        });
        card = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    cx.run_until_parked();
    (model, card.unwrap(), cx, runtime)
}

fn summary(model: &Entity<TaskModel>, index: usize, cx: &VisualTestContext) -> Option<String> {
    model.read_with(cx, |model, _| {
        model.question_form().and_then(|form| form.summary(index))
    })
}

fn step(model: &Entity<TaskModel>, cx: &VisualTestContext) -> Option<Step> {
    model.read_with(cx, |model, _| model.question_form().map(QuestionForm::step))
}

#[gpui::test]
fn the_keyboard_answers_each_question_then_reviews_them(cx: &mut TestAppContext) {
    let (model, _card, cx, _runtime) = card(
        vec![
            question("Format", false, &["Summary", "Full report"]),
            question("Sections", true, &["Totals", "Charts", "Tax notes"]),
        ],
        cx,
    );

    // A number picks a single choice and goes on.
    cx.simulate_keystrokes("2");
    assert_eq!(summary(&model, 0, cx).as_deref(), Some("Full report"));
    assert_eq!(step(&model, cx), Some(Step::Question(1)));

    cx.simulate_keystrokes("1 down down space 4");
    cx.simulate_input("Receipts");
    cx.simulate_keystrokes("enter");

    assert_eq!(
        summary(&model, 1, cx).as_deref(),
        Some("Totals, Tax notes, Receipts")
    );
    assert_eq!(step(&model, cx), Some(Step::Review));

    cx.simulate_keystrokes("left");
    assert_eq!(step(&model, cx), Some(Step::Question(1)));
}

#[gpui::test]
fn numbers_typed_under_other_are_text_not_choices(cx: &mut TestAppContext) {
    let (model, _card, cx, _runtime) = card(
        vec![question("Format", false, &["Summary", "Full report"])],
        cx,
    );

    cx.simulate_keystrokes("1 3");
    cx.simulate_input("2 copies");

    assert_eq!(summary(&model, 0, cx).as_deref(), Some("2 copies"));
}

#[gpui::test]
fn esc_leaves_the_field_then_asks_and_a_second_esc_declines(cx: &mut TestAppContext) {
    let (model, card, cx, _runtime) = card(
        vec![question("Format", false, &["Summary", "Full report"])],
        cx,
    );

    cx.simulate_keystrokes("3");
    let in_other = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            card.read(cx)
                .other
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        })
    };
    assert!(in_other(cx));

    let armed = |cx: &mut VisualTestContext| card.read_with(cx, |card, _| card.armed.is_some());
    let failed = |cx: &mut VisualTestContext| model.read_with(cx, |model, _| model.answer_failed());

    cx.simulate_keystrokes("escape");
    assert!(!in_other(cx));
    assert!(!armed(cx));

    cx.simulate_keystrokes("escape");
    assert!(armed(cx));
    assert!(!failed(cx));

    // The first Esc held down repeats: that is no second press.
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("escape").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert!(armed(cx));
    assert!(!failed(cx));

    // Any other key lets the decline go.
    cx.simulate_keystrokes("down escape");
    assert!(armed(cx));
    assert!(!failed(cx));

    // No daemon takes the refusal, so the card says it didn't go out.
    cx.simulate_keystrokes("escape");
    assert!(!armed(cx));
    assert!(failed(cx));
    model.read_with(cx, |model, _| assert!(model.question_form().is_some()));
}

#[gpui::test]
fn a_held_enter_opens_the_review_but_only_a_fresh_press_sends_it(cx: &mut TestAppContext) {
    let (model, _card, cx, _runtime) = card(
        vec![
            question("Format", false, &["Summary", "Full report"]),
            // Multiple choice, so a number toggles and only Enter goes on to
            // the review; a single choice's number would open it itself.
            question("Tone", true, &["Plain", "Warm"]),
        ],
        cx,
    );
    let failed = |cx: &mut VisualTestContext| model.read_with(cx, |model, _| model.answer_failed());

    cx.simulate_keystrokes("1 1 enter");
    assert_eq!(step(&model, cx), Some(Step::Review));

    // The Enter that opened the review, held down, repeats.
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    assert_eq!(step(&model, cx), Some(Step::Review));
    assert!(!failed(cx));

    // No daemon takes the answers, so the card says they didn't go out.
    cx.simulate_keystrokes("enter");
    assert!(failed(cx));
}

#[gpui::test]
fn the_choice_the_keyboard_moves_to_scrolls_into_view(cx: &mut TestAppContext) {
    let (_model, card, cx, _runtime) = card(
        vec![question(
            "Format",
            false,
            &["Summary", "Full report", "Spreadsheet", "Plain text"],
        )],
        cx,
    );
    // Short enough that the card keeps only its least height, and its
    // choices scroll.
    cx.simulate_resize(gpui::size(gpui::px(800.), gpui::px(300.)));
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    };
    draw(cx);
    let offset = |cx: &mut VisualTestContext| card.read_with(cx, |card, _| card.scroll.offset().y);
    assert_eq!(offset(cx), gpui::px(0.));

    cx.simulate_keystrokes("down down down");
    for _ in 0..3 {
        draw(cx);
    }

    assert!(offset(cx) < gpui::px(0.), "still at {:?}", offset(cx));
}
