//! The questions before a Machine is signed out: it needs a new code to
//! sign in again, so they are asked first. Cancel, Escape or clicking away
//! signs nothing out.

use concierge_core::{AccountId, MachineId};
use gpui::{App, Entity, Window};
use gpui_component::WindowExt as _;
use gpui_component::button::ButtonVariant;

use crate::state::account::AccountModel;

/// Asks before signing the Machine `name` out of the Account.
pub(super) fn sign_out_machine(
    name: String,
    account: AccountId,
    machine: MachineId,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_alert_dialog(cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title(format!("Sign {name} out?"))
            .description(format!(
                "{name} stops using the Account and needs a new code to sign in again."
            ))
            .ok_text("Sign out")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.sign_out_machine(account, machine, cx));
                true
            })
    });
}

/// Asks before signing this Machine out of the Account.
pub(super) fn sign_out_this_machine(
    account: AccountId,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_alert_dialog(cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title("Sign this Machine out?")
            .description(
                "This Machine stops using the Account and needs a new code to sign in again. \
                 Everything on it stays.",
            )
            .ok_text("Sign out")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.sign_out_this_machine(account, cx));
                true
            })
    });
}

/// Asks before forgetting the Account on this Machine alone, when the
/// server can't be told.
pub(super) fn forget_here(
    account: AccountId,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    window.open_alert_dialog(cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title("Sign out here only?")
            .description(
                "The server couldn't be told, so it will keep listing this Machine and refuse \
                 its next sign-in until another Machine or the server's operator signs it out.",
            )
            .ok_text("Sign out here only")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.forget_account(account, cx));
                true
            })
    });
}
