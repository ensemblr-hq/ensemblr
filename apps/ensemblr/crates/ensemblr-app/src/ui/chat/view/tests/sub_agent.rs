//! A sub-agent's tab: its read-only strip in the composer's place, no
//! composer to send from, and the composer once it is promoted; and no
//! closing it while it works.

use ensemblr_client::{SessionState, SessionSummary};
use gpui::{TestAppContext, VisualTestContext};
use serde_json::json;

use super::{connected, fake, offline, run, session, session_id, settle, tabs, window};
use crate::command::chat::ChatTabCommand;
use crate::model::chat::TabKey;
use crate::state::fake_daemon::FakeDaemon;

/// Session 1 at `depth`.
fn at_depth(depth: u8) -> SessionSummary {
    SessionSummary {
        depth,
        ..session(1, SessionState::Idle, 0)
    }
}

/// Whether the window draws the strip.
fn shows_strip(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    cx.debug_bounds("sub-agent-strip").is_some()
}

#[gpui::test]
fn a_sub_agents_tab_shows_its_strip_and_no_composer(cx: &mut TestAppContext) {
    for depth in [1, 2] {
        let app = offline(vec![at_depth(depth)], cx);
        let (chat, cx) = window(&app, cx);
        let tabs = tabs(&chat, cx);

        assert!(
            cx.update(|_, cx| chat.read(cx).composer().is_none()),
            "{depth}"
        );
        assert!(
            cx.update(|_, cx| tabs.read(cx).composer().is_none()),
            "{depth}"
        );
        assert!(shows_strip(cx), "{depth}");
        // What would send finds nothing to send from, and doesn't panic.
        for command in [
            ChatTabCommand::FocusComposer,
            ChatTabCommand::Send,
            ChatTabCommand::Queue,
            ChatTabCommand::ToggleModelPicker,
            ChatTabCommand::CycleThinking,
        ] {
            run(&chat, command, cx);
        }
        assert!(cx.update(|_, cx| tabs.read(cx).composer().is_none()));
    }
}

#[gpui::test]
fn a_roots_tab_shows_its_composer_and_no_strip(cx: &mut TestAppContext) {
    let app = offline(vec![at_depth(0)], cx);
    let (chat, cx) = window(&app, cx);

    assert!(cx.update(|_, cx| chat.read(cx).composer().is_some()));
    assert!(!shows_strip(cx));
}

#[gpui::test]
fn its_summary_at_depth_0_swaps_the_strip_for_a_composer(cx: &mut TestAppContext) {
    let app = offline(vec![at_depth(1)], cx);
    let (chat, cx) = window(&app, cx);
    assert!(shows_strip(cx));

    let promoted =
        crate::state::app::Feed::Event(ensemblr_client::WorkspacesEvent::SessionsChanged(vec![
            at_depth(0),
        ]));
    cx.update(|_, cx| app.update(cx, |app, cx| app.receive(promoted, cx)));
    cx.run_until_parked();

    assert!(cx.update(|_, cx| chat.read(cx).composer().is_some()));
    assert!(!shows_strip(cx));
}

#[gpui::test]
fn promoting_asks_the_daemon_and_its_answer_gives_the_tab_a_composer(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(vec![at_depth(1)], |request| {
        (request["type"] == "promote_session")
            .then(|| json!({"ok": {"type": "session", "summary": at_depth(0)}}))
    });
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    assert!(cx.update(|_, cx| tabs.read(cx).composer().is_none()));

    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.promote(session_id(1), cx)));
    settle(cx, |cx| {
        cx.update(|_, cx| tabs.read(cx).composer().is_some())
    });

    assert_eq!(
        fake.requests("promote_session")[0]["session"],
        json!(session_id(1))
    );
    assert!(!cx.update(|_, cx| tabs.read(cx).is_promoting(session_id(1))));
    assert!(cx.update(|_, cx| chat.read(cx).composer().is_some()));
    assert!(!shows_strip(cx));
}

#[gpui::test]
fn a_working_sub_agents_tab_stays_open_however_it_is_closed(cx: &mut TestAppContext) {
    let manager = |state| SessionSummary {
        depth: 1,
        parent: Some(session_id(1)),
        ..session(2, state, 0)
    };
    let app = offline(
        vec![
            session(1, SessionState::Idle, 0),
            manager(SessionState::Running),
        ],
        cx,
    );
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let (root, sub) = (
        TabKey::Session(session_id(1)),
        TabKey::Session(session_id(2)),
    );
    // Its tab follows its root's.
    assert_eq!(
        cx.update(|_, cx| tabs.read(cx).order().to_vec()),
        vec![root, sub]
    );
    assert!(cx.update(|_, cx| tabs.read(cx).can_close(root, cx)));
    assert!(!cx.update(|_, cx| tabs.read(cx).can_close(sub, cx)));

    // Close Tab on it, and the model's own close, find it staying.
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.activate(sub, cx)));
    run(&chat, ChatTabCommand::CloseTab, cx);
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.close(sub, cx)));
    cx.run_until_parked();
    assert_eq!(
        cx.update(|_, cx| tabs.read(cx).order().to_vec()),
        vec![root, sub]
    );
    assert_eq!(cx.update(|_, cx| tabs.read(cx).active()), Some(sub));

    // Once it is idle it closes, as any tab does.
    let idle =
        crate::state::app::Feed::Event(ensemblr_client::WorkspacesEvent::SessionsChanged(vec![
            manager(SessionState::Idle),
        ]));
    cx.update(|_, cx| app.update(cx, |app, cx| app.receive(idle, cx)));
    cx.run_until_parked();
    assert!(cx.update(|_, cx| tabs.read(cx).can_close(sub, cx)));
}
