//! The questions before another Machine is signed out, or before this one
//! forgets an Account its server can't be told about: either needs a new
//! code to sign in again, so they are asked first. Cancel, Escape or
//! clicking away signs nothing out. Signing this Machine out has a dialog of
//! its own (`ui::placement`). A new Recovery key is asked about too, because
//! the old one stops working.

use concierge_core::{AccountId, MachineId};
use ensemblr_ui::dialog::{self, Question};
use gpui::{App, Entity, SharedString, Window};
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
    let named = [("name", name.as_str().into())];
    ask(
        tr_with("account-confirm-sign-out-title", &named).into(),
        tr_with("account-confirm-sign-out-description", &named).into(),
        tr("account-confirm-sign-out-ok"),
        move |cx| model.update(cx, |model, cx| model.sign_out_machine(account, machine, cx)),
        window,
        cx,
    );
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
    ask(
        NEW_KEY_TITLE.into(),
        description.into(),
        tr("account-confirm-new-key-ok"),
        move |cx| model.update(cx, |model, cx| model.new_recovery_key(account, cx)),
        window,
        cx,
    );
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
    ask(
        tr_with("account-confirm-remove-title", &[("email", email.into())]).into(),
        tr("account-confirm-remove-description").into(),
        tr("account-confirm-remove-ok"),
        move |cx| model.update(cx, |model, cx| model.forget_account(account, cx)),
        window,
        cx,
    );
}

/// Asks before forgetting the Account on this Machine alone, when the
/// server can't be told.
pub(super) fn forget_here(
    account: AccountId,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    ask(
        tr("account-confirm-forget-title").into(),
        tr("account-confirm-forget-description").into(),
        tr("account-confirm-forget-ok"),
        move |cx| model.update(cx, |model, cx| model.forget_account(account, cx)),
        window,
        cx,
    );
}

/// Asks `title` over `description`, with `ok` in red, and calls `act` when
/// the user presses it.
fn ask(
    title: SharedString,
    description: SharedString,
    ok: &'static str,
    act: impl FnOnce(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    dialog::confirm(
        Question {
            title,
            description,
            ok: ok.into(),
            variant: ButtonVariant::Danger,
        },
        act,
        window,
        cx,
    );
}
