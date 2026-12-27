//! The draft tab Ensemblr opens in a Workspace with no tab: a root Session
//! takes its place until the user acts in it.

use ensemblr_client::{SessionState, WorkspacesEvent};
use gpui::{Entity, TestAppContext, VisualTestContext};
use serde_json::json;

use super::{
    connected, fake, feed, field, offline, run, session, session_id, settle, tab_state, tabs,
    window,
};
use crate::command::chat::ChatTabCommand;
use crate::model::chat::TabKey;
use crate::state::app::{AppState, Feed};
use crate::state::dictation::Phase;
use crate::state::fake_daemon::{FakeDaemon, gate};
use crate::ui::chat::view::ChatTabsView;

/// Session 7 of the shown Workspace arriving through `app`'s feed, as one
/// another client started.
fn arrives(app: &Entity<AppState>, cx: &mut VisualTestContext) {
    let summary = session(7, SessionState::Idle, 0);
    feed(
        app,
        Feed::Event(WorkspacesEvent::SessionsChanged(vec![summary])),
        cx,
    );
}

/// Asserts that the draft tab `draft` is still open and in front, beside the
/// Session that arrived.
fn draft_stayed(chat: &Entity<ChatTabsView>, draft: TabKey, cx: &mut VisualTestContext) {
    let (order, active, _) = tab_state(chat, cx);
    assert_eq!(order.len(), 2, "{order:?}");
    assert!(order.contains(&draft), "{order:?}");
    assert_eq!(active, Some(draft));
}

#[gpui::test]
fn a_root_session_takes_the_untouched_drafts_tab_and_composer(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);

    arrives(&app, cx);

    let opened = TabKey::Session(session_id(7));
    let (order, active, _) = tab_state(&chat, cx);
    assert_eq!((order, active), (vec![opened], Some(opened)));
    let composed = cx.update(|_, cx| {
        chat.read(cx)
            .composer()
            .map(|composer| composer.read(cx).state().read(cx).tab())
    });
    assert_eq!(composed, Some(opened));
}

#[gpui::test]
fn a_draft_typed_in_and_cleared_stays(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    cx.simulate_input("a");
    cx.simulate_keystrokes("backspace");
    assert_eq!(field(&chat, cx), "");

    arrives(&app, cx);

    draft_stayed(&chat, draft, cx);
}

#[gpui::test]
fn a_draft_being_dictated_into_stays(cx: &mut TestAppContext) {
    let app = offline(Vec::new(), cx);
    let dictation = cx.update(|cx| crate::state::dictation::offline(&app, cx));
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    let owner = cx.update(|_, cx| chat.read(cx).composer().unwrap().entity_id());
    cx.update(|_, cx| {
        dictation.update(cx, |dictation, cx| {
            dictation.stage(Phase::Starting, Some(owner), None, cx);
        });
    });
    cx.run_until_parked();

    arrives(&app, cx);

    draft_stayed(&chat, draft, cx);
}

#[gpui::test]
fn a_refused_command_comes_back_to_its_draft_tab(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let (release, hold) = gate();
    let fake = fake(Vec::new(), move |request| {
        request.to_string().contains("start_terminal").then(|| {
            hold();
            json!({"err": {"code": "no_live_workspace"}})
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
    let (chat, cx) = window(&app, cx);
    let draft = tab_state(&chat, cx).1.unwrap();
    cx.simulate_input("!ls");
    cx.simulate_keystrokes("enter");
    assert_eq!(field(&chat, cx), "");

    arrives(&app, cx);
    draft_stayed(&chat, draft, cx);

    drop(release);
    settle(cx, |cx| field(&chat, cx) == "!ls");
    draft_stayed(&chat, draft, cx);
}

#[gpui::test]
fn a_refused_close_of_the_last_tab_leaves_no_new_draft(cx: &mut TestAppContext) {
    let app = offline(vec![session(1, SessionState::Idle, 0)], cx);
    let (chat, cx) = window(&app, cx);
    let kept = TabKey::Session(session_id(1));
    let tabs = tabs(&chat, cx);

    cx.update(|_, cx| tabs.update(cx, |tabs, cx| tabs.close(kept, cx)));
    run(&chat, ChatTabCommand::FocusComposer, cx);

    let (order, active, _) = tab_state(&chat, cx);
    assert_eq!((order, active), (vec![kept], Some(kept)));
}
