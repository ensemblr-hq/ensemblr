//! Tab and Shift+Tab walk the Main window with every region open (the
//! sidebar, the chat tabs, the composer, the right panel and the dock) and
//! Settings: every stop is reached, the same set both ways, and each
//! region has stops of its own.

use std::collections::BTreeSet;

use ensemblr_client::SessionState;
use ensemblr_core::terminal::TerminalKind;
use ensemblr_ui::theme::{self, Look};
use ensemblr_ui::title_bar::Chrome;
use gpui::{
    AppContext as _, Entity, FocusHandle, TestAppContext, VisualTestContext, WindowControls,
};

use crate::model::View;
use crate::model::dock::DockTab;
use crate::model::dock::testing::{facts, terminal, terminal_id};
use crate::model::review::PanelTab;
use crate::model::settings::{Pane, Route};
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::review::fixtures as review_data;
use crate::ui::snapshots::chat::timeline;

/// More presses than any window here has stops: enough to come round again.
const PRESSES: usize = 200;

/// The crowded fixtures' selected Workspace.
const SELECTED: u128 = 1;

fn linux() -> Chrome {
    Chrome::Linux {
        controls: WindowControls {
            fullscreen: true,
            maximize: true,
            minimize: true,
            window_menu: true,
        },
        decorated: true,
    }
}

pub(super) fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// The Main window on the selected Workspace with every region open: its
/// chat tabs and a Session's transcript, the right panel on Changes and
/// the dock on a Shell.
pub(super) fn every_region(
    cx: &mut TestAppContext,
) -> (Entity<AppState>, Entity<MainWindow>, &mut VisualTestContext) {
    cx.update(|cx| {
        theme::init_with(Look::Ensemblr, cx);
        crate::command::keys::bind(cx);
    });
    let workspace = workspace_id(SELECTED);
    let app = cx.new(|_| timeline::app(SessionState::Idle));
    let layout = cx.new(|_| Layout::in_memory());
    let shell = terminal_id(3);
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.open.sidebar = true;
                saved.open.right_panel = true;
                saved.set_dock_open(workspace, true);
                saved
                    .dock_tabs
                    .insert(workspace, DockTab::Terminal { terminal: shell });
            },
            cx,
        );
    });
    let mut main = None;
    let shown = app.clone();
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| MainWindow::new(shown, layout, linux(), window, cx));
        timeline::open_kinds(&view, window, cx);
        main = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    let main = main.expect("the window built its Main window");
    cx.update(|window, _| {
        window.resize(gpui::size(gpui::px(1600.), gpui::px(1000.)));
        window.activate_window();
    });
    let (review, dock) = main.read_with(cx, |main, cx| {
        (main.review().clone(), main.dock().read(cx).state().clone())
    });
    review.update(cx, |review, cx| {
        review.receive_changes(review_data::changes(), cx);
        review.receive_review(Box::new(review_data::review()), cx);
        review.update_view(workspace, |view| view.tab = PanelTab::Changes, cx);
    });
    dock.update(cx, |dock, cx| {
        let shells = vec![terminal(3, TerminalKind::Shell { ordinal: 1 })];
        dock.show_offline(facts(workspace, shells), Vec::new(), cx);
    });
    draw(cx);
    (app, main, cx)
}

fn focused(cx: &mut VisualTestContext) -> Option<FocusHandle> {
    cx.update(|window, cx| window.focused(cx))
}

/// Presses `key` until focus comes back round, and returns each stop in
/// order. A control that steps through its own parts on Tab keeps the
/// keyboard for a few presses; the walk goes on until the keyboard leaves.
fn walk(key: &str, cx: &mut VisualTestContext) -> Vec<FocusHandle> {
    let mut stops: Vec<FocusHandle> = Vec::new();
    for _ in 0..PRESSES {
        cx.simulate_keystrokes(key);
        draw(cx);
        let now = focused(cx).expect("a press of Tab leaves the keyboard on a control");
        if stops.last() == Some(&now) {
            continue;
        }
        if let Some(start) = stops.iter().position(|stop| stop == &now) {
            return stops.split_off(start);
        }
        stops.push(now);
    }
    stops
}

/// Tab and Shift+Tab visit the same stops, and each press moves the
/// keyboard on; the stops Tab visited, in order.
fn walks_both_ways(cx: &mut VisualTestContext, least: usize) -> Vec<FocusHandle> {
    let forward = walk("tab", cx);
    assert!(
        forward.len() >= least,
        "Tab reached {} controls, expected at least {least}",
        forward.len()
    );
    for (at, stop) in forward.iter().enumerate() {
        assert!(
            !forward[at + 1..].contains(stop),
            "Tab visited a control twice"
        );
    }
    let backward = walk("shift-tab", cx);
    assert_eq!(
        forward.len(),
        backward.len(),
        "Shift+Tab visits another number of controls"
    );
    assert!(
        forward.iter().all(|stop| backward.contains(stop)),
        "Shift+Tab visits other controls"
    );
    forward
}

/// Where the keyboard is: the region, and in the centre the part (the
/// chat tabs, the transcript, the composer), from the key contexts it is
/// inside.
fn place(main: &Entity<MainWindow>, cx: &mut VisualTestContext) -> String {
    cx.update(|window, cx| {
        let contexts: Vec<String> = window
            .context_stack()
            .iter()
            .map(|context| format!("{context:?}"))
            .collect();
        let inside = |name: &str| contexts.iter().any(|context| context.contains(name));
        let area = main
            .read(cx)
            .focused_area(window, cx)
            .unwrap_or("title band");
        let part = if inside("Composer") {
            "composer"
        } else if inside("Timeline") {
            "transcript"
        } else if inside("ChatTabs") {
            "chat tabs"
        } else {
            ""
        };
        if part.is_empty() {
            area.to_owned()
        } else {
            part.to_owned()
        }
    })
}

/// The places of `stops`, focusing each in turn.
fn places(
    stops: &[FocusHandle],
    main: &Entity<MainWindow>,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    stops
        .iter()
        .map(|stop| {
            cx.update(|window, cx| window.focus(stop, cx));
            draw(cx);
            place(main, cx)
        })
        .collect()
}

#[gpui::test]
fn tab_and_shift_tab_reach_every_region_of_the_main_window(cx: &mut TestAppContext) {
    let (_, main, cx) = every_region(cx);
    let stops = walks_both_ways(cx, 12);
    let places = places(&stops, &main, cx);
    let reached: BTreeSet<&str> = places.iter().map(String::as_str).collect();
    for region in [
        "title band",
        "sidebar",
        "chat tabs",
        "composer",
        "right panel",
        "dock",
    ] {
        assert!(
            reached.contains(region),
            "Tab never reached the {region}; it reached {places:?}"
        );
    }
}

#[gpui::test]
fn tab_and_shift_tab_reach_the_rows_of_the_agents_tab(cx: &mut TestAppContext) {
    let (_, main, cx) = every_region(cx);
    let review = main.read_with(cx, |main, _| main.review().clone());
    review.update(cx, |review, cx| {
        review.update_view(
            workspace_id(SELECTED),
            |view| view.tab = PanelTab::Agents,
            cx,
        );
    });
    draw(cx);
    let stops = walks_both_ways(cx, 12);
    let places = places(&stops, &main, cx);
    // The crowded Workspace has several Sessions, each a row and a stop;
    // the Agents tab has no tools, so the right panel's stops are its rows.
    let in_panel = places
        .iter()
        .filter(|place| *place == "right panel")
        .count();
    assert!(
        in_panel >= 3,
        "Tab reached {in_panel} stops in the right panel; it reached {places:?}"
    );
}

#[gpui::test]
fn tab_and_shift_tab_reach_every_control_in_settings(cx: &mut TestAppContext) {
    let (app, _, cx) = every_region(cx);
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route::to(Pane::General)), cx);
    });
    draw(cx);
    walks_both_ways(cx, 8);
}

#[gpui::test]
fn tab_and_shift_tab_reach_appearance_s_segmented_controls(cx: &mut TestAppContext) {
    let (app, _, cx) = every_region(cx);
    app.update(cx, |app, cx| {
        app.show(View::Settings(Route::to(Pane::Appearance)), cx);
    });
    draw(cx);
    // Theme, contrast and motion are one stop each, beside the pickers,
    // fields and switches below them.
    walks_both_ways(cx, 8);
}
