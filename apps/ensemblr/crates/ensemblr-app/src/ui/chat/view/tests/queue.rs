//! The queue's strip against a fake daemon: Send now sends a queued
//! message in one step under the prompt id it was queued with, and a
//! message dropped on another row takes its place, the edit naming the
//! queue it read.

use ensemblr_client::{QueuedMessage, SessionDetail, SessionState};
use ensemblr_core::message::{Message, PromptId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::{
    ChatTabsView, connected, echoes, fake, last_pending, session, session_id, settle, tabs, window,
};
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::model::chat::failure::Recovery;
use crate::state::app::AppState;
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

/// The open tab's composer over Session 5's queue of "first" and
/// "second", with the tab's echo of the second waiting in the queue.
fn second_waiting(
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    cx: &mut VisualTestContext,
) -> Entity<ComposerState> {
    let state = composer_with(vec![queued("first", 1), queued("second", 2)], chat, cx);
    cx.update(|_, cx| {
        app.update(cx, |app, _| {
            let second = (prompt_id(2), EchoState::Queued);
            app.chat_mut().echo(key(), Message::text("second"), second);
        });
    });
    state
}

/// Sends the second queued message now, and waits for the daemon's
/// answer to reach the composer: the fake logs a request before it
/// answers, so its log alone says nothing of the reply.
fn send_second_now(state: &Entity<ComposerState>, cx: &mut VisualTestContext) {
    let second = (1, Some(prompt_id(2)));
    cx.update(|_, cx| state.update(cx, |state, cx| state.send_queued_now(second, cx)));
    assert!(cx.update(|_, cx| state.read(cx).is_sending()));
    settle(cx, |cx| cx.update(|_, cx| !state.read(cx).is_sending()));
}

/// Session 5's tab.
fn key() -> TabKey {
    TabKey::Session(session_id(5))
}

/// The states of the tab's echoes.
fn echo_states(app: &Entity<AppState>, cx: &mut VisualTestContext) -> Vec<EchoState> {
    cx.update(|_, cx| {
        app.read(cx)
            .chat()
            .echoes_of(key())
            .iter()
            .map(|echo| echo.state.clone())
            .collect()
    })
}

#[gpui::test]
fn send_now_sends_a_queued_message_in_one_step_by_its_prompt_id(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(vec![session(5, SessionState::Running, 0)], |request| {
        (request["type"] == "send_queued")
            .then(|| json!({"ok": {"type": "sent", "disposition": "steer"}}))
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let state = second_waiting(&app, &chat, cx);

    send_second_now(&state, cx);

    // No queue edit and no second send that could race the turn's end.
    assert_eq!(fake.requests("edit_queue").len(), 0);
    assert_eq!(fake.requests("send_message").len(), 0);
    assert_eq!(
        fake.requests("send_queued")[0]["prompt_id"],
        serde_json::to_value(prompt_id(2)).unwrap(),
    );
    assert_eq!(echo_states(&app, cx), [EchoState::Sending]);
}

#[gpui::test]
fn send_now_of_a_message_that_already_started_drops_its_echo(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    // `done`: it had left the queue, so nothing was sent again.
    let fake = fake(vec![session(5, SessionState::Running, 0)], |_| None);
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let state = second_waiting(&app, &chat, cx);

    send_second_now(&state, cx);

    assert_eq!(fake.requests("send_queued").len(), 1);
    assert_eq!(echo_states(&app, cx), []);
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
    // Each names the queue it read, so a message queued since stays.
    let base = serde_json::to_value([prompt_id(1), prompt_id(2), prompt_id(3)]).unwrap();
    assert_eq!(edits[0]["base"], base);
}

/// A prompt refused during installation stays visible and retries with the same prompt id.
#[gpui::test]
fn update_admission_refusal_keeps_the_prompt_for_retry(cx: &mut TestAppContext) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    FakeDaemon::allow(cx);
    let refused = AtomicBool::new(false);
    let answered = Arc::new(AtomicBool::new(false));
    let waits = answered.clone();
    let fake = fake(vec![session(5, SessionState::Idle, 0)], move |request| {
        if request["type"] == "updates" {
            if request["action"] == "restart" {
                let limit = std::time::Instant::now() + crate::state::fake_daemon::PATIENCE;
                while !waits.load(Ordering::Relaxed) && std::time::Instant::now() < limit {
                    std::thread::sleep(Duration::from_millis(5));
                }
                return Some(json!({"ok":{"type":"update_restart","result":"unavailable"}}));
            }
            if request["action"] == "watch" {
                std::thread::sleep(Duration::from_millis(20));
                return Some(
                    json!({"ok":{"type":"update_snapshot","policy":{"owner":"self_updating"},
                    "automatic_updates":true,"state":{"state":"ready","version":"4.0"}}}),
                );
            }
        }
        (request["type"] == "send_message").then(|| {
            if refused.swap(true, Ordering::Relaxed) {
                json!({"ok":{"type":"sent","disposition":"start"}})
            } else {
                json!({"err":{"code":"update_in_progress"}})
            }
        })
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    cx.simulate_input("hold this prompt");
    cx.simulate_keystrokes("enter");
    settle(cx, |cx| {
        matches!(
            echoes(&app, &chat, cx).first(),
            Some((text, EchoState::Failed(reason)))
                if text == "hold this prompt" && reason.contains("Try sending again in a moment")
        )
    });
    assert_eq!(last_pending(&chat, cx).as_deref(), Some("hold this prompt"));
    let echo = cx.update(|_, cx| app.read(cx).chat().next_echo);
    let composer = cx.update(|_, cx| chat.read(cx).composer().unwrap().read(cx).state().clone());
    settle(cx, |cx| {
        cx.update(|_, cx| {
            app.read(cx)
                .updates()
                .is_some_and(|controls| controls.read(cx).available_restart() == Some("4.0"))
        })
    });
    cx.update(|window, cx| {
        let controls = app.read(cx).updates().unwrap().clone();
        controls.update(cx, |updates, cx| {
            updates.restart("4.0".into(), window.window_handle(), cx);
        });
        composer.update(cx, |composer, cx| {
            composer.recover_echo(Recovery::Retry, echo, cx);
            composer.recover(Recovery::Continue, 1, cx);
        });
    });
    assert_eq!(echoes(&app, &chat, cx).len(), 1);
    answered.store(true, Ordering::Relaxed);
    settle(cx, |cx| {
        cx.update(|_, cx| !app.read(cx).update_restart_pending(cx))
    });
    assert_eq!(fake.requests("send_message").len(), 1);
    cx.update(|_, cx| {
        composer.update(cx, |composer, cx| {
            composer.recover_echo(Recovery::Retry, echo, cx);
        });
    });
    settle(cx, |_| fake.requests("send_message").len() == 2);
    let sends = fake.requests("send_message");
    assert_eq!(sends[0], sends[1]);
}
