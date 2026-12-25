//! The cards against timelines of fixed rows: requests are answered one at
//! a time, and Esc twice declines the Questions.

use ensemblr_client::QuestionAnswer;
use ensemblr_core::permission::ApprovalAnswer;
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

use super::{Answer, AttentionCard, approval};
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::ui::snapshots::chat::fixtures;

/// A card over `rows` waiting on `detail`, drawn in a window, offline.
fn card(
    (rows, detail): (
        Vec<crate::model::chat::timeline::Row>,
        ensemblr_client::SessionDetail,
    ),
    cx: &mut TestAppContext,
) -> (Entity<AttentionCard>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let app = cx.new(|_| AppState::offline());
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(fixtures::session(), rows, Vec::new(), Some(detail)));
    let (card, window) = cx.add_window_view(|_, cx| AttentionCard::new(app, timeline, cx));
    window.run_until_parked();
    (card, window)
}

#[gpui::test]
fn the_approval_card_answers_one_request_at_a_time(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::approvals(), cx);
    let shown = window.update(|_, cx| approval::shown(card.read(cx), cx));
    assert_eq!(shown, Some(("perm-5".to_owned(), 0, 2)));

    // An answer is on its way: nothing else goes out meanwhile.
    window.update(|_, cx| {
        card.update(cx, |card, cx| {
            card.answering = Some("perm-5".to_owned());
            approval::press(card, ApprovalAnswer::Deny, cx);
        });
    });
    window.update(|_, cx| {
        let card = card.read(cx);
        assert_eq!(card.sent().len(), 0);
        assert_eq!(card.answering(), Some("perm-5"));
    });
}

#[gpui::test]
fn an_approval_on_a_remote_session_is_answered_through_the_environment_that_holds_it(
    cx: &mut TestAppContext,
) {
    use crate::state::app::tests::{remote, remote_session};

    let remote = remote(cx);
    cx.update(gpui_component::init);
    let (rows, detail) = fixtures::approvals();
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(remote_session(), rows, Vec::new(), Some(detail)));
    let app = remote.app.clone();
    let (card, window) = cx.add_window_view(|_, cx| AttentionCard::new(app, timeline, cx));
    window.run_until_parked();

    window.update(|_, cx| {
        card.update(cx, |card, cx| {
            approval::press(card, ApprovalAnswer::Allow, cx);
        });
    });
    let started = std::time::Instant::now();
    while remote.other.requests("answer_approval").is_empty() {
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "the answer never reached the Environment that holds the Session"
        );
        window.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(
        remote.own.requests("answer_approval").is_empty(),
        "the own daemon knows no Session of another Environment"
    );
}

#[gpui::test]
fn an_answer_with_no_daemon_says_not_sent_and_leaves_the_card_open(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::approvals(), cx);
    window.update(|_, cx| {
        card.update(cx, |card, cx| {
            approval::press(card, ApprovalAnswer::Allow, cx);
        });
    });
    window.update(|_, cx| {
        let card = card.read(cx);
        assert_eq!(card.answering(), None, "the buttons aren't locked");
        assert!(card.failed, "the card says it wasn't sent");
        assert_eq!(
            card.sent(),
            [("perm-5".to_owned(), Answer::Approval(ApprovalAnswer::Allow))]
        );
    });
}

#[gpui::test]
fn escape_twice_declines_the_questions(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::questions(true), cx);
    window.update(|window, cx| {
        let focus = card.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    window.run_until_parked();

    window.simulate_keystrokes("escape");
    window.update(|_, cx| assert!(card.read(cx).sent().is_empty(), "one Esc declined"));

    window.simulate_keystrokes("escape");
    window.update(|_, cx| {
        assert_eq!(
            card.read(cx).sent(),
            [(
                "ask-4".to_owned(),
                Answer::Questions(QuestionAnswer::Decline)
            )]
        );
    });
}

#[gpui::test]
fn numbers_and_enter_answer_the_questions(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::questions(false), cx);
    window.update(|window, cx| {
        let focus = card.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    window.run_until_parked();

    window.simulate_keystrokes("2 enter");
    window.update(|_, cx| {
        let sent = card.read(cx).sent();
        let Some((request, Answer::Questions(QuestionAnswer::Replies { replies }))) = sent.first()
        else {
            panic!("no answer went out: {sent:?}");
        };
        assert_eq!(request, "ask-4");
        assert_eq!(replies[0].picked, ["Five narrow columns"]);
    });
}

#[gpui::test]
fn a_held_escape_or_enter_neither_declines_nor_sends(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::questions(false), cx);
    window.update(|window, cx| {
        let focus = card.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    window.run_until_parked();
    let held = |key| gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse(key).unwrap(),
        is_held: true,
        prefer_character_input: false,
    };

    window.simulate_keystrokes("escape");
    window.simulate_event(held("escape"));
    window.update(|_, cx| assert!(card.read(cx).sent().is_empty(), "a held Esc declined"));

    window.simulate_keystrokes("2");
    window.simulate_event(held("enter"));
    window.update(|_, cx| assert!(card.read(cx).sent().is_empty(), "a held Enter sent"));

    window.simulate_keystrokes("enter");
    window.update(|_, cx| assert_eq!(card.read(cx).sent().len(), 1));
}

/// [`card`] under the window's root, which binds Tab, and the window
/// active.
fn rooted(
    shown: (
        Vec<crate::model::chat::timeline::Row>,
        ensemblr_client::SessionDetail,
    ),
    cx: &mut TestAppContext,
) -> (Entity<AttentionCard>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let app = cx.new(|_| AppState::offline());
    let (rows, detail) = shown;
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(fixtures::session(), rows, Vec::new(), Some(detail)));
    let mut made = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let card = cx.new(|cx| AttentionCard::new(app, timeline, cx));
        made = Some(card.clone());
        gpui::base::Root::new(card, window, cx)
    });
    window.update(|window, _| window.activate_window());
    window.run_until_parked();
    (made.expect("the window built its card"), window)
}

fn drawn(window: &mut VisualTestContext) {
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

#[gpui::test]
fn tab_goes_from_the_approval_card_to_an_answer_which_wears_the_ring(cx: &mut TestAppContext) {
    let (card, window) = rooted(fixtures::approvals(), cx);
    // The card holds the keyboard, as it does once it appears.
    window.update(|window, cx| card.read(cx).focus_handle(cx).focus(window, cx));
    window.simulate_keystrokes("tab");
    drawn(window);
    let (on_card, within) = window.update(|window, cx| {
        let focus = card.read(cx).focus_handle(cx);
        (focus.is_focused(window), focus.contains_focused(window, cx))
    });
    assert!(
        !on_card && within,
        "Tab goes on to an answer inside the card"
    );
    assert!(
        window.debug_bounds(ensemblr_ui::focus::RING).is_none(),
        "the card wears no ring of its own: the answer does"
    );
}

#[gpui::test]
fn tab_leaves_a_card_with_one_question(cx: &mut TestAppContext) {
    let (card, window) = rooted(fixtures::questions(false), cx);
    window.update(|window, cx| {
        let focus = card.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    drawn(window);
    window.simulate_keystrokes("tab");
    drawn(window);
    let on_card = window.update(|window, cx| card.read(cx).focus_handle(cx).is_focused(window));
    assert!(!on_card, "Tab moved the keyboard on, past the card");
}
