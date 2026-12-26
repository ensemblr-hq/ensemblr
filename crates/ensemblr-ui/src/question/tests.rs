//! The card in a window of its own, its `send` recording what it was given:
//! what each key does, what goes out and when.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    KeyUpEvent, Keystroke, ParentElement as _, Render, Styled as _, Task, TestAppContext,
    VisualTestContext, Window, div,
};
use tokio::sync::oneshot;

use super::form::Step;
use super::{Answer, Asked, Choice, Place, Question, QuestionCard, Reply, bind_keys};
use crate::focus::TabStops as _;

/// ⌘↵ on macOS, Ctrl+Enter elsewhere.
const SEND: &str = if cfg!(target_os = "macos") {
    "cmd-enter"
} else {
    "ctrl-enter"
};

/// What the card's `send` was given, and how it is answered.
#[derive(Default)]
struct Outbox {
    answers: RefCell<Vec<(String, Answer)>>,
    /// Holds each send open until the test answers it, when set.
    held: Cell<bool>,
    open: RefCell<Option<oneshot::Sender<bool>>>,
}

impl Outbox {
    /// Everything sent so far.
    fn sent(&self) -> Vec<Answer> {
        self.answers
            .borrow()
            .iter()
            .map(|(_, answer)| answer.clone())
            .collect()
    }

    /// Answers the send that is held open: whether it `arrived`.
    fn finish(&self, arrived: bool, cx: &mut VisualTestContext) {
        let open = self.open.borrow_mut().take().expect("a send is open");
        open.send(arrived).expect("the card still waits");
        cx.run_until_parked();
    }
}

/// The window's content: the card, inside a view that counts the Escapes the
/// card let through.
struct Host {
    card: Entity<QuestionCard>,
    escapes: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        let escapes = self.escapes.clone();
        div()
            .size_full()
            .tab_stops()
            .on_key_down(move |event, _, _| {
                if event.keystroke.key == "escape" {
                    escapes.set(escapes.get() + 1);
                }
            })
            .child(self.card.clone())
    }
}

/// A card under test and what surrounds it.
struct Shown {
    card: Entity<QuestionCard>,
    outbox: Rc<Outbox>,
    escapes: Rc<Cell<usize>>,
}

/// A card in `place` asking `questions` under "q", with the keyboard.
fn card(
    place: Place,
    questions: Vec<Question>,
    cx: &mut TestAppContext,
) -> (Shown, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        bind_keys(cx);
    });
    let outbox = Rc::new(Outbox::default());
    let escapes = Rc::new(Cell::new(0));
    let mut card = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let sent = outbox.clone();
        let view = cx.new(|cx| {
            QuestionCard::new(
                place,
                move |request, answer, cx| {
                    sent.answers.borrow_mut().push((request, answer));
                    if !sent.held.get() {
                        return Task::ready(true);
                    }
                    let (open, arrived) = oneshot::channel();
                    *sent.open.borrow_mut() = Some(open);
                    cx.spawn(async move |_| arrived.await.unwrap_or(false))
                },
                window,
                cx,
            )
        });
        card = Some(view.clone());
        let host = cx.new(|_| Host {
            card: view,
            escapes: escapes.clone(),
        });
        gpui_component::Root::new(host, window, cx)
    });
    let card = card.expect("the window built the card");
    cx.update(|window, cx| {
        card.update(cx, |card, cx| {
            card.follow(|_| Some("q"), |_| asked(questions), window, cx);
            window.focus(&card.focus, cx);
        });
    });
    draw(cx);
    (
        Shown {
            card,
            outbox,
            escapes,
        },
        cx,
    )
}

/// Wraps `questions` as a request from Claude.
fn asked(questions: Vec<Question>) -> Asked {
    Asked {
        agent: "Claude".into(),
        questions,
    }
}

/// Builds a question with `header`, selection mode and `labels`.
fn question(header: &str, multi_select: bool, labels: &[&str]) -> Question {
    Question {
        header: header.to_owned(),
        question: format!("Which {header}?"),
        multi_select,
        options: labels
            .iter()
            .map(|label| Choice {
                label: (*label).to_owned(),
                description: String::new(),
                preview: None,
            })
            .collect(),
    }
}

/// Returns the three-choice format question, including free text.
fn format() -> Question {
    question("Format", false, &["Summary", "Full report"])
}

/// Returns the tone question used as the second step.
fn tone() -> Question {
    question("Tone", false, &["Plain", "Warm"])
}

/// Returns a reply choosing `label`.
fn picked(label: &str) -> Reply {
    Reply {
        picked: vec![label.to_owned()],
        ..Reply::default()
    }
}

/// Returns a reply with free `text`.
fn other(text: &str) -> Reply {
    Reply {
        other: Some(text.to_owned()),
        ..Reply::default()
    }
}

/// Wraps `replies` as an answer.
fn replies(replies: &[Reply]) -> Answer {
    Answer::Replies(replies.to_vec())
}

/// Drains effects and draws the card in `cx`.
fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Sends held `key` into `cx` without releasing it.
fn held(key: &'static str, cx: &mut VisualTestContext) {
    cx.simulate_event(KeyDownEvent {
        keystroke: Keystroke::parse(key).expect("a keystroke"),
        is_held: true,
        prefer_character_input: false,
    });
}

/// Returns the step shown by `shown` in `cx`.
fn step(shown: &Shown, cx: &VisualTestContext) -> Option<Step> {
    shown
        .card
        .read_with(cx, |card, _| card.form.as_ref().map(super::Form::step))
}

/// Returns whether `shown` has armed decline in `cx`.
fn armed(shown: &Shown, cx: &VisualTestContext) -> bool {
    shown.card.read_with(cx, |card, _| card.armed.is_some())
}

/// Returns whether the card itself has the keyboard in `cx`.
fn on_card(shown: &Shown, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| shown.card.read(cx).focus.is_focused(window))
}

#[gpui::test]
fn numbers_and_enter_answer_a_lone_question(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);

    cx.simulate_keystrokes("2 enter");

    assert_eq!(shown.outbox.sent(), [replies(&[picked("Full report")])]);
}

#[gpui::test]
fn several_questions_step_to_a_review_before_sending(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format(), tone()], cx);

    cx.simulate_keystrokes("1 2");
    assert_eq!(step(&shown, cx), Some(Step::Review));
    assert_eq!(shown.outbox.sent(), []);

    cx.simulate_keystrokes("enter");
    assert_eq!(
        shown.outbox.sent(),
        [replies(&[picked("Summary"), picked("Warm")])]
    );
}

#[gpui::test]
fn a_multi_select_question_toggles_and_takes_free_text_too(cx: &mut TestAppContext) {
    let sections = question("Sections", true, &["Totals", "Charts", "Tax notes"]);
    let (shown, cx) = card(Place::Window, vec![sections], cx);

    cx.simulate_keystrokes("3 1 2 2 4");
    cx.simulate_input("Receipts");
    cx.simulate_keystrokes("enter");

    assert_eq!(
        shown.outbox.sent(),
        [replies(&[Reply {
            picked: vec!["Totals".to_owned(), "Tax notes".to_owned()],
            other: Some("Receipts".to_owned()),
            notes: None,
        }])]
    );
}

#[gpui::test]
fn free_text_replaces_the_pick_in_a_single_choice(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);

    cx.simulate_keystrokes("1 3 enter");
    assert_eq!(shown.outbox.sent(), [], "an empty field holds Enter");

    cx.simulate_input("mine");
    cx.simulate_keystrokes("enter");
    assert_eq!(shown.outbox.sent(), [replies(&[other("mine")])]);
}

#[gpui::test]
fn digits_typed_in_a_field_are_text(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);

    cx.simulate_keystrokes("3");
    cx.simulate_input("2 copies");
    cx.simulate_keystrokes("enter");

    assert_eq!(shown.outbox.sent(), [replies(&[other("2 copies")])]);
}

#[gpui::test]
fn a_note_goes_with_the_answer_trimmed(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);

    cx.simulate_keystrokes("1 n");
    cx.simulate_input("  short ");
    cx.simulate_keystrokes("enter");

    assert_eq!(
        shown.outbox.sent(),
        [replies(&[Reply {
            notes: Some("short".to_owned()),
            ..picked("Summary")
        }])]
    );
}

#[gpui::test]
fn command_enter_sends_as_it_stands_from_the_card(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format(), tone()], cx);

    cx.simulate_keystrokes(SEND);

    assert_eq!(
        shown.outbox.sent(),
        [replies(&[Reply::default(), Reply::default()])]
    );
}

#[gpui::test]
fn command_enter_sends_as_it_stands_from_a_field(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format(), tone()], cx);

    cx.simulate_keystrokes("3");
    cx.simulate_input("mine");
    cx.simulate_keystrokes(SEND);

    assert_eq!(
        shown.outbox.sent(),
        [replies(&[other("mine"), Reply::default()])]
    );
}

#[gpui::test]
fn held_keys_neither_send_nor_decline(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format(), tone()], cx);

    cx.simulate_keystrokes("3");
    cx.simulate_input("mine");
    held("enter", cx);
    held("shift-enter", cx);
    held(SEND, cx);
    assert_eq!(step(&shown, cx), Some(Step::Question(0)));
    assert!(!on_card(&shown, cx), "repeat keeps the field focused");
    assert_eq!(shown.outbox.sent(), []);
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(step(&shown, cx), Some(Step::Question(1)));
    assert!(on_card(&shown, cx), "Enter left the field");

    held("enter", cx);
    held(SEND, cx);
    held("escape", cx);

    assert_eq!(step(&shown, cx), Some(Step::Question(1)));
    assert!(!armed(&shown, cx));
    assert_eq!(shown.outbox.sent(), []);
    cx.simulate_keystrokes("n");
    cx.simulate_input("a note");
    held("enter", cx);
    held("shift-enter", cx);
    held(SEND, cx);
    assert_eq!(step(&shown, cx), Some(Step::Question(1)));
    assert!(!on_card(&shown, cx));
    assert_eq!(
        shown
            .card
            .read_with(cx, |card, cx| card.notes.read(cx).value()),
        "a note"
    );
    assert_eq!(shown.outbox.sent(), []);
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(step(&shown, cx), Some(Step::Review));
}

#[gpui::test]
fn escape_leaves_a_field_then_arms_then_declines(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);

    cx.simulate_keystrokes("3");
    assert!(!on_card(&shown, cx));
    cx.simulate_keystrokes("escape");
    assert!(on_card(&shown, cx));
    assert!(!armed(&shown, cx));

    cx.simulate_keystrokes("escape");
    assert!(armed(&shown, cx));
    cx.simulate_keystrokes("x");
    assert!(!armed(&shown, cx), "another key disarms");

    cx.simulate_keystrokes("escape");
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert!(!armed(&shown, cx), "time disarms");
    assert_eq!(shown.outbox.sent(), []);

    cx.simulate_keystrokes("escape escape");
    assert_eq!(shown.outbox.sent(), [Answer::Decline]);
}

#[gpui::test]
fn a_panel_leaves_escape_to_its_host(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Panel, vec![format()], cx);

    cx.simulate_keystrokes("escape escape");

    assert_eq!(shown.escapes.get(), 2);
    assert_eq!(shown.outbox.sent(), []);
}

#[gpui::test]
fn tab_steps_and_leaves_past_the_last_step(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format(), tone()], cx);

    cx.simulate_keystrokes("tab");
    assert_eq!(step(&shown, cx), Some(Step::Question(1)));
    cx.simulate_keystrokes("tab");
    assert_eq!(step(&shown, cx), Some(Step::Review));
    cx.simulate_keystrokes("shift-tab shift-tab");
    assert_eq!(step(&shown, cx), Some(Step::Question(0)));
    assert!(on_card(&shown, cx));

    cx.simulate_keystrokes("tab tab tab");
    assert_eq!(step(&shown, cx), Some(Step::Review));
    assert!(
        !on_card(&shown, cx),
        "past the last step the keyboard leaves"
    );
}

#[gpui::test]
fn enter_on_decline_declines(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);
    // Before the card in the tab order comes the button that goes on, and
    // before that one, Decline.
    cx.update(|window, cx| {
        window.focus_prev(cx);
        window.focus_prev(cx);
    });
    draw(cx);
    assert!(!on_card(&shown, cx));

    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").expect("a keystroke"),
    });
    cx.run_until_parked();

    assert_eq!(shown.outbox.sent(), [Answer::Decline]);
}

#[gpui::test]
fn one_answer_goes_out_at_a_time_and_a_failed_one_can_be_sent_again(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);
    shown.outbox.held.set(true);

    cx.simulate_keystrokes("2 enter");
    cx.simulate_keystrokes("enter 1 escape escape");
    assert_eq!(shown.outbox.sent(), [replies(&[picked("Full report")])]);

    shown.outbox.finish(false, cx);
    draw(cx);
    cx.simulate_keystrokes("enter");

    let answer = replies(&[picked("Full report")]);
    assert_eq!(shown.outbox.sent(), [answer.clone(), answer]);
}

#[gpui::test]
fn following_the_same_request_keeps_the_answers_and_another_drops_them(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format()], cx);
    cx.simulate_keystrokes("2");

    let came = cx.update(|window, cx| {
        shown.card.update(cx, |card, cx| {
            card.follow(
                |_| Some("q"),
                |_| unreachable!("the request on screen is not read again"),
                window,
                cx,
            )
        })
    });
    assert!(!came);
    cx.simulate_keystrokes("enter");
    assert_eq!(shown.outbox.sent(), [replies(&[picked("Full report")])]);

    let came = cx.update(|window, cx| {
        shown.card.update(cx, |card, cx| {
            card.follow(|_| Some("r"), |_| asked(vec![tone()]), window, cx)
        })
    });
    assert!(came);
    draw(cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(
        shown.outbox.sent().last(),
        Some(&replies(&[picked("Plain")]))
    );
}

#[gpui::test]
fn the_choice_the_keyboard_moves_to_scrolls_into_view(cx: &mut TestAppContext) {
    let long = question(
        "Format",
        false,
        &["Summary", "Full report", "Spreadsheet", "Plain text"],
    );
    let (shown, cx) = card(Place::Window, vec![long], cx);
    // Short enough that the card keeps only its least height, and its choices
    // scroll.
    cx.simulate_resize(gpui::size(gpui::px(800.), gpui::px(300.)));
    draw(cx);
    let offset =
        |cx: &VisualTestContext| shown.card.read_with(cx, |card, _| card.scroll.offset().y);
    assert_eq!(offset(cx), gpui::px(0.));

    cx.simulate_keystrokes("down down down");
    for _ in 0..3 {
        draw(cx);
    }

    assert!(offset(cx) < gpui::px(0.), "still at {:?}", offset(cx));
}

#[gpui::test]
fn a_recommended_label_is_sent_as_written(cx: &mut TestAppContext) {
    let pick = question("Format", false, &["Summary (Recommended)", "Full report"]);
    let (shown, cx) = card(Place::Window, vec![pick], cx);

    cx.simulate_keystrokes("1 enter");

    assert_eq!(
        shown.outbox.sent(),
        [replies(&[picked("Summary (Recommended)")])]
    );
}

/// Sends a mouse click with `count` to the current Next button in `cx`.
#[cfg(feature = "test-support")]
fn click_next(count: usize, cx: &mut VisualTestContext) {
    let position = crate::probe::bounds("question-next")
        .expect("Next is drawn")
        .center();
    cx.simulate_event(gpui::MouseDownEvent {
        position,
        modifiers: gpui::Modifiers::none(),
        button: gpui::MouseButton::Left,
        click_count: count,
        first_mouse: false,
    });
    cx.simulate_event(gpui::MouseUpEvent {
        position,
        modifiers: gpui::Modifiers::none(),
        button: gpui::MouseButton::Left,
        click_count: count,
    });
    draw(cx);
}

#[cfg(feature = "test-support")]
#[gpui::test]
fn a_double_click_on_next_leaves_the_next_question_unanswered(cx: &mut TestAppContext) {
    let (shown, cx) = card(Place::Window, vec![format(), tone()], cx);
    click_next(1, cx);
    click_next(2, cx);
    assert_eq!(step(&shown, cx), Some(Step::Question(1)));
    assert_eq!(shown.outbox.sent(), []);
}
