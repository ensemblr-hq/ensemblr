use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use ensemblr_client::{ClientError, SocketDial, WorkspacesEvent};
use ensemblr_core::Lifecycle;
use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::{AppState, Feed};
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::model::{Connection, View};
use crate::runtime::{self, Io};
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};

/// Returns the places of an app that dials `socket`, in the scratch folder
/// the tests share.
pub(crate) fn places(socket: &std::path::Path) -> Places {
    places_in("ensemblr-app-test-places", socket)
}

/// Returns the places of an app that dials `socket`, under `dir`: a folder's
/// name in the temporary directory, or an absolute path. A test whose saved
/// Environments must be its own names one of its own.
pub(crate) fn places_in(dir: impl AsRef<std::path::Path>, socket: &std::path::Path) -> Places {
    let dir = std::env::temp_dir().join(dir);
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
        socket: PathBuf::from("/run/user/1000/ensemblr/daemon.sock"),
        source: std::io::Error::from(std::io::ErrorKind::ConnectionRefused),
    }));
    assert_eq!(app.connection(), Connection::Unreachable);
    app.fold(Feed::Failed(ClientError::Incompatible {
        daemon: 1,
        reason: "protocol_mismatch".to_owned(),
    }));
    assert_eq!(app.connection(), Connection::Incompatible);
}

#[test]
fn only_the_refusal_of_an_app_an_agent_started_quits_it() {
    assert!(super::fold::quits(&Feed::Failed(ClientError::AgentProcess)));
    assert!(!super::fold::quits(&Feed::Failed(
        ClientError::Incompatible {
            daemon: 1,
            reason: "protocol_mismatch".to_owned(),
        }
    )));
    assert!(!super::fold::quits(&Feed::Failed(
        ClientError::Disconnected
    )));
}

#[test]
fn a_refusal_on_the_same_version_is_not_a_reason_to_update() {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::Incompatible {
        daemon: ensemblr_client::PROTOCOL_VERSION,
        reason: "not_a_client".to_owned(),
    }));
    assert_eq!(app.connection(), Connection::Unreachable);
}

#[test]
fn a_fleet_route_on_another_version_needs_an_update() {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(ClientError::Unroutable(
        ensemblr_client::DialError::Fleet {
            target: "fleet://Mini".to_owned(),
            failure: ensemblr_client::TunnelFailure::FleetVersion { ours: 2, theirs: 1 },
        },
    )));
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

#[gpui::test]
fn a_second_environment_follows_its_own_daemon_and_keeps_its_own_store_apart(
    cx: &mut TestAppContext,
) {
    FakeDaemon::allow(cx);
    let own = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => summaries(&[(1, "Mine")]),
        _ => done(),
    });
    let other = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => summaries(&[(2, "Theirs"), (3, "Also theirs")]),
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let places = places(own.socket());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let env = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(77));
    let route = std::sync::Arc::new(SocketDial {
        socket: other.socket().to_path_buf(),
    });
    app.update(cx, |app, cx| app.add_dialed(env, "the server", route, cx));

    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.environments.others[0].store.workspaces().count() == 2
                && app.environments.own.store.workspaces().count() == 1
        })
    });
    app.read_with(cx, |app, _| {
        assert_eq!(
            app.environments.own.store.workspaces().count(),
            1,
            "the own store holds the own Workspaces only"
        );
        assert_eq!(
            app.store().workspaces().count(),
            3,
            "the views read both Environments together"
        );
        assert_eq!(app.environments.others[0].connection, Connection::Ready);
        assert_eq!(app.key(workspace_id(2)).env, env);
        assert_eq!(app.key(workspace_id(1)).env, app.environments.own_key());
        assert!(app.client_of(app.key(workspace_id(2))).is_some());
    });
}

/// An app on a fake own daemon, with a second Environment on a fake of its
/// own whose Workspace 2 holds [`remote_session`].
pub(crate) struct Remote {
    /// The own Environment's daemon: it holds Workspace 1 only.
    pub(crate) own: FakeDaemon,
    /// The other Environment's daemon: it holds Workspace 2 and its Session.
    pub(crate) other: FakeDaemon,
    /// The app following both.
    pub(crate) app: Entity<AppState>,
    _runtime: tokio::runtime::Runtime,
}

/// The Session of Workspace 2, on the other Environment.
pub(crate) fn remote_session() -> ensemblr_core::SessionId {
    ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(9))
}

/// Starts two fake daemons and an app that follows both.
pub(crate) fn remote(cx: &mut TestAppContext) -> Remote {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::HarnessId;

    FakeDaemon::allow(cx);
    let own = FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => summaries(&[(1, "Mine")]),
        _ => done(),
    });
    let session = SessionSummary::new(
        remote_session(),
        workspace_id(2),
        HarnessId::ClaudeCode,
        None,
        SessionState::Idle,
    );
    let other = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            let mut answer = summaries(&[(2, "Theirs")]);
            answer["ok"]["sessions"] = json!([serde_json::to_value(&session).unwrap()]);
            answer
        }
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places(own.socket()), cx));
    let env = ensemblr_core::EnvironmentId::from_uuid(uuid::Uuid::from_u128(77));
    let route = std::sync::Arc::new(SocketDial {
        socket: other.socket().to_path_buf(),
    });
    app.update(cx, |app, cx| app.add_dialed(env, "the server", route, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.environments.others[0].store.workspaces().count() == 1
                && app.store().sessions.contains_key(&remote_session())
        })
    });
    Remote {
        own,
        other,
        app,
        _runtime: runtime,
    }
}

#[gpui::test]
fn a_remote_workspaces_session_follows_its_timeline_through_the_environment_that_holds_it(
    cx: &mut TestAppContext,
) {
    use crate::model::chat::TabKey;
    use crate::state::chat::tabs::TabsModel;

    let remote = remote(cx);
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(2), remote.app.clone(), cx));
    tabs.update(cx, |tabs, cx| {
        tabs.activate(TabKey::Session(remote_session()), cx);
    });

    wait_until(cx, |_| {
        !remote.other.requests("subscribe_session").is_empty()
    });
    assert!(
        remote.own.requests("subscribe_session").is_empty(),
        "the own daemon knows no Session of another Environment"
    );
}

#[gpui::test]
fn a_terminal_started_in_a_remote_workspace_is_asked_of_the_environment_that_holds_it(
    cx: &mut TestAppContext,
) {
    use crate::state::dock::{After, start};
    use crate::state::layout::Layout;

    let remote = remote(cx);
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let window = cx.add_window(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });

    cx.update(|cx| {
        start(
            &remote.app,
            &layout,
            workspace_id(2),
            ensemblr_client::StartTerminal::Shell,
            After::Nothing,
            window.into(),
            cx,
        );
    });

    wait_until(cx, |_| !remote.other.requests("terminal").is_empty());
    assert!(
        remote.own.requests("terminal").is_empty(),
        "the own daemon holds no terminal of another Environment's Workspace"
    );
}

#[gpui::test]
fn a_review_action_on_a_remote_workspace_is_asked_of_the_environment_that_holds_it(
    cx: &mut TestAppContext,
) {
    use crate::state::review::ReviewState;

    let remote = remote(cx);
    let review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    // Following the Workspace's diff and review asks the holder too.
    wait_until(cx, |_| {
        remote
            .other
            .requests("review")
            .iter()
            .any(|request| request.to_string().contains("subscribe_review"))
    });
    review.update(cx, ReviewState::report_visibility);

    wait_until(cx, |_| {
        remote
            .other
            .requests("review")
            .iter()
            .any(|request| request.to_string().contains("app_visibility"))
    });
    // A review action runs through `call`, on the shown Workspace's client.
    let _pushing = review.update(cx, |review, cx| {
        review.call(
            |client, workspace| async move { client.push(workspace).await },
            cx,
        )
    });
    wait_until(cx, |_| {
        remote
            .other
            .requests("review")
            .iter()
            .any(|request| request.to_string().contains("\"push\""))
    });
    assert!(
        remote.own.requests("review").is_empty(),
        "the own daemon knows no Workspace of another Environment"
    );
}

/// How many requests of `kind` the fake holds whose text contains `needle`.
fn counted(daemon: &FakeDaemon, kind: &str, needle: &str) -> usize {
    daemon
        .requests(kind)
        .iter()
        .filter(|request| request.to_string().contains(needle))
        .count()
}

#[gpui::test]
fn the_checks_feed_follows_the_tab_on_screen(cx: &mut TestAppContext) {
    use crate::model::review::PanelTab;
    use crate::state::review::ReviewState;

    let remote = remote(cx);
    let review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    wait_until(cx, |_| {
        counted(&remote.other, "review", "subscribe_checks") > 0
    });
    let subscribed_with = |daemon: &FakeDaemon| {
        daemon
            .requests("review")
            .into_iter()
            .find(|request| request.to_string().contains("subscribe_checks"))
            .and_then(|request| request.pointer("/want").cloned())
    };
    assert_eq!(
        subscribed_with(&remote.other),
        Some(json!({"threads": false, "deployment": false})),
        "the panel opens on Agents, which shows only the band"
    );

    review.update(cx, |review, cx| {
        review.show_tab(PanelTab::Changes, gpui::px(320.), cx);
    });
    wait_until(cx, |_| {
        counted(&remote.other, "review", "set_checks_want") == 1
    });
    review.update(cx, |review, cx| {
        review.show_tab(PanelTab::Checks, gpui::px(320.), cx);
    });
    wait_until(cx, |_| {
        counted(&remote.other, "review", "set_checks_want") == 2
    });
    review.update(cx, |review, cx| {
        review.show_tab(PanelTab::Agents, gpui::px(320.), cx);
    });
    wait_until(cx, |_| {
        counted(&remote.other, "review", "set_checks_want") == 3
    });
    let last = remote
        .other
        .requests("review")
        .into_iter()
        .rfind(|request| request.to_string().contains("set_checks_want"))
        .and_then(|request| request.pointer("/want").cloned());
    assert_eq!(last, Some(json!({"threads": false, "deployment": false})));
    assert_eq!(
        counted(&remote.other, "review", "subscribe_checks"),
        1,
        "a changed want is sent, not a new subscription"
    );
}

#[gpui::test]
fn the_checks_feed_wants_threads_behind_a_diff_and_a_workspace_file(cx: &mut TestAppContext) {
    use crate::state::review::{Preview, ReviewState};
    use ensemblr_client::FileRef;
    use ensemblr_core::review::DiffSource;

    let remote = remote(cx);
    let review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    wait_until(cx, |_| {
        counted(&remote.other, "review", "subscribe_checks") > 0
    });
    let path = ensemblr_core::RepoPath::parse("src/lib.rs").expect("a repository path");
    let diff = Preview::Diff {
        workspace: workspace_id(2),
        source: DiffSource::default(),
        worktree: None,
        path: path.clone(),
    };
    let file = Preview::File {
        workspace: workspace_id(2),
        worktree: None,
        file: FileRef::Workspace { path },
    };
    let fronts = [Some(diff), None, Some(file), None];

    for (sent, front) in fronts.into_iter().enumerate() {
        let threads = front.is_some();
        review.update(cx, |review, cx| review.set_front(front, cx));
        wait_until(cx, |_| {
            counted(&remote.other, "review", "set_checks_want") == sent + 1
        });
        let last = remote
            .other
            .requests("review")
            .into_iter()
            .rfind(|request| request.to_string().contains("set_checks_want"))
            .and_then(|request| request.pointer("/want").cloned());
        assert_eq!(last, Some(json!({"threads": threads, "deployment": false})));
    }
}

#[gpui::test]
fn the_daemon_hears_of_activation_deactivation_and_a_workspace_switch_once_each(
    cx: &mut TestAppContext,
) {
    use crate::state::review::ReviewState;

    let remote = remote(cx);
    let review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    wait_until(cx, |_| {
        counted(&remote.other, "review", "\"active\":false") == 1
    });

    remote
        .app
        .update(cx, |app, cx| app.set_window_active(true, cx));
    review.update(cx, ReviewState::report_visibility);
    review.update(cx, ReviewState::report_visibility);
    wait_until(cx, |_| {
        counted(&remote.other, "review", "\"active\":true") == 1
    });

    remote
        .app
        .update(cx, |app, cx| app.set_window_active(false, cx));
    review.update(cx, ReviewState::report_visibility);
    wait_until(cx, |_| {
        counted(&remote.other, "review", "\"active\":false") == 2
    });

    remote
        .app
        .update(cx, |app, cx| app.set_window_active(true, cx));
    review.update(cx, ReviewState::report_visibility);
    wait_until(cx, |_| {
        counted(&remote.other, "review", "\"active\":true") == 2
    });
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(1), cx));
    wait_until(cx, |_| counted(&remote.own, "review", "app_visibility") > 0);
}

#[gpui::test]
fn a_remote_sessions_answer_lands_in_the_store_of_the_environment_that_holds_it(
    cx: &mut TestAppContext,
) {
    use ensemblr_client::{SessionState, SessionSummary};
    use ensemblr_core::HarnessId;

    let remote = remote(cx);
    let answer = SessionSummary::new(
        remote_session(),
        workspace_id(2),
        HarnessId::ClaudeCode,
        None,
        SessionState::Running,
    );

    remote
        .app
        .update(cx, |app, cx| app.session_changed(answer, cx));

    remote.app.read_with(cx, |app, _| {
        assert!(
            !app.environments
                .own
                .store
                .sessions
                .contains_key(&remote_session()),
            "the own Store holds no Session of another Environment"
        );
        let held = app.environments.others[0]
            .store
            .sessions
            .get(&remote_session());
        assert_eq!(
            held.map(|summary| summary.state),
            Some(SessionState::Running)
        );
    });
}

#[gpui::test]
fn a_new_subscription_asks_the_own_environment_for_the_fleet_again(cx: &mut TestAppContext) {
    let remote = remote(cx);
    wait_until(cx, |_| !remote.own.requests("fleet").is_empty());
    let asked = remote.own.requests("fleet").len();

    remote.app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: Vec::new(),
                workspaces: Vec::new(),
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });

    // A change made while the subscription was down comes with no flag.
    wait_until(cx, |_| remote.own.requests("fleet").len() > asked);
}

/// A Session of `workspace` in `state`, numbered `n` (which sets its place
/// in the strip: the strip orders by id).
fn session_in(
    n: u128,
    workspace: u128,
    state: ensemblr_client::SessionState,
) -> ensemblr_client::SessionSummary {
    ensemblr_client::SessionSummary::new(
        ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(n)),
        workspace_id(workspace),
        ensemblr_core::HarnessId::ClaudeCode,
        None,
        state,
    )
}

fn tab(n: u128) -> crate::model::chat::TabKey {
    crate::model::chat::TabKey::Session(ensemblr_core::SessionId::from_uuid(uuid::Uuid::from_u128(
        n,
    )))
}

/// Sessions 9 (`remote_session`), 10 and 11 of Workspace 2, the Environment
/// that holds it reporting 10 closed with 10 in front: the tab in front
/// afterwards.
fn front_after_the_holder_closes_the_middle_session(
    cx: &mut TestAppContext,
) -> Option<crate::model::chat::TabKey> {
    use crate::state::chat::tabs::TabsModel;
    use ensemblr_client::SessionState::{Closed, Idle};

    let remote = remote(cx);
    for n in [10, 11] {
        remote.app.update(cx, |app, cx| {
            app.session_changed(session_in(n, 2, Idle), cx);
        });
    }
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(2), remote.app.clone(), cx));
    tabs.update(cx, |tabs, cx| tabs.activate(tab(10), cx));
    assert_eq!(tabs.read_with(cx, |tabs, _| tabs.active()), Some(tab(10)));

    remote.app.update(cx, |app, cx| {
        app.session_changed(session_in(10, 2, Closed), cx);
    });
    cx.run_until_parked();

    tabs.read_with(cx, |tabs, _| {
        assert_eq!(tabs.order(), [tab(9), tab(11)]);
        tabs.active()
    })
}

/// The same on a local Workspace: Sessions 9, 10 and 11 of Workspace 1.
fn front_after_a_local_session_closes(
    cx: &mut TestAppContext,
) -> Option<crate::model::chat::TabKey> {
    use crate::state::chat::tabs::TabsModel;
    use ensemblr_client::SessionState::{Closed, Idle};

    let app = offline(cx);
    for n in [9, 10, 11] {
        app.update(cx, |app, cx| {
            app.session_changed(session_in(n, 1, Idle), cx);
        });
    }
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(1), app.clone(), cx));
    tabs.update(cx, |tabs, cx| tabs.activate(tab(10), cx));

    app.update(cx, |app, cx| {
        app.session_changed(session_in(10, 1, Closed), cx);
    });
    cx.run_until_parked();

    tabs.read_with(cx, |tabs, _| tabs.active())
}

#[gpui::test]
fn a_session_the_holder_closes_hands_the_front_to_its_neighbour_as_a_local_close_does(
    cx: &mut TestAppContext,
) {
    let local = front_after_a_local_session_closes(cx);
    let remote = front_after_the_holder_closes_the_middle_session(cx);

    assert_eq!(local, Some(tab(11)), "a local close opens the next tab");
    assert_eq!(remote, local, "a remote one does the same, not a new chat");
}

#[gpui::test]
fn closing_a_remote_sessions_tab_closes_it_in_the_environment_that_holds_it(
    cx: &mut TestAppContext,
) {
    use crate::state::chat::tabs::TabsModel;

    let remote = remote(cx);
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(2), remote.app.clone(), cx));
    tabs.update(cx, |tabs, cx| tabs.close(tab(9), cx));

    wait_until(cx, |_| !remote.other.requests("close_session").is_empty());
    assert!(
        remote.own.requests("close_session").is_empty(),
        "the own daemon knows no Session of another Environment"
    );
}

/// Verifies through `cx` that a dropped first Session read fills the same tab and keeps its draft.
#[gpui::test]
fn a_dropped_first_session_open_recovers_without_an_update(cx: &mut TestAppContext) {
    use crate::model::chat::{TabKey, draft::Draft};
    use crate::state::chat::tabs::TabsModel;
    use crate::state::fake_daemon::gate;
    use std::sync::atomic::{AtomicUsize, Ordering};

    FakeDaemon::allow(cx);
    let (release, hold) = gate();
    let tries = AtomicUsize::new(0);
    let session = ensemblr_client::SessionSummary::new(
        remote_session(),
        workspace_id(2),
        ensemblr_core::HarnessId::ClaudeCode,
        None,
        ensemblr_client::SessionState::Idle,
    );
    let fake = FakeDaemon::concurrent(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            let mut answer = summaries(&[(2, "Remote")]);
            answer["ok"]["sessions"] = json!([session]);
            answer
        }
        Some("subscribe_session") => {
            if tries.fetch_add(1, Ordering::SeqCst) == 0 {
                hold();
            }
            json!({"ok": {"type": "session_subscribed", "view": {
                "summary": session, "detail": ensemblr_client::SessionDetail::default(),
                "entries": [crate::state::chat::timeline::tests::text(1, "Recovered")],
                "live": [], "earlier": false
            }}})
        }
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store().sessions.contains_key(&remote_session())
        })
    });
    let key = TabKey::Session(remote_session());
    app.update(cx, |app, _| {
        app.chat_mut().drafts.insert(
            key,
            Draft {
                message: ensemblr_core::message::Message::text("Unsent"),
                ..Draft::default()
            },
        );
    });
    let tabs = cx.new(|cx| TabsModel::new(workspace_id(2), app.clone(), cx));
    tabs.update(cx, |tabs, cx| tabs.activate(key, cx));
    let timeline = tabs.read_with(cx, |tabs, _| tabs.timeline().unwrap().clone());
    wait_until(cx, |_| !fake.requests("subscribe_session").is_empty());
    fake.drop_connections();
    release.send(()).unwrap();
    wait_until(cx, |cx| {
        timeline.read_with(cx, |timeline, _| !timeline.rows().is_empty())
    });
    timeline.read_with(cx, |timeline, _| {
        assert_eq!(timeline.rows().len(), 1);
        assert!(
            matches!(&timeline.rows()[0], crate::model::chat::timeline::Row::Entry(row)
            if row.entry.seq.0 == 1 && matches!(&row.entry.kind,
                ensemblr_core::timeline::EntryKind::Text { text, .. } if text == "Recovered"))
        );
    });
    tabs.read_with(cx, |tabs, cx| {
        assert_eq!(tabs.active(), Some(key));
        assert_eq!(tabs.timeline().unwrap().entity_id(), timeline.entity_id());
        assert_eq!(
            tabs.composer().unwrap().read(cx).draft(cx).message.text,
            "Unsent"
        );
    });
    assert!(fake.requests("subscribe_workspaces").len() >= 2);
    assert_eq!(fake.requests("subscribe_session").len(), 2);
}
