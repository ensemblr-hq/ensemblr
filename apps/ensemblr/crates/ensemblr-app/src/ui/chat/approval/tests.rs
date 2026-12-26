//! The approval card against timelines of fixed rows: requests are answered
//! one at a time, and only by its buttons.

use ensemblr_core::permission::ApprovalAnswer;
use ensemblr_ui::test_support::draw as drawn;
use gpui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

use super::ApprovalCard;
use crate::model::chat::{Slot, slot};
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::fake_daemon::wait_until;
use crate::ui::snapshots::chat::fixtures;

/// A card over `rows` waiting on `detail`, drawn in a window, offline.
fn card(
    (rows, detail): (
        Vec<crate::model::chat::timeline::Row>,
        ensemblr_client::SessionDetail,
    ),
    cx: &mut TestAppContext,
) -> (Entity<ApprovalCard>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let app = cx.new(|_| AppState::offline());
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(fixtures::session(), rows, Vec::new(), Some(detail)));
    let (card, window) = cx.add_window_view(|_, cx| ApprovalCard::new(app, timeline, cx));
    window.run_until_parked();
    (card, window)
}

/// Presses `answer`'s button on the request shown.
fn press(
    card: &mut ApprovalCard,
    answer: ApprovalAnswer,
    cx: &mut gpui::Context<'_, ApprovalCard>,
) {
    if let Some(request) = card.waiting.first().cloned() {
        card.answer(request, answer, cx);
    }
}

/// The request shown, which of how many.
fn shown(card: &ApprovalCard, cx: &gpui::App) -> Option<(String, usize, usize)> {
    let detail = card.timeline.read(cx).detail()?;
    match slot(detail) {
        Slot::Approval { index, of } => detail
            .approvals
            .get(index)
            .map(|request| (request.request.clone(), index, of)),
        Slot::Composer | Slot::Question => None,
    }
}

#[gpui::test]
fn the_approval_card_answers_one_request_at_a_time(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::approvals(), cx);
    let shown = window.update(|_, cx| shown(card.read(cx), cx));
    assert_eq!(shown, Some(("perm-5".to_owned(), 0, 2)));

    // An answer is on its way: nothing else goes out meanwhile.
    window.update(|_, cx| {
        card.update(cx, |card, cx| {
            card.answering = Some("perm-5".to_owned());
            press(card, ApprovalAnswer::Deny, cx);
        });
    });
    window.update(|_, cx| {
        let card = card.read(cx);
        assert_eq!(card.sent.len(), 0);
        assert_eq!(card.answering.as_deref(), Some("perm-5"));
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
    let (card, window) = cx.add_window_view(|_, cx| ApprovalCard::new(app, timeline, cx));
    window.run_until_parked();

    window.update(|_, cx| {
        card.update(cx, |card, cx| {
            press(card, ApprovalAnswer::Allow, cx);
        });
    });
    wait_until(window, |_| {
        !remote.other.requests("answer_approval").is_empty()
    });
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
            press(card, ApprovalAnswer::Allow, cx);
        });
    });
    window.update(|_, cx| {
        let card = card.read(cx);
        assert_eq!(card.answering.as_deref(), None, "the buttons aren't locked");
        assert!(card.unsent("perm-5"), "the card says it wasn't sent");
        assert_eq!(card.sent, [("perm-5".to_owned(), ApprovalAnswer::Allow)]);
    });
}

#[gpui::test]
fn a_request_resolved_elsewhere_takes_its_not_sent_note_with_it(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::approvals(), cx);
    window.update(|_, cx| {
        card.update(cx, |card, cx| press(card, ApprovalAnswer::Allow, cx));
    });
    let timeline = card.read_with(window, |card, _| card.timeline.clone());
    timeline.update(window, |timeline, cx| {
        let mut detail = timeline.detail().expect("detail").clone();
        detail.approvals.remove(0);
        timeline.set_detail(detail, cx);
    });
    window.run_until_parked();

    window.update(|_, cx| {
        let next = shown(card.read(cx), cx).expect("the next request").0;
        assert!(
            !card.read(cx).unsent(&next),
            "no answer of this one was sent"
        );
    });
}

/// [`card`] under the window's root, which binds Tab, and the window
/// active.
fn rooted(
    shown: (
        Vec<crate::model::chat::timeline::Row>,
        ensemblr_client::SessionDetail,
    ),
    cx: &mut TestAppContext,
) -> (Entity<ApprovalCard>, &mut VisualTestContext) {
    cx.update(gpui_component::init);
    let app = cx.new(|_| AppState::offline());
    let (rows, detail) = shown;
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(fixtures::session(), rows, Vec::new(), Some(detail)));
    let mut made = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let card = cx.new(|cx| ApprovalCard::new(app, timeline, cx));
        made = Some(card.clone());
        gpui::base::Root::new(card, window, cx)
    });
    window.update(|window, _| window.activate_window());
    window.run_until_parked();
    (made.expect("the window built its card"), window)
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

/// Clicks the Allow button of `request`, the shown one, in `window` as the
/// `count`th click of a run.
fn click_allow(request: &str, count: usize, window: &mut VisualTestContext) {
    window.update(|window, cx| window.draw(cx).clear(cx));
    let position = ensemblr_ui::probe::bounds(&format!("approval-allow-{request}"))
        .expect("Allow is drawn")
        .center();
    ensemblr_ui::test_support::click_as(position, count, window);
}

#[gpui::test]
fn a_double_click_never_answers_the_replacement_request(cx: &mut TestAppContext) {
    let (card, window) = card(fixtures::approvals(), cx);
    click_allow("perm-5", 1, window);
    let timeline = card.read_with(window, |card, _| card.timeline.clone());
    timeline.update(window, |timeline, cx| {
        let mut detail = timeline.detail().expect("detail").clone();
        detail.approvals.remove(0);
        timeline.set_detail(detail, cx);
    });
    window.run_until_parked();
    let next = window.update(|_, cx| shown(card.read(cx), cx).expect("next").0);
    click_allow(&next, 2, window);
    assert_eq!(card.read_with(window, |card, _| card.sent.len()), 1);
    click_allow(&next, 1, window);
    assert_eq!(card.read_with(window, |card, _| card.sent.len()), 2);
}
