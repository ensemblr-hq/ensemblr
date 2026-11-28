//! The questions before another Machine is signed out, or before this one
//! forgets an Account its server can't be told about: either needs a new
//! code to sign in again, so they are asked first. Cancel, Escape or
//! clicking away signs nothing out. Signing this Machine out has a dialog of
//! its own (`ui::placement`). A new Recovery key is asked about too, because
//! the old one stops working.

use concierge_core::{AccountId, MachineId};
use ensemblr_ui::dialog::{self, Size};
use gpui::{App, Entity, Window};
use gpui_component::button::ButtonVariant;

use crate::model::keys::{NEW_KEY_NOTE, NEW_KEY_TITLE};
use crate::state::account::AccountModel;
use crate::words::{tr, tr_with};

/// Asks before signing the Machine `name` out of the Account.
pub(super) fn sign_out_machine(
    name: String,
    account: AccountId,
    machine: MachineId,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title(tr_with(
                "account-confirm-sign-out-title",
                &[("name", name.as_str().into())],
            ))
            .description(tr_with(
                "account-confirm-sign-out-description",
                &[("name", name.as_str().into())],
            ))
            .ok_text(tr("account-confirm-sign-out-ok"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.sign_out_machine(account, machine, cx));
                true
            })
    });
}

/// Asks before a new Recovery key replaces the one `email`'s Account has:
/// the old one stops working.
pub(super) fn new_recovery_key(
    account: AccountId,
    email: &str,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    let description = tr_with(
        "account-confirm-new-key-description",
        &[("email", email.into()), ("note", NEW_KEY_NOTE.into())],
    );
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title(NEW_KEY_TITLE)
            .description(description.clone())
            .ok_text(tr("account-confirm-new-key-ok"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.new_recovery_key(account, cx));
                true
            })
    });
}

/// Asks before removing `email`'s Account, which another Machine signed
/// this one out of, from this Machine with the changes its server never
/// got.
pub(super) fn remove_here(
    account: AccountId,
    email: &str,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    let title = tr_with("account-confirm-remove-title", &[("email", email.into())]);
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title(title.clone())
            .description(tr("account-confirm-remove-description"))
            .ok_text(tr("account-confirm-remove-ok"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.forget_account(account, cx));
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
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title(tr("account-confirm-forget-title"))
            .description(tr("account-confirm-forget-description"))
            .ok_text(tr("account-confirm-forget-ok"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.forget_account(account, cx));
                true
            })
    });
}
