use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use gpui::{Modifiers, MouseButton, MouseExitEvent, TestAppContext, point, px};
use serde_json::json;

use super::{bounds_of, connected, fake, feed, session, session_id, settle, tabs, window};
use crate::model::chat::TabKey;
use crate::state::app::Feed;
use crate::state::fake_daemon::FakeDaemon;

#[gpui::test]
fn a_manager_drag_from_close_over_plus_moves_once_and_marks_its_sibling_edge(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let first = SessionSummary {
        parent: Some(session_id(1)),
        depth: 1,
        ..session(2, SessionState::Idle, 0)
    };
    let response = first.clone();
    let second = SessionSummary {
        id: session_id(3),
        rank: "003".to_owned(),
        ..first.clone()
    };
    let sessions = vec![session(1, SessionState::Idle, 0), first, second];
    let fake = fake(sessions, move |request| {
        (request["chat_tab"] == "move_session")
            .then(|| json!({"ok": {"type": "session", "summary": response}}))
    });
    let (app, _runtime) = connected(&fake, 3, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let active = TabKey::Session(session_id(2));
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.activate(active, cx)));
    let from = bounds_of("chat-tab-close-1-box", cx).center();
    let sibling = bounds_of("chat-tab-2", cx);
    let to = bounds_of("chat-tabs-new", cx).center();
    let left = MouseButton::Left;
    let modifiers = Modifiers::default();

    cx.simulate_mouse_move(from, None, modifiers);
    cx.simulate_mouse_down(from, left, modifiers);
    cx.simulate_mouse_move(to, left, modifiers);
    let bar = bounds_of("chat-tab-landing", cx);
    assert_eq!(bar.size.width, px(2.));
    assert_eq!(bar.right(), sibling.right());

    let renamed = SessionSummary {
        name: Some("First root tab".to_owned()),
        ..session(1, SessionState::Idle, 0)
    };
    feed(
        &app,
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![renamed])),
        cx,
    );
    let shifted = bounds_of("chat-tab-2", cx);
    assert_ne!(shifted.right(), sibling.right());
    assert_eq!(bounds_of("chat-tab-landing", cx).right(), shifted.right());

    cx.simulate_event(MouseExitEvent {
        position: point(to.x, px(-1.)),
        pressed_button: Some(left),
        modifiers,
    });
    cx.update(|window, cx| drop(window.draw(cx)));
    assert!(cx.debug_bounds("chat-tab-landing").is_none());
    cx.simulate_mouse_move(to, left, modifiers);

    cx.simulate_mouse_move(point(to.x, sibling.bottom() + px(5.)), left, modifiers);
    cx.update(|window, cx| drop(window.draw(cx)));
    assert!(cx.debug_bounds("chat-tab-landing").is_none());

    cx.simulate_mouse_move(to, left, modifiers);
    cx.simulate_mouse_up(to, left, modifiers);
    settle(cx, |_| {
        fake.requests("chat_tab")
            .iter()
            .any(|request| request["chat_tab"] == "move_session")
    });
    let moves: Vec<_> = fake
        .requests("chat_tab")
        .into_iter()
        .filter(|request| request["chat_tab"] == "move_session")
        .collect();
    assert_eq!(moves.len(), 1);
    assert_eq!(moves[0]["session"], json!(session_id(2)));
    assert!(moves[0]["before"].is_null());
    assert_eq!(fake.requests("close_session"), [] as [serde_json::Value; 0]);
    assert_eq!(cx.update(|_, cx| tabs.read(cx).active()), Some(active));
}
