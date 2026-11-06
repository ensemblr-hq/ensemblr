//! The Account sheet keeps a new Account's Recovery key on screen until
//! the user says they kept it, and asks about signing out in place.

use gpui::{AppContext as _, TestAppContext, VisualTestContext};

use super::account::show_account;
use crate::state::app::AppState;
use crate::state::sync::account::{AccountSheet, Step};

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
            sheet.showing(step, ["", "", ""], None, window, cx);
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
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
}

#[gpui::test]
fn escape_closes_the_sheet_at_its_other_steps(cx: &mut TestAppContext) {
    let window = window(cx);
    open_at(Step::Start, window);
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(!window.update(gpui_component::WindowExt::has_active_dialog));
}

#[gpui::test]
fn enter_on_the_recovery_key_keeps_it_on_screen(cx: &mut TestAppContext) {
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
    assert!(
        window.update(|_, cx| sheet.read(cx).must_stay_open()),
        "only a click on \"I've kept it\" leaves the key"
    );
}

#[gpui::test]
fn escape_while_asking_to_sign_out_goes_back_to_the_account(cx: &mut TestAppContext) {
    let window = window(cx);
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let sheet = window.update(|window, cx| show_account(&app, window, cx));
    window.update(|_, cx| sheet.update(cx, AccountSheet::ask_sign_out));
    window.run_until_parked();
    assert!(window.update(|_, cx| sheet.read(cx).signing_out()));
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(
        window.update(|_, cx| sheet.read(cx).step.clone()),
        Step::Start
    );
}

#[gpui::test]
fn signing_out_with_no_daemon_says_why_and_keeps_the_question(cx: &mut TestAppContext) {
    let window = window(cx);
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let sheet = window.update(|window, cx| show_account(&app, window, cx));
    window.update(|_, cx| {
        sheet.update(cx, |sheet, cx| {
            sheet.ask_sign_out(cx);
            sheet.sign_out(cx);
        });
    });
    window.run_until_parked();
    let (step, failure, busy) = window.update(|_, cx| {
        let sheet = sheet.read(cx);
        (sheet.step.clone(), sheet.failure.clone(), sheet.busy)
    });
    assert_eq!(step, Step::SignOut { anyway: false });
    assert!(failure.is_some(), "the sheet says why");
    assert!(!busy, "the buttons come back");
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
}

#[gpui::test]
fn removing_a_collaborator_asks_in_the_sheet_and_escape_goes_back(cx: &mut TestAppContext) {
    let window = window(cx);
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let workspace = crate::model::workspaces::testing::workspace_id(1);
    let sheet = window
        .update(|window, cx| super::collaborators::show_collaborators(&app, workspace, window, cx));
    let account = ensemblr_core::AccountId::from_uuid(uuid::Uuid::from_u128(81));
    window.update(|window, cx| {
        sheet.update(cx, |sheet, cx| {
            sheet.ask_remove(account, "grace@example.com".to_owned(), window, cx);
        });
    });
    window.run_until_parked();
    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    assert!(window.update(|_, cx| sheet.read(cx).removing.is_none()));
}

#[gpui::test]
fn the_sign_in_sheet_opens_with_the_server_field_taking_the_keys(cx: &mut TestAppContext) {
    let window = window(cx);
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let sheet = window.update(|window, cx| show_account(&app, window, cx));
    window.run_until_parked();
    window.simulate_input("https://sync.test");
    window.run_until_parked();
    let typed = window.update(|_, cx| sheet.read(cx).server.read(cx).value().to_string());
    assert_eq!(typed, "https://sync.test");
}
