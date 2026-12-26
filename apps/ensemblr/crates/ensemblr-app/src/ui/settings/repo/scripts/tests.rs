//! Settings › Scripts' empty state makes a Workspace and stays: the pane
//! writes to the new Workspace, the app stays on Settings, and a refusal
//! is said under the button. The sidebar's New workspace still opens the
//! one it makes. A command field writes only what the user changed, on Enter
//! or on leaving it, and keeps a script's lines; a write the daemon refuses
//! keeps what was typed. The other Repository panes' tests share its app.

use std::sync::{Arc, Mutex};

use ensemblr_client::settings::{RepoFile, RepoSettingsView};
use ensemblr_core::paths::Places;
use ensemblr_core::settings::{RunIcon, RunScript, Scripts};
use gpui::{AppContext as _, ClipboardItem, Entity, TestAppContext, VisualTestContext};
use gpui_component::input::{Enter, TextareaState};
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

/// `value` as it goes on the wire.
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

/// An app on `fake`, on Settings' `pane` for `project`, once the Project is
/// known, with the runtime its client runs on.
pub(in super::super) fn on_settings(
    fake: &FakeDaemon,
    project: u128,
    pane: Pane,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, tokio::runtime::Runtime) {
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
        pane,
        project: Some(project_id(project)),
    };
    app.update(cx, |app, cx| app.show(View::Settings(route), cx));
    (app, runtime)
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
    let (app, runtime) = on_settings(fake, project, Pane::RepoScripts, cx);
    let state = cx.new(|cx| RepoSettings::new(app.clone(), Some(project_id(project)), cx));
    let (pane, cx) = cx.add_window_view(|window, cx| ScriptsPane::new(state, window, cx));
    (app, pane, cx, runtime)
}

/// Workspace 1's settings file, holding `scripts`, as the daemon reads it.
fn file_view(scripts: Scripts) -> Value {
    to_json(RepoSettingsView {
        project: project_id(1),
        workspace: Some(workspace_id(1)),
        path: "/code/api/.ensemblr/settings.toml".into(),
        file: RepoFile::Parsed,
        keys: Vec::new(),
        scripts,
        infisical: None,
        diagnostics: Vec::new(),
        stranded: false,
    })
}

/// A daemon with Workspace 1 of Project 1 that reads an empty settings file
/// and refuses every write of it or of the user's own settings.
pub(in super::super) fn refusing_writes() -> FakeDaemon {
    FakeDaemon::start(|request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!([to_json(project(1, "concierge"))]),
            &json!([to_json(workspace(1, 1, "scripts"))]),
        ),
        Some("read_repo_settings") => json!({"ok": {
            "type": "repo_settings",
            "view": file_view(Scripts::default()),
        }}),
        Some("write_scripts" | "set_personal_setting") => {
            json!({"err": {"code": "unsupported"}})
        }
        _ => done(),
    })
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

/// A daemon with Workspace 1 of Project 1, whose settings file holds
/// `scripts` until a write replaces them.
fn with_file(scripts: Scripts) -> FakeDaemon {
    let file = Arc::new(Mutex::new(scripts));
    FakeDaemon::start(move |request| {
        let mut file = file.lock().expect("no test thread panicked holding it");
        match request["type"].as_str() {
            Some("subscribe_workspaces") => subscribed(
                &json!([to_json(project(1, "concierge"))]),
                &json!([to_json(workspace(1, 1, "scripts"))]),
            ),
            Some("read_repo_settings") => json!({"ok": {
                "type": "repo_settings",
                "view": file_view(file.clone()),
            }}),
            Some("write_scripts") => {
                *file = serde_json::from_value(request["scripts"].clone()).expect("scripts");
                json!({"ok": {
                    "type": "workspace",
                    "summary": to_json(workspace(1, 1, "scripts")),
                    "notices": [],
                }})
            }
            _ => done(),
        }
    })
}

/// Waits for the pane's `count`th write to have landed, and returns what it
/// wrote.
fn written(
    fake: &FakeDaemon,
    pane: &Entity<ScriptsPane>,
    count: usize,
    cx: &mut VisualTestContext,
) -> Scripts {
    wait_until(cx, |cx| {
        fake.requests("write_scripts").len() == count
            && !pane.read_with(cx, |pane, cx| pane.state.read(cx).pending())
    });
    let request = fake.requests("write_scripts").swap_remove(count - 1);
    serde_json::from_value(request["scripts"].clone()).expect("scripts")
}

/// Focuses `field`, which leaves whichever had the focus: an active window
/// tells the fields as it draws.
pub(in super::super) fn focus<T: gpui::Focusable>(field: &Entity<T>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        window.activate_window();
        field.read(cx).focus_handle(cx).focus(window, cx);
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
}

/// Presses `keys` in the focused field.
fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    cx.run_until_parked();
}

/// Plain Enter as the platforms deliver it: the test platform's keystroke
/// would type a newline as well.
fn enter(cx: &mut VisualTestContext) {
    cx.dispatch_action(Enter {
        secondary: false,
        shift: false,
    });
    cx.run_until_parked();
}

/// What `field` holds.
fn text(field: &Entity<TextareaState>, cx: &mut VisualTestContext) -> String {
    field.read_with(cx, |field, _| field.value().to_string())
}

#[gpui::test]
fn a_command_field_writes_only_a_finished_edit_and_keeps_its_lines(cx: &mut TestAppContext) {
    let fake = with_file(Scripts {
        setup: Some("echo a\necho b".to_owned()),
        run: vec![RunScript {
            name: "dev".to_owned(),
            command: "a\nb\n".to_owned(),
            icon: RunIcon::default(),
            default: false,
            available_in: None,
        }],
        ..Scripts::default()
    });
    let (_app, pane, cx, _runtime) = on_scripts(&fake, 1, cx);
    wait_until(cx, |cx| {
        pane.read_with(cx, |pane, _| pane.commands.len() == 1)
    });
    let (setup, archive, run, name, command) = pane.read_with(cx, |pane, _| {
        (
            pane.setup.clone(),
            pane.archive.clone(),
            pane.commands[0].1.clone(),
            pane.new_name.clone(),
            pane.new_command.clone(),
        )
    });

    for field in [&setup, &run] {
        focus(field, cx);
    }
    focus(&name, cx);
    pane.read_with(cx, |pane, _| assert_eq!(pane.sent, None, "left untouched"));

    cx.simulate_input("web");
    focus(&command, cx);
    cx.simulate_input("cd web");
    press("shift-enter", cx);
    cx.simulate_input("npm start");
    pane.read_with(cx, |pane, cx| {
        assert_eq!((pane.sent.as_ref(), pane.refused), (None, None));
        assert_eq!(pane.new_name.read(cx).value(), "web");
    });
    assert_eq!(text(&command, cx), "cd web\nnpm start");
    enter(cx);
    let added = written(&fake, &pane, 1, cx);
    assert_eq!(added.run[1].command, "cd web\nnpm start");
    assert_eq!(text(&command, cx), "", "the file holds it now");
    pane.read_with(cx, |pane, cx| {
        assert_eq!(pane.new_name.read(cx).value(), "");
    });

    focus(&setup, cx);
    press("shift-enter", cx);
    cx.simulate_input("echo c");
    assert_eq!(text(&setup, cx).lines().count(), 3);
    assert_eq!(fake.requests("write_scripts").len(), 1, "still typing");
    let typed = text(&setup, cx);
    cx.dispatch_action(Enter {
        secondary: false,
        shift: false,
    });
    focus(&name, cx);
    assert_eq!(
        written(&fake, &pane, 2, cx).setup.as_deref(),
        Some(typed.trim())
    );

    focus(&archive, cx);
    cx.write_to_clipboard(ClipboardItem::new_string("one\ntwo".to_owned()));
    press(
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
        cx,
    );
    assert_eq!(text(&archive, cx), "one\ntwo");
    enter(cx);
    assert_eq!(
        written(&fake, &pane, 3, cx).archive.as_deref(),
        Some("one\ntwo")
    );
    focus(&name, cx);
    assert_eq!(fake.requests("write_scripts").len(), 3);
}

#[gpui::test]
fn a_refused_write_keeps_what_was_typed(cx: &mut TestAppContext) {
    let fake = refusing_writes();
    let (_app, pane, cx, _runtime) = on_scripts(&fake, 1, cx);
    let refused = |cx: &mut VisualTestContext| {
        wait_until(cx, |cx| {
            pane.read_with(cx, |pane, cx| {
                let state = pane.state.read(cx);
                !state.pending() && state.failure().is_some()
            })
        });
        cx.run_until_parked();
    };
    wait_until(cx, |cx| {
        pane.read_with(cx, |pane, cx| {
            pane.scripts(cx).is_some() && !pane.state.read(cx).pending()
        })
    });
    let (setup, name, command) = pane.read_with(cx, |pane, _| {
        (
            pane.setup.clone(),
            pane.new_name.clone(),
            pane.new_command.clone(),
        )
    });

    focus(&name, cx);
    cx.simulate_input("web");
    focus(&command, cx);
    cx.simulate_input("npm start");
    enter(cx);
    refused(cx);
    assert_eq!(text(&command, cx), "npm start");
    pane.read_with(cx, |pane, cx| {
        assert_eq!(pane.new_name.read(cx).value(), "web");
    });

    focus(&setup, cx);
    cx.simulate_input("just setup");
    focus(&name, cx);
    wait_until(cx, |_| fake.requests("write_scripts").len() == 2);
    refused(cx);
    assert_eq!(text(&setup, cx), "just setup");
}
