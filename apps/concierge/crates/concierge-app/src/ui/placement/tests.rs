use concierge_client::AccountThing;
use concierge_core::AccountChoice;
use ensemblr_ui::dialog;
use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use gpui_component::WindowExt as _;
use serde_json::json;

use crate::model::placement::MovedKind;
use crate::state::fake_daemon::{FakeDaemon, done, refused, wait_until};
use crate::state::placement::tests::{HOME, connected, entry, home, this_machine};

/// Builds an empty rooted window for the real placement dialogs, with `cx`.
fn dialog_window(cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    draw_dialog(window);
    window
}

/// Draws the deferred dialog changes in `window`.
fn draw_dialog(window: &mut VisualTestContext) {
    for _ in 0..3 {
        window.run_until_parked();
        window.update(|window, cx| window.draw(cx).clear(cx));
    }
}

/// The placement operation whose refusal the shell must retain after leaving.
#[derive(Clone, Copy)]
enum RefusedOperation {
    Move,
    IntermediateMove,
    SignOut,
    BusyAccounts,
}

/// Opens `operation` for `app` and its `accounts` in the fixture `window`.
fn show_operation(
    operation: RefusedOperation,
    app: &gpui::Entity<crate::state::app::AppState>,
    accounts: &gpui::Entity<crate::state::account::AccountModel>,
    window: &mut VisualTestContext,
) {
    if matches!(operation, RefusedOperation::Move) {
        window.update(|window, cx| {
            crate::ui::placement::open_move(
                app.clone(),
                AccountThing::Skill {
                    id: "taxes".into(),
                    from: AccountChoice::Account(home()),
                },
                MovedKind::Skill,
                "taxes",
                AccountChoice::Account(home()),
                window,
                cx,
            );
        });
    } else {
        window.update(|window, cx| {
            crate::ui::placement::open_sign_out(
                app.clone(),
                accounts.clone(),
                &entry(HOME, "ada@home.example", vec![this_machine()]),
                window,
                cx,
            );
        });
    }
}

/// Runs `operation` through its real dialog, dismisses it before the refused
/// reply, and verifies one notification without closing a newer dialog.
fn refusal_after_leaving(operation: RefusedOperation, cx: &mut TestAppContext) {
    let (release, held) = std::sync::mpsc::channel();
    let held = std::sync::Mutex::new(held);
    let gate = match operation {
        RefusedOperation::Move | RefusedOperation::IntermediateMove => "move_to_account",
        RefusedOperation::SignOut | RefusedOperation::BusyAccounts => "sign_out_account",
    };
    let fake = FakeDaemon::start_concurrent(move |request| match request["type"].as_str() {
        Some("list_skills") => {
            let skills = if matches!(operation, RefusedOperation::IntermediateMove) {
                json!([{"name":"taxes","description":"Taxes","enabled":true,"account":HOME}])
            } else {
                json!([])
            };
            json!({"ok":{"type":"skills","skills":{"concierge":skills,"directory":"/data/skills","harnesses":[]}}})
        }
        Some(kind) if kind == gate => {
            held.lock()
                .expect("gate lock")
                .recv()
                .expect("release refusal");
            refused("invalid_request", "Placement refused")
        }
        _ => done(),
    });
    let (app, accounts, _runtime) = connected(&fake, cx);
    let window = dialog_window(cx);
    show_operation(operation, &app, &accounts, window);
    draw_dialog(window);
    let handle = window.update(|window, _| window.window_handle());
    if matches!(operation, RefusedOperation::BusyAccounts) {
        wait_until(window, |_| fake.requests("list_skills").len() == 1);
        accounts.update(window, |accounts, cx| {
            assert!(
                accounts.sign_out_this_machine(
                    crate::state::placement::tests::WORK
                        .parse()
                        .expect("Work Account"),
                    cx
                )
            );
        });
        wait_until(window, |_| fake.requests(gate).len() == 1);
        window.update(|window, cx| {
            dialog::submit(window, cx);
            dialog::dismiss(window, cx);
        });
    } else {
        wait_until(window, |cx| {
            cx.update_window(handle, |_, window, cx| dialog::submit(window, cx))
                .expect("dialog window");
            fake.requests(gate).len() == 1
        });
        window.update(dialog::dismiss);
    }
    draw_dialog(window);
    window.update(|window, cx| {
        dialog::confirm(
            dialog::Question {
                title: "New question".into(),
                description: "Still waiting".into(),
                ok: "Keep".into(),
                variant: gpui_component::button::ButtonVariant::Danger,
            },
            |_| {},
            window,
            cx,
        );
    });
    draw_dialog(window);
    if !matches!(operation, RefusedOperation::BusyAccounts) {
        release.send(()).expect("release refused operation");
    }
    wait_until(window, |cx| {
        cx.update_window(handle, |_, window, cx| window.notifications(cx).len() == 1)
            .expect("notification window")
    });
    draw_dialog(window);
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        1
    );
    if matches!(operation, RefusedOperation::IntermediateMove) {
        assert_eq!(fake.requests("sign_out_account").len(), 0);
    }
    if matches!(operation, RefusedOperation::BusyAccounts) {
        assert_eq!(fake.requests("sign_out_account").len(), 1);
        assert_eq!(
            fake.requests("sign_out_account")[0]["account"],
            json!(crate::state::placement::tests::WORK)
        );
        release.send(()).expect("release Accounts operation");
    }
}

#[gpui::test]
fn a_move_refusal_after_dismissal_notifies_without_closing_a_new_dialog(cx: &mut TestAppContext) {
    refusal_after_leaving(RefusedOperation::Move, cx);
}

#[gpui::test]
fn an_intermediate_move_refusal_after_dismissal_notifies_without_signing_out(
    cx: &mut TestAppContext,
) {
    refusal_after_leaving(RefusedOperation::IntermediateMove, cx);
}

#[gpui::test]
fn a_sign_out_refusal_after_dismissal_notifies_without_closing_a_new_dialog(
    cx: &mut TestAppContext,
) {
    refusal_after_leaving(RefusedOperation::SignOut, cx);
}

#[gpui::test]
fn a_busy_accounts_refusal_after_dismissal_notifies_without_signing_out(cx: &mut TestAppContext) {
    refusal_after_leaving(RefusedOperation::BusyAccounts, cx);
}

#[gpui::test]
fn a_move_refusal_stays_visible_through_target_changes_and_a_successful_retry(
    cx: &mut TestAppContext,
) {
    let count = std::sync::atomic::AtomicUsize::new(0);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("move_to_account") if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 => {
            refused("invalid_request", "Placement refused")
        }
        _ => done(),
    });
    let (app, _accounts, _runtime) = connected(&fake, cx);
    let window = dialog_window(cx);
    let model = window.update(|window, cx| {
        crate::ui::placement::open_move(
            app,
            AccountThing::Skill {
                id: "taxes".into(),
                from: AccountChoice::Account(home()),
            },
            MovedKind::Skill,
            "taxes",
            AccountChoice::Account(home()),
            window,
            cx,
        )
    });
    draw_dialog(window);
    window.update(dialog::submit);
    wait_until(window, |cx| {
        model.read_with(cx, |model, _| model.was_refused())
    });
    draw_dialog(window);
    assert!(window.debug_bounds("dialog-reason").is_some());
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        0
    );
    model.update(window, |model, cx| {
        model.set_target(AccountChoice::ThisMachineOnly, cx);
    });
    draw_dialog(window);
    assert!(model.read_with(window, |model, _| model.was_refused()));
    assert!(window.debug_bounds("dialog-reason").is_some());
    window.update(dialog::submit);
    let handle = window.update(|window, _| window.window_handle());
    wait_until(window, |cx| {
        cx.update_window(handle, |_, window, cx| !window.has_active_dialog(cx))
            .expect("dialog window")
    });
    assert_eq!(fake.requests("move_to_account").len(), 2);
    assert!(!model.read_with(window, |model, _| model.was_refused()));
}

#[gpui::test]
fn a_sign_out_refusal_shows_one_reason_and_a_successful_retry_closes_it(cx: &mut TestAppContext) {
    let count = std::sync::atomic::AtomicUsize::new(0);
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("list_skills") => {
            json!({"ok":{"type":"skills","skills":{"concierge":[],"directory":"/data/skills","harnesses":[]}}})
        }
        Some("sign_out_account")
            if count.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 =>
        {
            refused("invalid_request", "Placement refused")
        }
        Some("sign_out_account") => {
            json!({"ok":{"type":"accounts","status":{"accounts":[],"signing_in":null}}})
        }
        _ => done(),
    });
    let (app, accounts, _runtime) = connected(&fake, cx);
    let window = dialog_window(cx);
    window.update(|window, cx| {
        super::open_sign_out(
            app,
            accounts.clone(),
            &entry(HOME, "ada@home.example", vec![this_machine()]),
            window,
            cx,
        );
    });
    draw_dialog(window);
    let handle = window.update(|window, _| window.window_handle());
    wait_until(window, |cx| {
        if accounts.read_with(cx, |accounts, _| accounts.failure().is_some()) {
            return true;
        }
        cx.update_window(handle, |_, window, cx| dialog::submit(window, cx))
            .expect("dialog window");
        false
    });
    draw_dialog(window);
    assert!(window.debug_bounds("dialog-reason").is_some());
    assert!(window.update(gpui_component::WindowExt::has_active_dialog));
    assert_eq!(
        window.update(|window, cx| window.notifications(cx).len()),
        0
    );
    window.update(dialog::submit);
    wait_until(window, |cx| {
        cx.update_window(handle, |_, window, cx| !window.has_active_dialog(cx))
            .expect("dialog window")
    });
    assert_eq!(fake.requests("sign_out_account").len(), 2);
    assert!(accounts.read_with(window, |accounts, _| accounts.failure().is_none()));
}
