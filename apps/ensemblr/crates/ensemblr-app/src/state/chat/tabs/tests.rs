//! The chat tabs across an Environment switch, and while their Machine is
//! away.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::{FileRef, SessionState, SessionSummary, SocketDial, WorkspacesEvent};
use ensemblr_core::message::Message;
use ensemblr_core::terminal::TerminalKind;
use ensemblr_core::{HarnessId, Lifecycle, RepoPath, SessionId};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::json;

use super::TabsModel;
use crate::command::failures::FailureCommand;
use crate::model::chat::TabKey;
use crate::model::chat::draft::Draft;
use crate::model::dock::testing::{facts, terminal};
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::tests::{Remote, remote, remote_session};
use crate::state::app::{AppState, Feed};
use crate::state::chat::composer::ComposerEvent;
use crate::state::chat::timeline::tests::{feed, view};
use crate::state::dock::DockState;
use crate::state::environments::Slot;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use crate::state::layout::Layout;
use crate::state::review::code_doc::CodeDoc;
use crate::state::review::{Preview, ReviewState};
use crate::ui::dock::DockView;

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

/// Gives the other Environment of `remote` a route to a second fake daemon
/// holding the same Workspace and Session, the first one still up, and waits
/// until `cx`'s app follows it.
///
/// Returns the second daemon.
fn redial(remote: &Remote, cx: &mut TestAppContext) -> FakeDaemon {
    let next = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            let mut answer = subscribed(
                &json!([project(1, "ensemblr")]),
                &json!([workspace(2, 1, "Theirs")]),
            );
            answer["ok"]["sessions"] = json!([SessionSummary::new(
                remote_session(),
                workspace_id(2),
                HarnessId::ClaudeCode,
                None,
                SessionState::Idle,
            )]);
            answer
        }
        _ => done(),
    });
    let route = std::sync::Arc::new(SocketDial {
        socket: next.socket().to_path_buf(),
    });
    remote.app.update(cx, |app, cx| {
        app.environments.others[0].dial = Some(route);
        app.reconnect_environment(Slot::Other(0), cx);
    });
    wait_until(cx, |cx| {
        remote
            .app
            .read_with(cx, |app, _| app.holder_ready(workspace_id(2)))
    });
    next
}

/// Whether `daemon` was asked to follow the review of a Workspace.
fn reviewed(daemon: &FakeDaemon) -> bool {
    daemon
        .requests("review")
        .iter()
        .any(|request| request.to_string().contains("subscribe_review"))
}

/// Checks through `cx` that the open transcript is read from the new daemon,
/// its tab and unsent text kept.
#[gpui::test]
fn an_open_transcript_follows_the_environments_new_client(cx: &mut TestAppContext) {
    let remote = remote(cx);
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(2), remote.app.clone(), cx));
    tabs.update(cx, |tabs, cx| {
        tabs.activate(TabKey::Session(remote_session()), cx);
    });
    wait_until(cx, |_| {
        !remote.other.requests("subscribe_session").is_empty()
    });

    remote.app.update(cx, |app, _| {
        let draft = Draft {
            message: Message::text("not sent yet"),
            ..Draft::default()
        };
        app.chat_mut()
            .drafts
            .insert(TabKey::Session(remote_session()), draft);
    });
    let before = in_front(&tabs, cx);
    let shown = |cx: &mut TestAppContext| {
        tabs.read_with(cx, |tabs, _| tabs.timeline().map(Entity::entity_id))
    };
    let timeline = shown(cx);

    let next = redial(&remote, cx);

    wait_until(cx, |_| !next.requests("subscribe_session").is_empty());
    assert_eq!(next.requests("subscribe_session").len(), 1);
    assert_eq!(in_front(&tabs, cx), before, "the same tab and unsent text");
    assert_eq!(shown(cx), timeline, "the same transcript");
}

/// Checks through `cx` that the review feeds open on the new daemon.
#[gpui::test]
fn the_review_panel_follows_the_environments_new_client(cx: &mut TestAppContext) {
    let remote = remote(cx);
    let _review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    wait_until(cx, |_| reviewed(&remote.other));

    let next = redial(&remote, cx);

    wait_until(cx, |_| reviewed(&next));
}

/// Checks through `cx` that the dock follows the same terminal anew.
#[gpui::test]
fn the_dock_follows_the_environments_new_client(cx: &mut TestAppContext) {
    let remote = remote(cx);
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let window = cx.add_window(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let layout = cx.new(|_| Layout::in_memory());
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(2), true), cx);
    });
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    remote.app.update(cx, |app, cx| {
        app.set_dock(Some(facts(workspace_id(2), vec![shell])), cx);
    });
    let dock =
        cx.new(|cx| DockState::new(remote.app.clone(), layout.clone(), Some(window.into()), cx));
    let shown =
        |cx: &mut TestAppContext| dock.read_with(cx, |dock, _| dock.shown().map(Entity::entity_id));
    let before = shown(cx).expect("the Shell on screen");

    let terminal = |cx: &mut TestAppContext| {
        dock.read_with(cx, |dock, cx| {
            dock.shown().map(|model| model.read(cx).terminal())
        })
    };
    let which = terminal(cx);

    let _next = redial(&remote, cx);
    cx.run_until_parked();

    assert_ne!(shown(cx).expect("the Shell still on screen"), before);
    assert_eq!(terminal(cx), which, "the same terminal");
}

/// Checks through `cx` that the terminal in use keeps the keyboard.
///
/// The own Environment is Ready first: with none Ready the dock hides its
/// terminal while the other one redials.
#[gpui::test]
fn a_focused_terminal_keeps_the_keyboard_on_the_environments_new_client(cx: &mut TestAppContext) {
    let remote = remote(cx);
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let window = cx.add_window(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    let layout = cx.new(|_| Layout::in_memory());
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(2), true), cx);
    });
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    remote.app.update(cx, |app, cx| {
        app.set_dock(Some(facts(workspace_id(2), vec![shell])), cx);
    });
    let view = window
        .update(cx, |_, window, cx| {
            cx.new(|cx| DockView::new(remote.app.clone(), layout.clone(), window, cx))
        })
        .unwrap();
    let on_screen = |cx: &mut TestAppContext| {
        view.read_with(cx, |view, _| view.terminal().cloned())
            .expect("the Shell on screen")
    };
    let before = on_screen(cx);
    window
        .update(cx, |_, window, cx| {
            before.update(cx, |terminal, cx| terminal.focus(window, cx));
        })
        .unwrap();
    assert!(
        window
            .update(cx, |_, window, cx| before.read(cx).is_focused(window))
            .unwrap(),
        "the keyboard starts in the terminal"
    );
    wait_until(cx, |cx| {
        remote
            .app
            .read_with(cx, |app, _| app.environments.own.is_ready())
    });

    let _next = redial(&remote, cx);
    cx.run_until_parked();

    let after = on_screen(cx);
    assert_ne!(after, before);
    let focused = window.update(cx, |_, window, cx| after.read(cx).is_focused(window));
    assert!(focused.unwrap(), "the keyboard stays with the terminal");
}

/// Checks through `cx` that feeds and a document move to the next client after
/// a spell with none.
#[gpui::test]
fn a_spell_with_no_client_still_moves_the_open_reads_to_the_next(cx: &mut TestAppContext) {
    let remote = remote(cx);
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let layout = cx.new(|_| Layout::in_memory());
    let review =
        cx.new(|cx| ReviewState::new(remote.app.clone(), cx).laid_out_by(layout.clone(), cx));
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    let preview = Preview::File {
        worktree: None,
        workspace: workspace_id(2),
        file: FileRef::Workspace {
            path: RepoPath::parse("redialled.rs").unwrap(),
        },
    };
    let _doc = cx.new(|cx| CodeDoc::new(review.clone(), preview, cx));
    wait_until(cx, |_| reviewed(&remote.other) && read(&remote.other));
    remote.app.update(cx, |app, cx| {
        app.environments.others[0].client = None;
        cx.notify();
    });
    layout.update(cx, |_, cx| cx.notify());
    review.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();

    let next = redial(&remote, cx);

    wait_until(cx, |_| reviewed(&next));
    wait_until(cx, |_| read(&next));
}

/// Whether `daemon` was asked about the file `redialled.rs`.
fn read(daemon: &FakeDaemon) -> bool {
    daemon
        .requests("review")
        .iter()
        .any(|request| request.to_string().contains("redialled.rs"))
}

/// Checks through `cx` that an open document reads from the new daemon.
#[gpui::test]
fn an_open_code_document_reads_through_the_environments_new_client(cx: &mut TestAppContext) {
    let remote = remote(cx);
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    let preview = Preview::File {
        worktree: None,
        workspace: workspace_id(2),
        file: FileRef::Workspace {
            path: RepoPath::parse("redialled.rs").unwrap(),
        },
    };
    let _doc = cx.new(|cx| CodeDoc::new(review.clone(), preview, cx));
    wait_until(cx, |_| read(&remote.other));

    let next = redial(&remote, cx);

    wait_until(cx, |_| read(&next));
}
