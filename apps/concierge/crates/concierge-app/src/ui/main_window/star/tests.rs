use std::path::Path;

use concierge_client::{ClaudeCheck, SetupCheck, TaskListEvent};
use ensemblr_ui::dialog;
use ensemblr_ui::star_invite::ROUND;
use gpui::{AppContext as _, Context, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::button::ButtonVariant;
use serde_json::json;
use tokio::runtime::Runtime;

use super::MainWindow;
use crate::layout::LayoutFile;
use crate::state::app::tests::app;
use crate::state::app::{AppState, ListFeed};

/// What the daemon says about the Harnesses while Claude Code is `state`, the
/// status as the wire names it, and Codex and Pi aren't there.
fn check(state: &str) -> SetupCheck {
    let claude: ClaudeCheck = serde_json::from_value(json!({
        "status": {"state": state},
        "program": null,
        "version": null,
        "oldest_supported": "2.1.290",
        "outdated": false,
        "account": null,
        "sign_in": null,
        "fixes": {"install_ways": [], "install": null},
        "restarting": false,
    }))
    .unwrap();
    SetupCheck {
        claude,
        harnesses: Vec::new(),
    }
}

/// Launches the app in `cx` with its layout kept in `file`, connected, its
/// Main window open, on a daemon whose first check says Claude Code is
/// `state`.
fn launch<'a>(
    file: &Path,
    state: &str,
    cx: &'a mut TestAppContext,
) -> (Entity<AppState>, &'a mut VisualTestContext, Runtime) {
    launch_with(file, state, |_, _| {}, cx)
}

/// [`launch`], with `first` done to the app before its window opens.
fn launch_with<'a>(
    file: &Path,
    state: &str,
    first: impl FnOnce(&mut AppState, &mut Context<'_, AppState>),
    cx: &'a mut TestAppContext,
) -> (Entity<AppState>, &'a mut VisualTestContext, Runtime) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (app, runtime) = app(cx);
    app.update(cx, |app, cx| {
        app.restore_layout(LayoutFile::at(file.to_owned()), cx);
        app.receive(ListFeed::Event(TaskListEvent::Resubscribed(Vec::new())), cx);
        first(app, cx);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let main = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
        gpui::base::Root::new(main, window, cx)
    });
    hear(&app, state, window);
    (app, window, runtime)
}

/// A layout file an earlier launch left in `dir`.
fn left_behind(dir: &tempfile::TempDir) -> std::path::PathBuf {
    let file = dir.path().join("main-window.json");
    std::fs::write(&file, "{}").unwrap();
    file
}

/// Lets `app` hear that Claude Code is `state` and `window` follow.
fn hear(app: &Entity<AppState>, state: &str, window: &mut VisualTestContext) {
    app.update(window, |app, cx| app.setup_checked(Ok(check(state)), cx));
    settle(window);
}

/// Draws `window` until what was deferred has happened and shows.
fn settle(window: &mut VisualTestContext) {
    for _ in 0..3 {
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// Whether the invite is up in `window`.
fn invited(window: &mut VisualTestContext) -> bool {
    window.debug_bounds("star-invite").is_some()
}

#[gpui::test]
fn the_second_launch_invites_until_the_user_answers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("main-window.json");
    let (_, window, _runtime) = launch(&file, "ready", cx);
    assert!(!invited(window), "the first launch asked");
    assert!(file.exists(), "the first launch left no trace");

    let (app, window, _runtime) = launch(&file, "ready", cx);
    assert!(invited(window));
    let decline = window.debug_bounds("dialog-cancel").unwrap();
    window.simulate_click(decline.center(), Modifiers::default());
    settle(window);
    hear(&app, "ready", window);

    assert!(!invited(window), "it came back after the answer");
    let kept = LayoutFile::at(file.clone()).load().unwrap();
    assert_eq!(kept.star_invite(), ROUND);
    let (_, window, _runtime) = launch(&file, "ready", cx);
    assert!(!invited(window), "a later launch asked again");
}

#[gpui::test]
fn a_launch_that_started_on_the_setup_screen_never_invites(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let (app, window, _runtime) = launch(&left_behind(&dir), "missing", cx);
    assert!(!invited(window), "it opened over the Setup screen");

    hear(&app, "ready", window);

    assert!(!invited(window), "it opened once setup was done");
}

#[gpui::test]
fn settings_hold_the_invite_back_until_they_close(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = left_behind(&dir);
    let (app, window, _runtime) = launch_with(&file, "ready", AppState::open_settings, cx);
    assert!(!invited(window), "it opened over Settings");

    app.update(window, |app, cx| app.select(None, cx));
    settle(window);

    assert!(invited(window));
}

#[gpui::test]
fn another_dialog_holds_the_invite_back_until_it_closes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let file = left_behind(&dir);
    let (app, window, _runtime) = launch_with(&file, "ready", AppState::open_settings, cx);
    window.update(|window, cx| {
        let question = dialog::Question {
            title: "Another question".into(),
            description: "".into(),
            ok: "Go".into(),
            variant: ButtonVariant::Primary,
        };
        dialog::confirm(question, |_| {}, window, cx);
    });
    app.update(window, |app, cx| app.select(None, cx));
    settle(window);
    assert!(!invited(window), "it opened over another dialog");

    window.update(dialog::dismiss);
    settle(window);

    assert!(invited(window), "nothing looked again once it closed");
}
