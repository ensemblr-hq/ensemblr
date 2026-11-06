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
