//! Settings › Scripts' empty state makes a Workspace and stays: the pane
//! writes to the new Workspace, the app stays on Settings, and a refusal
//! is said under the button. The sidebar's New workspace still opens the
//! one it makes.

use ensemblr_core::paths::Places;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::ScriptsPane;
use crate::model::View;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use crate::state::repo_settings::RepoSettings;

/// The Project whose create the daemon refuses.
const REFUSED: u128 = 3;

fn to_json<T: serde::Serialize>(value: T) -> Value {
    serde_json::to_value(value).expect("it serialises")
}

/// A daemon with Projects 1 to 3 and no Workspaces; it makes Workspace `n`
/// in Project `n`, except in [`REFUSED`].
fn daemon() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!(
                (1..=REFUSED)
                    .map(|n| to_json(project(n, "concierge")))
                    .collect::<Vec<_>>()
            ),
            &json!([]),
        ),
        Some("create_workspace") => (1..=REFUSED)
            .find(|n| request["project"] == to_json(project_id(*n)))
            .filter(|n| *n != REFUSED)
            .map_or_else(
                || json!({"err": {"code": "unsupported"}}),
                |n| {
                    json!({"ok": {
                        "type": "workspace",
                        "summary": to_json(workspace(n, n, "scripts")),
                        "notices": [],
                    }})
                },
            ),
        _ => done(),
    })
}

/// An app on `fake`, on Settings › Scripts for `project`, with the pane in
/// a window.
fn on_scripts<'a>(
    fake: &FakeDaemon,
    project: u128,
    cx: &'a mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<ScriptsPane>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    FakeDaemon::allow(cx);
    let dir = std::env::temp_dir().join("ensemblr-app-test-scripts");
    let places = Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = runtime::start().expect("the runtime starts");
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store().project(project_id(project)).is_some()
        })
    });
    cx.update(ensemblr_ui::theme::init);
    let route = Route {
        pane: Pane::RepoScripts,
        project: Some(project_id(project)),
    };
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
    let state = cx.new(|cx| RepoSettings::new(app.clone(), Some(project_id(project)), cx));
    let (pane, cx) = cx.add_window_view(|window, cx| ScriptsPane::new(state, window, cx));
    (app, pane, cx, runtime)
}

#[gpui::test]
fn the_empty_state_writes_to_the_workspace_it_makes_and_stays(cx: &mut TestAppContext) {
    let fake = daemon();
    let (app, pane, cx, _runtime) = on_scripts(&fake, 1, cx);
    let shown = app.read_with(cx, |app, _| app.view());

    pane.update_in(cx, ScriptsPane::create_workspace);
    let target =
        |cx: &mut VisualTestContext| pane.read_with(cx, |pane, cx| pane.state.read(cx).workspace());
    let started = std::time::Instant::now();
    while target(cx).is_none() {
        assert!(
            started.elapsed().as_secs() < 10,
            "the pane never wrote to it"
        );
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    assert_eq!(target(cx), Some(workspace_id(1)));
    app.read_with(cx, |app, _| {
        assert_eq!(app.view(), shown);
        assert_eq!(app.target(), None);
    });
    pane.read_with(cx, |pane, _| assert_eq!(pane.create_failed, None));
}

#[gpui::test]
fn a_refused_create_is_said_under_the_button(cx: &mut TestAppContext) {
    let fake = daemon();
    let (app, pane, cx, _runtime) = on_scripts(&fake, REFUSED, cx);

    pane.update_in(cx, ScriptsPane::create_workspace);
    let started = std::time::Instant::now();
    while pane.read_with(cx, |pane, _| pane.create_failed.is_none()) {
        assert!(started.elapsed().as_secs() < 10, "the refusal never came");
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    pane.read_with(cx, |pane, cx| {
        assert_eq!(pane.state.read(cx).workspace(), None);
    });
    // The button is live again once the Project takes another.
    let started = std::time::Instant::now();
    while app.read_with(cx, |app, _| app.is_creating(project_id(REFUSED))) {
        assert!(started.elapsed().as_secs() < 10, "the button stayed off");
        // The Project takes another after a spacing timer, which only the
        // test clock's advance fires.
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

#[gpui::test]
fn the_sidebars_new_workspace_still_opens_it(cx: &mut TestAppContext) {
    let fake = daemon();
    let (app, _pane, cx, _runtime) = on_scripts(&fake, 2, cx);

    app.update(cx, |app, cx| {
        app.create_workspace(project_id(2), None, cx).detach();
    });
    let started = std::time::Instant::now();
    while app.read_with(cx, |app, _| app.target()).is_none() {
        assert!(started.elapsed().as_secs() < 10, "it never opened");
        cx.run_until_parked();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    app.read_with(cx, |app, _| {
        assert_eq!(app.target(), Some(workspace_id(2)));
        assert_eq!(app.view(), View::Workspace);
    });
}

#[test]
fn a_commit_repeating_the_write_on_its_way_is_not_sent_again() {
    use ensemblr_core::settings::Scripts;
    let sent = Scripts {
        setup: Some("just setup".to_owned()),
        ..Scripts::default()
    };
    let other = Scripts::default();
    assert!(super::repeats(Some(&sent), true, &sent));
    assert!(!super::repeats(Some(&sent), false, &sent), "it landed");
    assert!(!super::repeats(Some(&sent), true, &other), "another edit");
    assert!(!super::repeats(None, true, &sent));
}
