//! Builder C's views against the Main window and a fake daemon: the
//! prompt's Restore item follows the command table, and a folder outside
//! the Workspace is offered to link instead of attached.

use std::path::PathBuf;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::{HarnessId, SessionId};
use gpui::{AppContext as _, TestAppContext};
use serde_json::json;

use super::{RestorePoint, link_offer, why_not};
use crate::model::agent::files::Blocked;
use crate::model::workspaces::testing::workspace_id;
use crate::state::agent::files::{attach_folders, files, link};
use crate::state::app::Feed;
use crate::state::fake_daemon::FakeDaemon;
use crate::state::layout::Layout;
use crate::ui::chat::view::tests::{connected, fake, settle, window};
use crate::ui::main_window::MainWindow;
use crate::ui::snapshots::fixtures;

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
    let fake = fake(Vec::new(), |request| {
        (request["chat_tab"] == "store_attachment").then(|| {
            json!({"err": {"code": "attachment", "problem": {
                "problem": "folder_outside_workspace",
                "path": request["source"]["path"],
            }}})
        })
    });
    let (app, _runtime) = connected(&fake, 0, cx);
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
