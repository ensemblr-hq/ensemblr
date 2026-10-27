use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::{ClientError, WorkspacesEvent};
use ensemblr_core::Lifecycle;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::{AppState, Feed};
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::model::{Connection, View};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

fn places(socket: &std::path::Path) -> Places {
    let dir = std::env::temp_dir().join("ensemblr-app-test-places");
    Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: socket.to_path_buf(),
    }
}

fn offline(cx: &mut TestAppContext) -> Entity<AppState> {
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: (1..=10)
                    .map(|n| workspace(n, 1, &format!("Workspace {n}")))
                    .collect(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    app
}

#[gpui::test]
fn switching_back_keeps_the_cached_workspace_model(cx: &mut TestAppContext) {
    let app = offline(cx);

    let first = app.update(cx, |app, cx| {
        app.select(workspace_id(1), cx);
        app.model(workspace_id(1)).unwrap().entity_id()
    });
    app.update(cx, |app, cx| app.select(workspace_id(2), cx));
    let again = app.update(cx, |app, cx| {
        app.select(workspace_id(1), cx);
        app.model(workspace_id(1)).unwrap().entity_id()
    });

    assert_eq!(first, again);
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Workspace);
}

#[gpui::test]
fn selected_workspace_detail_changes_notify_the_app(cx: &mut TestAppContext) {
    let app = offline(cx);
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    cx.run_until_parked();
    let model = app.read_with(cx, |app, _| app.model(workspace_id(1)).unwrap().clone());
    let notifications = Rc::new(Cell::new(0));
    let counted = Rc::clone(&notifications);
    let _watch = cx.update(|cx| cx.observe(&app, move |_, _| counted.set(counted.get() + 1)));

    model.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();

    assert_eq!(notifications.get(), 1);
}

#[gpui::test]
fn the_cache_lets_the_least_recent_workspace_go(cx: &mut TestAppContext) {
    let app = offline(cx);
    app.update(cx, |app, cx| {
        for n in 1..=9 {
            app.select(workspace_id(n), cx);
        }
    });

    app.read_with(cx, |app, _| {
        assert!(app.model(workspace_id(1)).is_none());
        assert!(app.model(workspace_id(9)).is_some());
    });
}

#[gpui::test]
fn a_deleted_workspace_leaves_the_selection(cx: &mut TestAppContext) {
    let app = offline(cx);
    app.update(cx, |app, cx| {
        app.select(workspace_id(3), cx);
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceRemoved(workspace_id(3))),
            cx,
        );
    });

    app.read_with(cx, |app, _| {
        assert_eq!(app.selected(), None);
        assert!(app.model(workspace_id(3)).is_none());
    });
}

#[gpui::test]
fn archiving_the_selected_workspace_leaves_the_selection(cx: &mut TestAppContext) {
    let app = offline(cx);
    let mut archived = workspace(3, 1, "Workspace 3");
    archived.lifecycle = Lifecycle::Archived;
    app.update(cx, |app, cx| {
        app.select(workspace_id(3), cx);
        app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(archived)), cx);
    });

    app.read_with(cx, |app, _| {
        assert_eq!(app.selected(), None, "the welcome screen shows again");
        assert_eq!(app.view(), View::Workspace);
    });
}

#[test]
fn a_failure_says_whether_waiting_helps() {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::Unreachable {
        socket: PathBuf::from("/run/user/1000/ensemblr-next/daemon.sock"),
        source: std::io::Error::from(std::io::ErrorKind::ConnectionRefused),
    }));
    assert_eq!(app.connection(), Connection::Unreachable);
    app.fold(Feed::Failed(ClientError::Incompatible {
        daemon: 1,
        reason: "protocol_mismatch".to_owned(),
    }));
    assert_eq!(app.connection(), Connection::Incompatible);
}

/// The summaries the fake starts from: one Project and `names`.
fn summaries(names: &[(u128, &str)]) -> Value {
    let workspaces: Vec<Value> = names
        .iter()
        .map(|(n, name)| serde_json::to_value(workspace(*n, 1, name)).unwrap())
        .collect();
    subscribed(
        &json!([serde_json::to_value(project(1, "ensemblr")).unwrap()]),
        &json!(workspaces),
    )
}

#[gpui::test]
fn a_dropped_connection_resubscribes_and_starts_over(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let answered = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
    let count = std::sync::Arc::clone(&answered);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            let first = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0;
            if first {
                summaries(&[(1, "Before")])
            } else {
                summaries(&[(1, "Before"), (2, "After")])
            }
        }
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let places = places(fake.socket());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));

    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().workspaces().count() == 1)
    });
    assert_eq!(
        app.read_with(cx, |app, _| app.connection()),
        Connection::Ready
    );
    fake.drop_connections();

    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().workspaces().count() == 2)
    });
    assert_eq!(fake.requests("subscribe_workspaces").len(), 2);
    assert_eq!(
        app.read_with(cx, |app, _| app.connection()),
        Connection::Ready
    );
}

#[gpui::test]
fn settings_cover_the_view_under_them_and_back_returns_to_it(cx: &mut TestAppContext) {
    use crate::model::settings::Route;

    let app = offline(cx);
    app.update(cx, |app, cx| {
        app.select(workspace_id(1), cx);
        app.show(View::Board, cx);
        app.show(View::Settings(Route::default()), cx);
    });
    app.read_with(cx, |app, _| {
        assert_eq!(app.view(), View::Settings(Route::default()));
        assert_eq!(app.target(), None);
    });

    app.update(cx, AppState::back);
    app.read_with(cx, |app, _| {
        assert_eq!(app.view(), View::Board);
        assert_eq!(app.target(), Some(workspace_id(1)));
    });
}
