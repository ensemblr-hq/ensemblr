//! The rows the app draws itself, on the keyboard: a sidebar row a click
//! gave the keyboard passes it on with ↑ and ↓, wearing the accent ring
//! once a key moved it, and Enter opens the row's Workspace; every ring
//! Tab shows in the Main window is at least the 28 px floor.

use ensemblr_ui::focus::RING;
use ensemblr_ui::parts::DENSE_CONTROL;
use gpui::{
    Entity, KeyUpEvent, Keystroke, Modifiers, MouseButton, TestAppContext, VisualTestContext, px,
};

use super::tab_order::{draw, every_region};
use crate::model::sidebar::Row;
use crate::model::workspaces::testing::workspace_id;
use crate::ui::main_window::MainWindow;

/// Presses and lets go of `key`: GPUI clicks a focused row on the release,
/// which `simulate_keystrokes` doesn't send.
fn press(key: &'static str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse(key).unwrap(),
    });
    draw(cx);
}

/// The sidebar row the keyboard is on.
fn keyboard_row(main: &Entity<MainWindow>, cx: &mut VisualTestContext) -> Option<Row> {
    cx.update(|window, cx| main.read(cx).sidebar().read(cx).keyboard_row(window, cx))
}

#[gpui::test]
fn a_clicked_sidebar_row_passes_the_keyboard_on_with_the_ring_and_enter_opens(
    cx: &mut TestAppContext,
) {
    let (app, main, cx) = every_region(cx);
    let clicked = workspace_id(6);
    let row = ensemblr_ui::probe::bounds(&format!("workspace-{clicked}"))
        .expect("the crowded sidebar shows Workspace 6");
    cx.simulate_click(row.center(), Modifiers::none());
    draw(cx);
    assert!(
        matches!(keyboard_row(&main, cx), Some(Row::Workspace { id, .. }) if id == clicked),
        "the click gave the row the keyboard"
    );
    assert!(cx.debug_bounds(RING).is_none(), "a click shows no ring");

    // Down to the next Workspace, past any Project header between.
    let mut next = None;
    for _ in 0..4 {
        press("down", cx);
        if let Some(Row::Workspace { id, .. }) = keyboard_row(&main, cx) {
            next = Some(id);
            break;
        }
    }
    let next = next.expect("down reached another Workspace");
    assert_ne!(next, clicked);
    let ring = cx
        .debug_bounds(RING)
        .expect("a row a key moved to wears the ring");
    assert!(ring.size.height >= px(DENSE_CONTROL), "{ring:?}");

    press("enter", cx);
    assert_eq!(app.read_with(cx, |app, _| app.selected()), Some(next));
}

#[gpui::test]
fn every_ring_tab_shows_in_the_main_window_is_at_least_28_px(cx: &mut TestAppContext) {
    let (_, _, cx) = every_region(cx);
    let mut ringed = 0;
    for _ in 0..120 {
        cx.simulate_keystrokes("tab");
        draw(cx);
        if let Some(ring) = cx.debug_bounds(RING) {
            ringed += 1;
            assert!(
                ring.size.height >= px(DENSE_CONTROL),
                "a ringed row is {} tall, under the 28 px floor",
                ring.size.height
            );
        }
    }
    assert!(ringed > 10, "only {ringed} rows Tab reached wore the ring");
}

#[gpui::test]
fn a_right_clicked_rows_menu_keeps_the_keyboard(cx: &mut TestAppContext) {
    let (_, _, cx) = every_region(cx);
    let row = ensemblr_ui::probe::bounds(&format!("workspace-{}", workspace_id(6)))
        .expect("the crowded sidebar shows Workspace 6");
    cx.simulate_mouse_down(row.center(), MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(row.center(), MouseButton::Right, Modifiers::none());
    draw(cx);
    let in_menu = cx.update(|window, _| {
        window
            .context_stack()
            .iter()
            .any(|context| format!("{context:?}").contains("PopupMenu"))
    });
    assert!(in_menu, "the menu has the keyboard, so ↑ and ↓ move in it");
}

#[gpui::test]
fn enter_in_the_sidebar_filter_opens_the_first_match(cx: &mut TestAppContext) {
    let (app, main, cx) = every_region(cx);
    let search = ensemblr_ui::probe::bounds("search-workspaces").expect("the search button shows");
    cx.simulate_click(search.center(), Modifiers::none());
    draw(cx);
    let before = app.read_with(cx, |app, _| app.selected());
    cx.simulate_input("Status marks");
    draw(cx);
    press("enter", cx);
    let selected = app.read_with(cx, |app, _| app.selected());
    assert_ne!(selected, before, "Enter opened nothing");
    assert!(
        matches!(keyboard_row(&main, cx), Some(Row::Workspace { id, .. }) if Some(id) == selected),
        "the keyboard isn't on the opened row"
    );
}
