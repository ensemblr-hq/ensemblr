//! Closing a tab is instant: the tab, its timeline and the neighbour that
//! takes its place change in one update, before the daemon answers; a
//! refusal brings the tab back where it was, its draft kept, and says why. The Closed tabs
//! button shows only while there are closed tabs, and reopening one brings
//! its Session back in front.
//! Also how a tab's unread clears and its rename saves.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_client::{SessionState, WorkspacesEvent};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::json;

use super::{connected, fake, feed, reads, session, session_id, settle, tabs, window};
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::{workspace, workspace_id};
use crate::state::app::Feed;
use crate::state::chat::tabs::{TabsEvent, TabsModel};
use crate::state::fake_daemon::{FakeDaemon, gate};

/// The tabs in order, the open one, and the Session its timeline follows.
fn shown(
    tabs: &Entity<TabsModel>,
    cx: &mut VisualTestContext,
) -> (
    Vec<TabKey>,
    Option<TabKey>,
    Option<ensemblr_core::SessionId>,
) {
    cx.update(|_, cx| {
        let tabs = tabs.read(cx);
        let timeline = tabs.timeline().map(|timeline| timeline.read(cx).session());
        (tabs.order().to_vec(), tabs.active(), timeline)
    })
}

/// The refusals `tabs` told.
fn failures(tabs: &Entity<TabsModel>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let told: Rc<RefCell<Vec<String>>> = Rc::default();
    let heard = Rc::clone(&told);
    cx.update(|_, cx| {
        cx.subscribe(tabs, move |_, event: &TabsEvent, _| {
            if let TabsEvent::Failed(text) = event {
                heard.borrow_mut().push(text.to_string());
            }
        })
        .detach();
    });
    told
}

/// Closes `key`'s tab, as Close Tab does once nothing would be lost.
fn close(tabs: &Entity<TabsModel>, key: TabKey, cx: &mut VisualTestContext) {
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.close(key, cx)));
}

/// The Harness takes its time to stop: the tab is gone while the daemon
/// hasn't answered.
#[gpui::test]
fn closing_a_tab_takes_it_and_its_timeline_away_in_one_update(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![
        session(1, SessionState::Idle, 0),
        session(2, SessionState::Idle, 0),
    ];
    let (release, hold) = gate();
    let fake = fake(sessions, move |request| {
        (request["type"] == "close_session").then(|| {
            hold();
            json!({"ok": {"type": "closed", "dropped": 0}})
        })
    });
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let (first, second) = (
        TabKey::Session(session_id(1)),
        TabKey::Session(session_id(2)),
    );
    assert_eq!(shown(&tabs, cx).1, Some(first));

    close(&tabs, first, cx);

    assert_eq!(
        shown(&tabs, cx),
        (vec![second], Some(second), Some(session_id(2)))
    );
    drop(release);
    settle(cx, |cx| {
        cx.update(|_, cx| {
            app.read(cx).store().sessions[&session_id(1)].state == SessionState::Closed
        })
    });
    assert_eq!(
        shown(&tabs, cx),
        (vec![second], Some(second), Some(session_id(2)))
    );
}

#[gpui::test]
fn a_refused_close_brings_the_tab_back_where_it_was_and_says_why(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![
        session(1, SessionState::Idle, 0),
        session(2, SessionState::Idle, 0),
    ];
    let fake = fake(sessions, |request| {
        (request["type"] == "close_session").then(|| json!({"err": {"code": "no_live_workspace"}}))
    });
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let told = failures(&tabs, cx);
    let (first, second) = (
        TabKey::Session(session_id(1)),
        TabKey::Session(session_id(2)),
    );

    let typed = ensemblr_core::message::Message::text("half a thought");
    cx.update(|_, cx| {
        app.update(cx, |app, _| {
            app.chat_mut().drafts.entry(first).or_default().message = typed.clone();
        });
    });

    close(&tabs, first, cx);
    assert_eq!(shown(&tabs, cx).0, vec![second]);
    settle(cx, |_| !told.borrow().is_empty());

    assert_eq!(
        shown(&tabs, cx),
        (vec![first, second], Some(first), Some(session_id(1)))
    );
    assert!(!told.borrow()[0].is_empty(), "the reason is told");
    let kept = cx.update(|_, cx| {
        app.read(cx)
            .chat()
            .drafts
            .get(&first)
            .map(|d| d.message.clone())
    });
    assert_eq!(kept, Some(typed), "its draft comes back with it");
}

/// Session `n`, closed at `at`.
fn closed(n: u128, at: i64) -> ensemblr_client::SessionSummary {
    ensemblr_client::SessionSummary {
        closed_at: Some(at),
        ..session(n, SessionState::Closed, 0)
    }
}

#[gpui::test]
fn the_closed_tabs_button_shows_only_while_a_tab_was_closed(cx: &mut TestAppContext) {
    let app = super::offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    let shows = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| chat.read(cx).strip().unwrap().read(cx).shows_closed())
    };
    assert!(!shows(cx));

    let feed = Feed::Event(WorkspacesEvent::SessionsChanged(vec![closed(2, 5)]));
    cx.update(|_, cx| app.update(cx, |app, cx| app.receive(feed, cx)));
    assert!(shows(cx));

    let reopened = Feed::Event(WorkspacesEvent::SessionsChanged(vec![session(
        2,
        SessionState::Idle,
        0,
    )]));
    cx.update(|_, cx| app.update(cx, |app, cx| app.receive(reopened, cx)));
    assert!(!shows(cx), "none left");
}

#[gpui::test]
fn reopening_a_closed_tab_brings_its_session_back_in_front(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let sessions = vec![session(1, SessionState::Idle, 0), closed(2, 5)];
    let fake = fake(sessions, |request| {
        (request["type"] == "reopen_session").then(|| {
            let summary = ensemblr_client::SessionSummary {
                rank: "999".to_owned(),
                ..session(2, SessionState::Idle, 0)
            };
            json!({"ok": {"type": "session", "summary": summary}})
        })
    });
    let (app, _runtime) = connected(&fake, 2, cx);
    let (chat, cx) = window(&app, cx);
    let tabs = tabs(&chat, cx);
    let (first, second) = (
        TabKey::Session(session_id(1)),
        TabKey::Session(session_id(2)),
    );
    assert_eq!(shown(&tabs, cx).0, vec![first]);

    cx.update(|_, cx| tabs.update(cx, TabsModel::reopen_last));
    settle(cx, |cx| shown(&tabs, cx).1 == Some(second));

    assert_eq!(
        fake.requests("reopen_session")[0]["session"],
        json!(session_id(2))
    );
    assert_eq!(
        shown(&tabs, cx),
        (vec![first, second], Some(second), Some(session_id(2)))
    );
    assert!(cx.update(|_, cx| tabs.read(cx).closed_tabs(cx).is_empty()));
}

#[gpui::test]
fn a_workspace_first_shown_in_the_active_window_clears_its_unread(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let fake = fake(vec![session(5, SessionState::Idle, 0)], |_| None);
    let (app, _runtime) = connected(&fake, 1, cx);
    let (_chat, cx) = window(&app, cx);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let mut other = session(7, SessionState::Idle, 2);
    other.workspace = workspace_id(2);
    feed(
        &app,
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![other])),
        cx,
    );
    feed(
        &app,
        Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(2, 1, "Two"))),
        cx,
    );

    cx.update(|_, cx| app.update(cx, |app, cx| app.select(workspace_id(2), cx)));

    settle(cx, |_| reads(&fake, 7));
}

#[gpui::test]
fn renaming_an_unnamed_tab_and_leaving_it_saves_no_name(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let mut unnamed = session(5, SessionState::Idle, 0);
    unnamed.name = None;
    let fake = fake(vec![unnamed], |_| None);
    let (app, _runtime) = connected(&fake, 1, cx);
    let (chat, cx) = window(&app, cx);
    let strip = cx.update(|_, cx| chat.read(cx).strip().cloned()).unwrap();
    cx.update(|window, cx| {
        strip.update(cx, |strip, cx| {
            strip.start_rename(session_id(5), window, cx);
        });
    });
    cx.run_until_parked();

    cx.simulate_keystrokes("enter");
    let tabs = tabs(&chat, cx);
    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.rename(session_id(5), "Parser", cx)));

    settle(cx, |_| !fake.requests("rename_session").is_empty());
    let renames = fake.requests("rename_session");
    assert_eq!(renames.len(), 1, "{renames:?}");
    assert_eq!(renames[0]["name"], json!("Parser"));
}
