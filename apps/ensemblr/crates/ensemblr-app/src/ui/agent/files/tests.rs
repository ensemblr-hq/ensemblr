//! Builder C's views against the Main window and a fake daemon: the
//! prompt's Restore item follows the command table, and a folder outside
//! the Workspace is offered to link instead of attached.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::paths::Places;
use ensemblr_core::{HarnessId, SessionId};
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::{RestorePoint, link_offer, why_not};
use crate::model::agent::files::Blocked;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::agent::files::{attach_folders, files, link};
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::layout::Layout;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::main_window::MainWindow;
use crate::ui::snapshots::fixtures;

/// A fake daemon with Workspace 1 of Project 1 and no Session, answering
/// what `respond` takes and `done` to the rest.
fn fake(respond: impl Fn(&Value) -> Option<Value> + Send + Sync + 'static) -> FakeDaemon {
    let workspaces = json!([serde_json::to_value(workspace(1, 1, "One")).unwrap()]);
    let projects = json!([serde_json::to_value(project(1, "ensemblr")).unwrap()]);
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => json!({"ok": {
            "type": "workspaces_subscribed",
            "projects": projects,
            "workspaces": workspaces,
            "sessions": [],
            "harnesses": [],
        }}),
        _ => respond(request).unwrap_or_else(done),
    })
}

/// The app connected to `fake`, Workspace 1 selected; the runtime its
/// client runs on.
fn connected(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, tokio::runtime::Runtime) {
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let dir = std::env::temp_dir().join("ensemblr-app-test-files-places");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().workspaces().count() == 1)
    });
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    (app, runtime)
}

/// `app`'s chat tabs in a window under gpui-component's root.
fn window<'a>(
    app: &Entity<AppState>,
    cx: &'a mut TestAppContext,
) -> (Entity<ChatTabsView>, &'a mut VisualTestContext) {
    let app = app.clone();
    let made: Rc<RefCell<Option<Entity<ChatTabsView>>>> = Rc::default();
    let kept = Rc::clone(&made);
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let layout = cx.new(|_| Layout::in_memory());
        let chat = cx.new(|cx| ChatTabsView::new(app, &layout, cx));
        *kept.borrow_mut() = Some(chat.clone());
        gpui::base::Root::new(chat, window, cx)
    });
    cx.run_until_parked();
    let chat = made.borrow_mut().take().unwrap();
    (chat, cx)
}

/// Runs the window until `done` holds, as the fake answers in real time.
fn settle(cx: &mut VisualTestContext, mut done: impl FnMut(&mut VisualTestContext) -> bool) {
    let started = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(10),
            "the window never got there"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The selected Workspace's one Session, in `state`.
fn selected_session(state: SessionState) -> SessionSummary {
    let workspace = workspace_id(1);
    SessionSummary::new(
        SessionId::from_uuid(workspace.uuid()),
        workspace,
        HarnessId::ClaudeCode,
        None,
        state,
    )
}

#[gpui::test]
fn restore_is_disabled_while_a_turn_runs(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let mut state = fixtures::crowded();
    state.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![
        selected_session(SessionState::Running),
    ])));
    let app = cx.new(|_| state);
    let layout = cx.new(|_| Layout::in_memory());
    let chrome = ensemblr_ui::title_bar::Chrome::Linux {
        controls: gpui::WindowControls::default(),
        decorated: false,
    };
    let (_, window) = cx.add_window_view(|window, cx| {
        MainWindow::new(app.clone(), layout.clone(), chrome, window, cx)
    });
    window.update(|window, _| window.activate_window());
    window.run_until_parked();
    let point = RestorePoint {
        workspace: workspace_id(1),
        turn: TurnId::from_uuid(uuid::Uuid::from_u128(7)),
    };

    let running = window.update(|window, cx| why_not(point, window, cx));
    app.update(window, |app, cx| {
        app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![
            selected_session(SessionState::Idle),
        ])));
        cx.notify();
    });
    window.run_until_parked();
    let idle = window.update(|window, cx| why_not(point, window, cx));

    assert_eq!(running, Some(Blocked::TurnsRunning));
    assert_eq!(idle, None);
}

#[gpui::test]
fn a_folder_outside_the_workspace_offers_link_directory(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let outside = PathBuf::from("/srv/ensemblr-test/sibling");
    let fake = fake(|request| {
        (request["chat_tab"] == "store_attachment").then(|| {
            json!({"err": {"code": "attachment", "problem": {
                "problem": "folder_outside_workspace",
                "path": request["source"]["path"],
            }}})
        })
    });
    let (app, _runtime) = connected(&fake, cx);
    let (chat, cx) = window(&app, cx);
    let composer = cx
        .update(|_, cx| chat.read(cx).current()?.read(cx).composer().cloned())
        .unwrap();
    let tab = cx.update(|_, cx| composer.read(cx).tab());

    cx.update(|window, cx| attach_folders(&composer, vec![outside.clone()], window, cx));
    settle(cx, |cx| {
        cx.update(|_, cx| files(cx).and_then(|files| files.offer(tab)).is_some())
    });
    let offered = cx.update(|_, cx| files(cx).and_then(|files| files.offer(tab)).cloned());
    let shown = cx.update(|_, cx| link_offer(&composer, cx).is_some());
    cx.update(|window, cx| link(&composer, vec![outside.clone()], window, cx));
    cx.run_until_parked();
    let linked = cx.update(|_, cx| composer.read(cx).draft(cx).linked);
    let still = cx.update(|_, cx| files(cx).and_then(|files| files.offer(tab)).is_some());

    assert_eq!(offered.as_ref(), Some(&outside));
    assert!(shown, "the offer shows over the field");
    assert_eq!(linked, std::slice::from_ref(&outside), "the draft links it");
    assert!(!still, "linking it takes the offer away");
    let stored = fake
        .requests("chat_tab")
        .into_iter()
        .filter(|request| request["chat_tab"] == "store_attachment")
        .count();
    assert_eq!(stored, 1, "nothing else was attached");
}
