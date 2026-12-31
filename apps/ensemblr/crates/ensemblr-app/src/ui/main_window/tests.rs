//! The shell's regions draw again only when their own view notifies
//! (phase 8 step 0's spike, kept as a regression test; the plan's §3.5):
//! a keystroke in one region, or the window drawing again for a summary,
//! leaves the other regions' last frame as it was.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, Window, div,
};

use super::region;

/// A region that counts its renders.
struct Counted(Rc<Cell<u32>>);

impl Render for Counted {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.0.set(self.0.get() + 1);
        div().size_full()
    }
}

/// Two regions side by side, as the Main window lays the sidebar and the
/// centre out.
struct Shell {
    left: Entity<Counted>,
    right: Entity<Counted>,
    draws: Rc<Cell<u32>>,
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.draws.set(self.draws.get() + 1);
        div()
            .size_full()
            .flex()
            .child(div().w_1_2().h_full().child(region(self.left.clone())))
            .child(div().w_1_2().h_full().child(region(self.right.clone())))
    }
}

#[gpui::test]
fn a_region_draws_again_only_when_its_own_view_notifies(cx: &mut TestAppContext) {
    let (left, right, draws) = (Rc::default(), Rc::default(), Rc::default());
    let (shell, window) = cx.add_window_view(|_, cx| Shell {
        left: cx.new(|_| Counted(Rc::clone(&left))),
        right: cx.new(|_| Counted(Rc::clone(&right))),
        draws: Rc::clone(&draws),
    });
    window.run_until_parked();
    let (left_at, right_at): (u32, u32) = (left.get(), right.get());
    assert!(left_at >= 1 && right_at >= 1, "{left_at} {right_at}");

    let typed = window.update(|_, cx| shell.read(cx).left.clone());
    window.update(|_, cx| typed.update(cx, |_, cx| cx.notify()));
    window.run_until_parked();

    assert_eq!((left.get(), right.get()), (left_at + 1, right_at));

    let shell_at = draws.get();
    window.update(|_, cx| shell.update(cx, |_, cx| cx.notify()));
    window.run_until_parked();

    assert!(draws.get() > shell_at, "the shell didn't draw again");
    assert_eq!((left.get(), right.get()), (left_at + 1, right_at));
}

/// A blur leaves the window with no keyboard, so no window command reaches
/// its handler; the window takes the keyboard back as it next draws, and
/// the palette opens. The bench blurs between its steps.
#[gpui::test]
fn the_palette_opens_after_the_window_lost_the_keyboard(cx: &mut TestAppContext) {
    use gpui::base::Root;
    use gpui_component::WindowExt;

    use crate::command::settings::ShowPalette;
    use crate::state::layout::Layout;
    use crate::state::prefs::Prefs;
    use crate::ui::main_window::MainWindow;

    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(|cx| Prefs::offline(&app, cx));
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
        Root::new(main, window, cx)
    });
    window.run_until_parked();

    window.update(Window::blur);
    window.run_until_parked();

    let live = window.update(|window, cx| window.is_action_available(&ShowPalette, cx));
    assert!(live, "the window never took the keyboard back");
    window.update(|window, cx| window.dispatch_action(Box::new(ShowPalette), cx));
    window.run_until_parked();
    assert!(
        window.update(WindowExt::has_active_dialog),
        "the palette didn't open"
    );
}

/// A Palette restart reports an install failure even after Dismiss hid its offer.
#[gpui::test]
fn the_palette_restart_shows_failure_after_dismiss(cx: &mut TestAppContext) {
    use gpui::base::Root;

    use super::MainWindow;
    use crate::command::settings::ShowPalette;
    use crate::runtime::{self, Io};
    use crate::state::app::{AppState, tests::places};
    use crate::state::fake_daemon::{FakeDaemon, wait_until};
    use crate::state::layout::Layout;
    use crate::state::prefs::Prefs;

    FakeDaemon::allow(cx);
    let fake = failed_update_daemon();
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|cx| AppState::connect(&io, places(fake.socket()), cx));
    let layout = cx.new(|_| Layout::in_memory());
    cx.update(|cx| Prefs::offline(&app, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, cx| {
            app.updates()
                .is_some_and(|updates| updates.read(cx).available_restart() == Some("4.0"))
        })
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(app.clone(), layout.clone(), chrome, window, cx));
        Root::new(main, window, cx)
    });
    window.run_until_parked();
    window.update(|window, cx| {
        let controls = app.read(cx).updates().unwrap().clone();
        let key = controls.read(cx).model().notice().unwrap().1;
        controls.update(cx, |controls, cx| controls.dismiss(key, cx));
        window.draw(cx).clear(cx);
    });
    assert!(window.debug_bounds("updates-notice").is_none());

    window.update(|window, cx| window.dispatch_action(Box::new(ShowPalette), cx));
    window.run_until_parked();
    window.simulate_input("Restart to Update");
    window.simulate_keystrokes("enter");
    wait_until(window, |cx| {
        app.read_with(cx, |app, cx| {
            app.updates()
                .is_some_and(|updates| updates.read(cx).model().restart_feedback().is_some())
        })
    });
    assert!(window.debug_bounds("updates-notice").is_some());
    assert!(window.debug_bounds("updates-notice-restart").is_none());
}

/// Serves a ready update and records a failed installation when asked to restart.
fn failed_update_daemon() -> crate::state::fake_daemon::FakeDaemon {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use serde_json::json;

    use crate::state::fake_daemon::{FakeDaemon, done, subscribed};

    const FAILURE: &str = "The application update failed. See the daemon log for details.";
    let failed = AtomicBool::new(false);
    FakeDaemon::start(
        move |request| match (request["type"].as_str(), request["action"].as_str()) {
            (Some("subscribe_workspaces"), _) => subscribed(&json!([]), &json!([])),
            (Some("updates"), Some("watch")) => {
                if !request["after"].is_null() {
                    std::thread::sleep(Duration::from_millis(20));
                }
                let state = if failed.load(Ordering::Relaxed) {
                    json!({"state":"failed", "reason":FAILURE})
                } else {
                    json!({"state":"ready", "version":"4.0"})
                };
                json!({"ok": {"type":"update_snapshot", "policy":{"owner":"self_updating"},
                    "automatic_updates":true, "state":state}})
            }
            (Some("updates"), Some("restart")) => {
                failed.store(true, Ordering::Relaxed);
                json!({"ok": {"type":"update_restart", "result":"failed", "reason":FAILURE}})
            }
            _ => done(),
        },
    )
}

/// Shows `app`'s Main window, in a Root, at 960 by 600 and lets it settle;
/// returns the window.
fn narrow_main_window<'a>(
    app: &Entity<crate::state::app::AppState>,
    cx: &'a mut TestAppContext,
) -> &'a mut gpui::VisualTestContext {
    use crate::state::layout::Layout;
    use crate::ui::main_window::MainWindow;

    let layout = cx.new(|_| Layout::in_memory());
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
        gpui::base::Root::new(main, window, cx)
    });
    window.simulate_resize(gpui::size(gpui::px(960.), gpui::px(600.)));
    window.run_until_parked();
    window
}

/// The update toast floats below History's bar, and over Settings' page at
/// its top right, as in every other view, so the page keeps its height.
#[gpui::test]
fn the_update_toast_floats_below_historys_bar_and_over_settings(cx: &mut TestAppContext) {
    use crate::model::View;
    use crate::model::settings::{Pane, Route};
    use crate::state::prefs::Prefs;

    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    cx.update(|cx| Prefs::offline(&app, cx));
    app.update(cx, |app, cx| {
        app.preview_updates(ensemblr_ui::updates::fixtures::Case::Ready.snapshot(), cx);
        app.show(View::History, cx);
    });
    let window = narrow_main_window(&app, cx);
    let bar = window.debug_bounds("history-bar").expect("the bar draws");
    let toast = window
        .debug_bounds("updates-notice")
        .expect("the toast draws");
    assert!(toast.top() >= bar.bottom(), "{toast:?} over {bar:?}");

    app.update(window, |app, cx| {
        app.show(View::Settings(Route::to(Pane::General)), cx);
    });
    window.run_until_parked();
    let pane = ensemblr_ui::probe::bounds("settings-pane").expect("the pane draws");
    let toast = window
        .debug_bounds("updates-notice")
        .expect("the toast draws");
    let inset = gpui::px(ensemblr_ui::toast::INSET);
    assert!(
        pane.top() <= toast.top()
            && toast.top() <= pane.top() + inset * 2.
            && toast.bottom() <= pane.bottom()
            && toast.right() <= pane.right(),
        "{toast:?} not over the top of {pane:?}"
    );
}

/// Below the width that holds both panes, an open issue hides the list, and
/// the update toast floats below the way back and the issue's actions.
#[gpui::test]
fn the_update_toast_covers_none_of_a_narrow_linear_issues_actions(cx: &mut TestAppContext) {
    use crate::model::View;
    use crate::state::prefs::Prefs;

    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    cx.update(|cx| Prefs::offline(&app, cx));
    app.update(cx, |app, cx| {
        app.preview_updates(ensemblr_ui::updates::fixtures::Case::Ready.snapshot(), cx);
        app.set_issues_fixture(crate::ui::snapshots::issues_view::fixture(false), cx);
        app.show(View::Issues, cx);
    });
    let window = narrow_main_window(&app, cx);
    let toast = window
        .debug_bounds("updates-notice")
        .expect("the toast draws");
    for action in ["linear-open-in-linear", "linear-edit"] {
        let button = window.debug_bounds(action).expect("the action draws");
        assert!(toast.top() >= button.bottom(), "{toast:?} over {button:?}");
    }
}

/// A connection screen stands in for History while the daemon speaks
/// another protocol, so History's fixed top never draws; the toasts still
/// show, below the strip's height.
#[gpui::test]
fn the_toasts_show_over_a_connection_screen_that_replaces_the_chosen_view(cx: &mut TestAppContext) {
    use crate::model::View;
    use crate::state::prefs::Prefs;

    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::incompatible());
    cx.update(|cx| Prefs::offline(&app, cx));
    app.update(cx, |app, cx| {
        app.preview_updates(ensemblr_ui::updates::fixtures::Case::Ready.snapshot(), cx);
        app.show(View::History, cx);
    });
    let window = narrow_main_window(&app, cx);
    assert!(window.debug_bounds("history-bar").is_none());
    assert!(window.debug_bounds("updates-notice").is_some());
}

/// Until a view's fixed top has drawn there is nowhere to put a toast below
/// it, so none is drawn rather than one over the header that then jumps.
#[gpui::test]
fn no_toast_is_placed_before_the_views_fixed_top_has_drawn(cx: &mut TestAppContext) {
    use crate::model::View;
    use crate::state::layout::Layout;
    use crate::state::prefs::Prefs;
    use crate::ui::main_window::MainWindow;

    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    cx.update(|cx| Prefs::offline(&app, cx));
    let layout = cx.new(|_| Layout::in_memory());
    let mut main = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let view = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
        main = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    let main = main.unwrap();
    window.run_until_parked();

    for view in [View::History, View::Issues] {
        let before = window.update(|window, cx| {
            app.update(cx, |app, cx| app.show(view, cx));
            main.update(cx, |main, cx| main.centre_header(window, cx))
        });
        assert_eq!(before, None, "{view:?}");
        window.run_until_parked();
        let after =
            window.update(|window, cx| main.update(cx, |main, cx| main.centre_header(window, cx)));
        assert!(after.is_some_and(|top| top > 0.), "{view:?} {after:?}");
    }
}

#[gpui::test]
fn a_dragged_right_panel_floats_its_tools_or_takes_them_into_the_strip(cx: &mut TestAppContext) {
    use ensemblr_ui::probe;

    let (_, main, cx) = crate::ui::keyboard::tab_order::every_region(cx);
    let layout = main.read_with(cx, |main, _| main.layout().clone());
    for (width, floats) in [(560., true), (561., false), (700., false), (320., true)] {
        probe::clear();
        layout.update(cx, |layout, cx| {
            layout.update(|saved| saved.right_panel_width = Some(width), cx);
        });
        ensemblr_ui::test_support::draw(cx);
        assert_eq!(
            probe::bounds("panel-tools-floating").is_some(),
            floats,
            "{width}"
        );
    }
}

/// A Machine that went to sleep takes the whole screen of its open Workspace
/// with it (PS-527).
#[gpui::test]
fn a_workspace_whose_machine_stays_away_leaves_the_window(cx: &mut TestAppContext) {
    use crate::model::workspaces::testing::workspace_id;
    use crate::state::app::{AppState, Feed};
    use crate::state::environments::Slot;
    use crate::state::layout::Layout;
    use crate::state::prefs::Prefs;
    use crate::ui::main_window::MainWindow;
    use ensemblr_client::WorkspacesEvent;

    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::two_environments());
    cx.update(|cx| Prefs::offline(&app, cx));
    app.update(cx, |app, cx| app.select(workspace_id(101), cx));
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.open.right_panel = true, cx);
    });
    let mut main = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let made = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
        main = Some(made.clone());
        gpui::base::Root::new(made, window, cx)
    });
    let main = main.expect("the window made its view");
    window.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(900.)));
    window.run_until_parked();
    let panels = |window: &mut gpui::VisualTestContext| {
        window.update(|window, cx| {
            main.update(cx, |main, cx| {
                let (regions, workspace) = main.regions(window, cx);
                (workspace, regions.right_panel.is_some())
            })
        })
    };
    assert_eq!(panels(window), (true, true));
    assert!(window.debug_bounds("chat-composer").is_some());
    assert!(window.debug_bounds("dock-bar").is_some());

    app.update(window, |app, cx| {
        let gone = Feed::Event(WorkspacesEvent::Disconnected);
        app.receive_from(Slot::Other(0), gone, cx);
    });
    window
        .executor()
        .advance_clock(std::time::Duration::from_secs(10));
    window.run_until_parked();

    assert_eq!(panels(window), (false, false));
    assert!(window.debug_bounds("chat-composer").is_none());
    assert!(window.debug_bounds("dock-bar").is_none());
}
