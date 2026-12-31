//! The chat tabs across an Environment switch, and while their Machine is
//! away.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::message::Message;
use ensemblr_core::{HarnessId, Lifecycle, SessionId};
use gpui::{AppContext as _, Entity, TestAppContext};

use super::TabsModel;
use crate::command::failures::FailureCommand;
use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::tests::{remote, remote_session};
use crate::state::app::{AppState, Feed};
use crate::state::chat::composer::ComposerEvent;
use crate::state::chat::timeline::tests::{feed, view};
use crate::state::environments::Slot;

#[gpui::test]
fn tabs_rekeyed_to_a_remade_workspace_still_answer_for_its_commands(cx: &mut TestAppContext) {
    let remote = remote(cx);
    let app = remote.app.clone();
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(1), app.clone(), cx));
    tabs.update(cx, |tabs, cx| tabs.rekey(workspace_id(2), cx));
    app.update(cx, |app, cx| app.select(workspace_id(2), cx));
    cx.run_until_parked();
    tabs.update(cx, |tabs, cx| {
        tabs.activate(TabKey::Session(remote_session()), cx);
    });
    let timeline = tabs
        .read_with(cx, |tabs, _| tabs.timeline().cloned())
        .expect("the Session's tab in front");
    feed(&timeline, view(Vec::new(), Vec::new(), false), cx);

    assert!(app.read_with(cx, |app, cx| {
        app.focused_failures(cx).permits(FailureCommand::Restart)
    }));
}

#[gpui::test]
fn only_the_draft_the_strip_opens_itself_is_automatic(cx: &mut TestAppContext) {
    let remote = remote(cx);
    let app = remote.app.clone();
    let workspace = workspace_id(77);
    let tabs = cx.new(|cx| TabsModel::new(workspace, app.clone(), cx));
    cx.run_until_parked();
    let held = |cx: &mut TestAppContext| {
        app.read_with(cx, |app, _| {
            let tabs = &app.chat().workspaces[&workspace];
            (tabs.drafts.clone(), tabs.auto)
        })
    };
    let (drafts, auto) = held(cx);
    assert_eq!(auto, drafts.first().copied());
    assert_eq!(drafts.len(), 1);

    tabs.update(cx, TabsModel::new_tab);
    let (drafts, unchanged) = held(cx);
    assert_eq!((drafts.len(), unchanged), (2, auto));
}

/// The tab of the Session numbered `n`.
fn tab(n: u128) -> TabKey {
    TabKey::Session(SessionId::from_uuid(uuid::Uuid::from_u128(n)))
}

/// The Session numbered `n`, idle in Workspace 101.
fn session(n: u128) -> SessionSummary {
    SessionSummary::new(
        SessionId::from_uuid(uuid::Uuid::from_u128(n)),
        workspace_id(101),
        HarnessId::ClaudeCode,
        None,
        SessionState::Idle,
    )
}

/// Says to `app` what the other Machine holds once it is connected:
/// Workspace 101 with Sessions 1 and 2.
fn connect(app: &Entity<AppState>, cx: &mut TestAppContext) {
    let everything = WorkspacesEvent::Resubscribed {
        projects: vec![project(101, "r")],
        workspaces: vec![workspace(101, 101, "theirs")],
        sessions: vec![session(1), session(2)],
        harnesses: Vec::new(),
    };
    app.update(cx, |app, cx| {
        app.receive_from(Slot::Other(0), Feed::Event(everything), cx);
    });
    cx.run_until_parked();
}

/// Takes the other Machine away from `app` for `seconds`.
fn disconnect(app: &Entity<AppState>, seconds: u64, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| {
        app.receive_from(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::Disconnected),
            cx,
        );
    });
    cx.executor().advance_clock(Duration::from_secs(seconds));
    cx.run_until_parked();
}

/// Workspace 101 of the other Machine open in an app, Session 2 in front with
/// an unsent message, and a New chat tab after it.
fn open_afar(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<TabsModel>) {
    let app = cx.new(|_| AppState::two_environments());
    connect(&app, cx);
    app.update(cx, |app, cx| app.select(workspace_id(101), cx));
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(101), app.clone(), cx));
    tabs.update(cx, |tabs, cx| {
        tabs.new_tab(cx);
        tabs.activate(tab(2), cx);
    });
    app.update(cx, |app, _| {
        app.chat_mut().drafts.insert(
            tab(2),
            Draft {
                message: Message::text("not sent yet"),
                ..Draft::default()
            },
        );
    });
    (app, tabs)
}

/// The unsent text of the tab in front of `tabs`, and that tab.
fn in_front(tabs: &Entity<TabsModel>, cx: &TestAppContext) -> (Option<TabKey>, Option<Message>) {
    tabs.read_with(cx, |tabs, cx| {
        let unsent = tabs
            .composer()
            .map(|composer| composer.read(cx).draft(cx).message);
        (tabs.active(), unsent)
    })
}

#[gpui::test]
fn a_machine_back_in_time_leaves_the_same_tab_in_front(cx: &mut TestAppContext) {
    let (app, tabs) = open_afar(cx);
    let order = tabs.read_with(cx, |tabs, _| tabs.order().to_vec());
    let expected = (Some(tab(2)), Some(Message::text("not sent yet")));

    disconnect(&app, 9, cx);
    assert_eq!(in_front(&tabs, cx), expected, "not the New chat tab");
    connect(&app, cx);

    assert_eq!(in_front(&tabs, cx), expected);
    assert_eq!(tabs.read_with(cx, |tabs, _| tabs.order().to_vec()), order);
}

#[gpui::test]
fn a_message_refused_while_the_machine_is_away_comes_back_to_its_composer(cx: &mut TestAppContext) {
    let (app, tabs) = open_afar(cx);
    let composer = tabs
        .read_with(cx, |tabs, _| tabs.composer().cloned())
        .expect("the Session's composer");
    let back = Rc::new(RefCell::new(Vec::new()));
    let taken = Rc::clone(&back);
    let _listening = cx.update(|cx| {
        cx.subscribe(&composer, move |_, event: &ComposerEvent, _| {
            if let ComposerEvent::GiveBack(message) = event {
                taken.borrow_mut().push(message.clone());
            }
        })
    });
    disconnect(&app, 1, cx);

    app.update(cx, |app, cx| {
        let refused = (Message::text("lost on the way"), "no connection".to_owned());
        app.chat_mut().given_back.insert(tab(2), refused);
        cx.notify();
    });
    cx.run_until_parked();

    assert_eq!(*back.borrow(), [Message::text("lost on the way")]);
    let problem = composer.read_with(cx, |composer, _| {
        composer.problem().map(ToString::to_string)
    });
    assert_eq!(problem.as_deref(), Some("no connection"));
}

/// The Machine a Workspace moved from keeps a copy of it with the Sessions it
/// had then.
#[gpui::test]
fn an_archived_copy_elsewhere_changes_no_tab_while_the_machine_is_away(cx: &mut TestAppContext) {
    let (app, tabs) = open_afar(cx);
    let mut copy = workspace(101, 1, "theirs");
    copy.lifecycle = Lifecycle::Archived;
    app.update(cx, |app, cx| {
        for event in [
            WorkspacesEvent::WorkspaceChanged(copy),
            WorkspacesEvent::SessionsChanged(vec![session(1)]),
        ] {
            app.receive_from(Slot::Own, Feed::Event(event), cx);
        }
    });

    disconnect(&app, 9, cx);

    assert_eq!(in_front(&tabs, cx).0, Some(tab(2)));
}

/// A Workspace with no Session left has one New chat tab nobody asked for,
/// while the Machine it moved from still lists the Session it had there.
#[gpui::test]
fn an_archived_copys_session_leaves_the_automatic_tab_alone(cx: &mut TestAppContext) {
    let app = cx.new(|_| AppState::two_environments());
    let mut copy = workspace(101, 1, "theirs");
    copy.lifecycle = Lifecycle::Archived;
    app.update(cx, |app, cx| {
        app.select(workspace_id(101), cx);
        let copied = Feed::Event(WorkspacesEvent::WorkspaceChanged(copy));
        app.receive_from(Slot::Own, copied, cx);
    });
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(101), app.clone(), cx));
    let automatic = tabs.read_with(cx, |tabs, _| tabs.active());
    assert!(matches!(automatic, Some(TabKey::Draft(_))));

    disconnect(&app, 1, cx);
    app.update(cx, |app, cx| {
        let sessions = Feed::Event(WorkspacesEvent::SessionsChanged(vec![session(1)]));
        app.receive_from(Slot::Own, sessions, cx);
    });
    cx.run_until_parked();

    let kept = app.read_with(cx, |app, _| {
        let tabs = &app.chat().workspaces[&workspace_id(101)];
        tabs.drafts
            .iter()
            .copied()
            .map(TabKey::Draft)
            .collect::<Vec<_>>()
    });
    assert_eq!(kept, Vec::from_iter(automatic));
}

#[gpui::test]
fn a_workspace_that_closed_opens_again_on_the_same_tab(cx: &mut TestAppContext) {
    let (app, tabs) = open_afar(cx);
    let order = tabs.read_with(cx, |tabs, _| tabs.order().to_vec());

    disconnect(&app, 3600, cx);
    assert_eq!(app.read_with(cx, |app, _| app.selected()), None);
    connect(&app, cx);
    app.update(cx, |app, cx| app.select(workspace_id(101), cx));
    let again = cx.new(|cx| TabsModel::new(workspace_id(101), app.clone(), cx));

    for tabs in [tabs, again] {
        assert_eq!(
            in_front(&tabs, cx),
            (Some(tab(2)), Some(Message::text("not sent yet")))
        );
        assert_eq!(tabs.read_with(cx, |tabs, _| tabs.order().to_vec()), order);
    }
}
