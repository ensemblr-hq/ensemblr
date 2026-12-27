use std::path::Path;

use ensemblr_ui::dialog;
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};
use gpui_component::button::ButtonVariant;
use serde_json::json;
use tokio::runtime::Runtime;

use crate::model::View;
use crate::model::onboarding::testing::snapshot;
use crate::model::settings::Route;
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, subscribed};
use crate::state::layout::Layout;
use crate::state::onboarding::Onboarding;
use crate::state::prefs::Prefs;
use crate::ui::cutover::tests::settle;
use crate::ui::main_window::MainWindow;

/// One launch of the app against a fake daemon, its Main window open.
struct Launch<'a> {
    app: Entity<AppState>,
    layout: Entity<Layout>,
    onboarding: Entity<Onboarding>,
    window: &'a mut VisualTestContext,
    _fake: FakeDaemon,
    _runtime: Runtime,
}

/// Launches the app in `cx` with its layout kept in `file`, on a daemon where
/// the wizard was finished at `completed_at`, and waits until the start has
/// decided about the wizard.
fn launch<'a>(file: &Path, completed_at: Option<&str>, cx: &'a mut TestAppContext) -> Launch<'a> {
    FakeDaemon::allow(cx);
    let config = serde_json::to_value(snapshot(completed_at)).unwrap();
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("subscribe_config") => {
            json!({"ok": {"type": "config_subscribed", "snapshot": config}})
        }
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    cx.update(|cx| {
        ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
        cx.set_reduce_motion(true);
    });
    let places = crate::state::app::tests::places_in("ensemblr-app-test-star", fake.socket());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    let layout = cx.new(|_| Layout::load(file.to_owned()));
    cx.update(|cx| Prefs::start(&app, &io, cx));
    let onboarding = cx.read(|cx| Prefs::get(cx).unwrap().onboarding.clone());
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
        gpui::base::Root::new(main, window, cx)
    });
    settle(window, |cx| {
        onboarding.read_with(cx, |onboarding, _| onboarding.done_before_this_run())
            || app.read_with(cx, |app, _| app.view() == View::Onboarding)
    });
    let mut launched = Launch {
        app,
        layout,
        onboarding,
        window,
        _fake: fake,
        _runtime: runtime,
    };
    launched.settle();
    launched
}

impl Launch<'_> {
    /// Draws until what was deferred has happened and shows.
    fn settle(&mut self) {
        for _ in 0..3 {
            self.window.run_until_parked();
            self.window.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    /// Whether the invite is up.
    fn invited(&mut self) -> bool {
        self.window.debug_bounds("star-invite").is_some()
    }

    /// Makes the user's answer one to an earlier round, so the invite is due.
    fn ask_again(&mut self) {
        self.layout.update(self.window, |layout, cx| {
            layout.update(|saved| saved.star_invite = 0, cx);
        });
        self.nudge();
    }

    /// Lets the app tell the window that something changed.
    fn nudge(&mut self) {
        self.app.update(self.window, |_, cx| cx.notify());
        self.settle();
    }
}

/// A layout file an earlier launch left in `dir`.
fn left_behind(dir: &tempfile::TempDir) -> std::path::PathBuf {
    let file = dir.path().join("layout.json");
    std::fs::write(&file, "{}").unwrap();
    file
}

/// A layout file in `dir` that says the user answered this round.
fn answered(dir: &tempfile::TempDir) -> std::path::PathBuf {
    let file = left_behind(dir);
    let round = ensemblr_ui::star_invite::ROUND;
    std::fs::write(&file, format!(r#"{{ "star_invite": {round} }}"#)).unwrap();
    file
}

/// When the wizard was finished, in the launches after it.
const FINISHED: Option<&str> = Some("2026-10-01T09:30:00Z");

#[gpui::test]
fn the_second_launch_invites_until_the_user_answers(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut launch = launch(&left_behind(&dir), FINISHED, cx);
    assert!(launch.invited());

    let decline = launch.window.debug_bounds("dialog-cancel").unwrap();
    launch
        .window
        .simulate_click(decline.center(), Modifiers::default());
    launch.nudge();

    assert!(!launch.invited(), "it came back after the answer");
    let kept = launch
        .layout
        .read_with(launch.window, |layout, _| layout.saved().star_invite);
    assert_eq!(kept, ensemblr_ui::star_invite::ROUND);
}

#[gpui::test]
fn the_first_launch_doesnt_invite(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut launch = launch(&dir.path().join("layout.json"), FINISHED, cx);
    launch.nudge();

    assert!(!launch.invited());
}

#[gpui::test]
fn a_launch_that_showed_the_wizard_never_invites(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut launch = launch(&left_behind(&dir), None, cx);
    assert!(!launch.invited(), "it opened over the wizard");

    let onboarding = launch.onboarding.clone();
    onboarding.update(launch.window, |onboarding, cx| onboarding.finish(false, cx));
    launch.nudge();

    let view = launch.app.read_with(launch.window, |app, _| app.view());
    assert_eq!(view, View::Workspace, "the wizard closed");
    assert!(!launch.invited(), "it opened once the wizard was done");
}

#[gpui::test]
fn settings_hold_the_invite_back_until_they_close(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut launch = launch(&answered(&dir), FINISHED, cx);
    assert!(!launch.invited(), "it was answered in an earlier launch");

    let settings = View::Settings(Route::default());
    launch
        .app
        .update(launch.window, |app, cx| app.show(settings, cx));
    launch.ask_again();
    assert!(!launch.invited(), "it opened over Settings");

    launch.app.update(launch.window, AppState::back);
    launch.settle();
    assert!(launch.invited());
}

#[gpui::test]
fn another_dialog_holds_the_invite_back_until_it_closes(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut launch = launch(&answered(&dir), FINISHED, cx);
    launch.window.update(|window, cx| {
        let question = dialog::Question {
            title: "Another question".into(),
            description: "".into(),
            ok: "Go".into(),
            variant: ButtonVariant::Primary,
        };
        dialog::confirm(question, |_| {}, window, cx);
    });
    launch.ask_again();
    assert!(!launch.invited(), "it opened over another dialog");

    launch.window.update(dialog::dismiss);
    launch.settle();

    assert!(launch.invited(), "nothing looked again once it closed");
}

#[gpui::test]
fn rerunning_the_wizard_silences_the_rest_of_the_launch(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let mut launch = launch(&answered(&dir), FINISHED, cx);
    let onboarding = launch.onboarding.clone();
    onboarding.update(launch.window, Onboarding::rerun);
    launch.ask_again();

    onboarding.update(launch.window, |onboarding, cx| onboarding.finish(false, cx));
    launch.nudge();

    let view = launch.app.read_with(launch.window, |app, _| app.view());
    assert_eq!(view, View::Workspace, "the wizard closed");
    assert!(!launch.invited());
}
