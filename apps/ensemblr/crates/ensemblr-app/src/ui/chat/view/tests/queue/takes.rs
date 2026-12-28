//! Edit on a queued message: the daemon says who has it, and an answer the
//! connection lost is asked for again once the daemon is back.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::state::fake_daemon::gate;
use crate::strings::chat::composer as words;

/// The answer that `by` has the message.
fn has(by: &str) -> Value {
    json!({"ok": {"type": "taken_queued", "taken": {"by": by}}})
}

/// The answer that the client has it: `text`, whole.
fn yours(text: &str) -> Value {
    json!({"ok": {"type": "taken_queued", "taken": {
        "by": "you",
        "message": Message::text(text),
    }}})
}

/// A daemon of Session 5 that answers every take with `answer`.
fn answers(answer: Value) -> FakeDaemon {
    fake(vec![session(5, SessionState::Idle, 0)], move |request| {
        (request["type"] == "take_queued").then(|| answer.clone())
    })
}

/// Clicks Edit on "first", drops the connection before its answer and lets
/// the daemon answer `then` once the app is back. Returns the field's text and
/// what the strip says.
fn after_a_lost_answer(then: Value, cx: &mut TestAppContext) -> (String, Option<String>) {
    FakeDaemon::allow(cx);
    let (answer, held_back) = gate();
    let asked = AtomicUsize::new(0);
    let fake = fake(vec![session(5, SessionState::Idle, 0)], move |request| {
        (request["type"] == "take_queued").then(|| {
            if asked.fetch_add(1, Ordering::Relaxed) == 0 {
                held_back();
            }
            then.clone()
        })
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let (state, timeline) = shown_with(vec![held("first", 1)], &chat, cx);

    edit(&state, 1, cx);
    settle(cx, |_| fake.requests("take_queued").len() == 1);
    publish(&timeline, Vec::new(), cx);
    assert_eq!(draft(&state, cx), "", "the empty queue settles nothing");
    assert_eq!(
        echo_states(&app, cx),
        [],
        "nothing for the timeline to show"
    );

    fake.drop_connections();
    drop(answer);
    settle(cx, |cx| {
        cx.update(|_, cx| app.read(cx).chat().takes.is_empty())
    });
    let asks = fake.requests("take_queued");
    assert!(asks.len() > 1);
    assert!(
        asks.iter().all(|ask| *ask == asks[0]),
        "the same take: {asks:?}"
    );
    (draft(&state, cx), problem(&state, cx))
}

/// What the strip says of a message somebody else has.
fn gone() -> String {
    words::QUEUED_GONE.to_string()
}

#[gpui::test]
fn a_lost_answer_that_won_brings_the_whole_message(cx: &mut TestAppContext) {
    let taken = after_a_lost_answer(yours("first, whole"), cx);
    assert_eq!(taken, ("first, whole".to_owned(), None));
}

/// The winner may still be editing it.
#[gpui::test]
fn a_lost_answer_that_lost_leaves_the_message_to_the_winner(cx: &mut TestAppContext) {
    let taken = after_a_lost_answer(has("another"), cx);
    assert_eq!(taken, (String::new(), Some(gone())));
}

/// However far back in the timeline it is, which this window can't tell.
#[gpui::test]
fn a_message_sent_while_the_answer_was_lost_is_not_given_back(cx: &mut TestAppContext) {
    let taken = after_a_lost_answer(has("session"), cx);
    assert_eq!(taken, (String::new(), Some(gone())));
}

/// The daemon restarted between the take and its answer: the app's copy is
/// the only one left.
#[gpui::test]
fn a_take_a_restarted_daemon_forgot_gives_the_copy_back(cx: &mut TestAppContext) {
    let taken = after_a_lost_answer(has("unknown"), cx);
    assert_eq!(taken, ("first".to_owned(), None));
}

#[gpui::test]
fn edit_takes_the_message_the_daemon_hands_back(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = answers(yours("first"));
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let state = composer_with(vec![held("first", 1)], &chat, cx);

    edit(&state, 1, cx);
    settle(cx, |cx| draft(&state, cx) == "first");

    assert_eq!(fake.requests("take_queued").len(), 1);
    assert_eq!(fake.requests("send_message").len(), 0);
    assert_eq!(echo_states(&app, cx), []);
}

#[gpui::test]
fn edit_of_a_message_already_sent_keeps_the_draft_and_says_so(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = answers(has("session"));
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let state = composer_with(vec![held("first", 1)], &chat, cx);

    edit(&state, 1, cx);
    settle(cx, |cx| problem(&state, cx).is_some());

    assert_eq!(problem(&state, cx), Some(gone()));
    assert_eq!(draft(&state, cx), "");
}

#[gpui::test]
fn edit_of_a_row_that_just_left_says_so_and_asks_nothing(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = answers(has("unknown"));
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let state = composer_with(Vec::new(), &chat, cx);

    edit(&state, 1, cx);
    cx.run_until_parked();

    assert_eq!(problem(&state, cx), Some(gone()));
    assert_eq!(fake.requests("take_queued").len(), 0);
}

/// The first click's answer is on its way: a second asks nothing and says
/// nothing, also once the row is gone, and closing the tab would lose the
/// message.
#[gpui::test]
fn a_second_click_on_edit_while_the_first_waits_does_nothing(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (answer, held_back) = gate();
    let fake = fake(vec![session(5, SessionState::Idle, 0)], move |request| {
        (request["type"] == "take_queued").then(|| {
            held_back();
            yours("first")
        })
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let (state, timeline) = shown_with(vec![held("first", 1)], &chat, cx);

    edit(&state, 1, cx);
    settle(cx, |_| fake.requests("take_queued").len() == 1);
    edit(&state, 1, cx);
    publish(&timeline, Vec::new(), cx);
    edit(&state, 1, cx);
    assert_eq!(problem(&state, cx), None);
    let tabs = tabs(&chat, cx);
    assert!(cx.update(|_, cx| tabs.read(cx).close_loss(key(), cx).is_some()));

    drop(answer);
    settle(cx, |cx| draft(&state, cx) == "first");
    assert_eq!(fake.requests("take_queued").len(), 1);
    assert_eq!(problem(&state, cx), None);
}

/// Another composer takes the place of the one that asked before the daemon
/// answers.
#[gpui::test]
fn a_message_taken_after_its_composer_closed_waits_for_the_tab(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = answers(yours("first"));
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let state = composer_with(vec![held("first", 1)], &chat, cx);

    edit(&state, 1, cx);
    drop(state);
    let next = composer_with(Vec::new(), &chat, cx);
    settle(cx, |cx| draft(&next, cx) == "first");
}

/// Words left for a tab in the background, with no message, are nothing its
/// closing would lose.
#[gpui::test]
fn closing_a_tab_that_waits_only_with_words_asks_nothing(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![
        session(5, SessionState::Idle, 0),
        session(6, SessionState::Idle, 0),
    ];
    let fake = fake(sessions, |_| None);
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let background = TabKey::Session(session_id(6));

    for (text, asks) in [("", false), ("mine", true)] {
        let message = Message::text(text);
        app.update(cx, |app, _| {
            app.chat_mut().keep_unstored(background, message, gone());
        });
        let loss = cx.update(|_, cx| tabs.read(cx).close_loss(background, cx));
        assert_eq!(loss.is_some(), asks, "{text:?}");
    }
}
