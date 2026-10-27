//! Settings over the window (phase 15 §5 C10): Escape closes a popover
//! inside it first, then leaves it; the title band stays over it.

use ensemblr_ui::theme::{self, Look};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AppContext as _, Entity, TestAppContext, VisualTestContext, WindowControls};

use crate::model::View;
use crate::model::onboarding::testing::snapshot;
use crate::model::settings::{Pane, Route};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

/// The Main window on Settings → General, offline, its keys bound.
fn settings(cx: &mut TestAppContext) -> (Entity<AppState>, &mut VisualTestContext) {
    cx.update(|cx| {
        theme::init_with(Look::Ensemblr, cx);
        crate::command::keys::bind(cx);
    });
    let app = cx.new(|_| AppState::offline());
    cx.update(|cx| Prefs::offline(&app, cx));
    let config = cx.read(|cx| Prefs::get(cx).map(|prefs| prefs.config.clone()));
    if let Some(config) = config {
        config.update(cx, |config, cx| {
            config.receive(snapshot(Some("2026-10-01T09:00:00Z")), cx);
        });
    }
    let chrome = Chrome::Linux {
        controls: WindowControls {
            fullscreen: true,
            maximize: true,
            minimize: true,
            window_menu: true,
        },
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let shown = app.clone();
    let (_, cx) =
        cx.add_window_view(|window, cx| MainWindow::new(shown, layout, chrome, window, cx));
    cx.update(|window, _| window.activate_window());
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route::to(Pane::General)), cx);
    });
    cx.run_until_parked();
    (app, cx)
}

#[gpui::test]
fn the_title_band_stays_over_settings(cx: &mut TestAppContext) {
    let (_, cx) = settings(cx);

    assert!(cx.debug_bounds("title-first").is_some(), "the band shows");
    assert!(
        cx.debug_bounds("settings-unparseable").is_none(),
        "a file that parses has no block error"
    );
}

#[gpui::test]
fn escape_leaves_settings_when_nothing_inside_is_open(cx: &mut TestAppContext) {
    let (app, cx) = settings(cx);

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Workspace);
}

#[gpui::test]
fn escape_leaves_settings_after_closing_a_popover_first(cx: &mut TestAppContext) {
    let (app, cx) = settings(cx);
    let picker = cx
        .debug_bounds("control-app.general.sendShortcut")
        .expect("General shows the Send with picker");
    cx.simulate_click(picker.center(), gpui::Modifiers::none());
    cx.run_until_parked();

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        matches!(app.read_with(cx, |app, _| app.view()), View::Settings(_)),
        "the first Escape closes the picker's menu only"
    );

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(app.read_with(cx, |app, _| app.view()), View::Workspace);
}
