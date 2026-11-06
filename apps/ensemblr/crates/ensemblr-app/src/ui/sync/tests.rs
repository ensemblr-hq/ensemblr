//! The Account sheet keeps a new Account's Recovery key on screen until
//! the user says they kept it.

use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;

use super::account::show_account;
use crate::state::app::AppState;
use crate::state::sync::account::Step;

fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    window
}

fn open_at(step: Step, window: &mut VisualTestContext) {
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    window.update(|window, cx| {
        let sheet = show_account(&app, window, cx);
        sheet.update(cx, |sheet, cx| {
            sheet.showing(step, ["", "", ""], None, window, cx)
        });
    });
    window.run_until_parked();
}

#[gpui::test]
fn escape_leaves_the_recovery_key_on_screen(cx: &mut TestAppContext) {
    let window = window(cx);
    open_at(
        Step::Key {
            recovery_key: "K7QD-2MXP".to_owned(),
        },
        window,
    );
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(window.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui::test]
fn escape_closes_the_sheet_at_its_other_steps(cx: &mut TestAppContext) {
    let window = window(cx);
    open_at(Step::Start, window);
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(!window.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui::test]
fn enter_on_the_recovery_key_says_it_was_kept(cx: &mut TestAppContext) {
    let window = window(cx);
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let sheet = window.update(|window, cx| {
        let sheet = show_account(&app, window, cx);
        sheet.update(cx, |sheet, cx| {
            let key = Step::Key {
                recovery_key: "K7QD-2MXP".to_owned(),
            };
            sheet.showing(key, ["", "", ""], None, window, cx);
        });
        sheet
    });
    window.run_until_parked();
    let inside = window.update(|window, cx| sheet.read(cx).focus.contains_focused(window, cx));
    assert!(inside, "the sheet holds the keyboard");
    window.simulate_keystrokes("enter");
    window.run_until_parked();
    assert!(!window.update(|_, cx| sheet.read(cx).must_stay_open()));
}
