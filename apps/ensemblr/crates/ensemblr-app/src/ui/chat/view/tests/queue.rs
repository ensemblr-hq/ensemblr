//! The queue's strip against a fake daemon: Send now takes a queued
//! message out of the queue before it steers it in, under the prompt id it
//! was queued with, and a message dropped on another row takes its place.

use ensemblr_client::{QueuedMessage, SessionDetail, SessionState};
use ensemblr_core::message::{Message, PromptId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::{ChatTabsView, connected, fake, session, session_id, settle, tabs, window};
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::state::chat::composer::ComposerState;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::fake_daemon::FakeDaemon;

/// Prompt id `n`.
fn prompt_id(n: u128) -> PromptId {
    PromptId::from_uuid(uuid::Uuid::from_u128(n))
}

/// `text`, queued as prompt id `n`.
fn queued(text: &str, n: u128) -> QueuedMessage {
    QueuedMessage {
        message: Message::text(text),
        prompt_id: Some(prompt_id(n)),
        parked: false,
    }
}

/// The open tab's composer, its timeline showing Session 5's queue
/// holding `queue`.
fn composer_with(
    queue: Vec<QueuedMessage>,
    chat: &Entity<ChatTabsView>,
    cx: &mut VisualTestContext,
) -> Entity<ComposerState> {
    let tabs = tabs(chat, cx);
    let detail = SessionDetail {
        queue,
        ..SessionDetail::default()
    };
    let timeline =
        cx.new(|_| SessionTimeline::with_rows(session_id(5), Vec::new(), Vec::new(), Some(detail)));
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx)));
    cx.run_until_parked();
    cx.update(|_, cx| tabs.read(cx).composer().cloned())
        .unwrap()
}

/// The texts of the queue an `edit_queue` request asks for.
fn texts(request: &Value) -> Vec<&str> {
    request["queue"]
        .as_array()
        .unwrap()
        .iter()
        .map(|message| message["text"].as_str().unwrap())
        .collect()
}

#[gpui::test]
fn send_now_takes_a_queued_message_out_of_the_queue_then_steers_it_in(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(vec![session(5, SessionState::Running, 0)], |request| {
        (request["type"] == "send_message")
            .then(|| json!({"ok": {"type": "sent", "disposition": "steer"}}))
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let state = composer_with(vec![queued("first", 1), queued("second", 2)], &chat, cx);
    // The tab's echo of the second, waiting in the queue.
    let key = TabKey::Session(session_id(5));
    cx.update(|_, cx| {
        app.update(cx, |app, _| {
            let second = (prompt_id(2), EchoState::Queued);
            app.chat_mut().echo(key, Message::text("second"), second);
        });
    });

    cx.update(|_, cx| state.update(cx, |state, cx| state.send_queued_now(1, cx)));
    settle(cx, |_| fake.requests("send_message").len() == 1);

    // Out of the queue first: it can't start as the next turn too.
    let edits = fake.requests("edit_queue");
    assert_eq!(edits.len(), 1);
    assert_eq!(texts(&edits[0]), ["first"]);
    let sent = &fake.requests("send_message")[0];
    assert_eq!(sent["how"], "steer");
    assert_eq!(sent["message"]["text"], "second");
    assert_eq!(
        sent["prompt_id"],
        serde_json::to_value(prompt_id(2)).unwrap(),
        "under the id its echo waits for"
    );
}

#[gpui::test]
fn a_queued_message_dropped_on_another_takes_its_place(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(vec![session(5, SessionState::Running, 0)], |_| None);
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let queue = vec![queued("a", 1), queued("b", 2), queued("c", 3)];
    let state = composer_with(queue, &chat, cx);

    // Down onto the last row, then up onto the first.
    cx.update(|_, cx| state.update(cx, |state, cx| state.move_queued(0, 2, cx)));
    settle(cx, |_| fake.requests("edit_queue").len() == 1);
    cx.update(|_, cx| state.update(cx, |state, cx| state.move_queued(2, 0, cx)));
    settle(cx, |_| fake.requests("edit_queue").len() == 2);
    // Onto itself: nothing to ask.
    cx.update(|_, cx| state.update(cx, |state, cx| state.move_queued(1, 1, cx)));
    cx.run_until_parked();

    let edits = fake.requests("edit_queue");
    assert_eq!(edits.len(), 2);
    assert_eq!(texts(&edits[0]), ["b", "c", "a"]);
    assert_eq!(texts(&edits[1]), ["c", "a", "b"]);
}
