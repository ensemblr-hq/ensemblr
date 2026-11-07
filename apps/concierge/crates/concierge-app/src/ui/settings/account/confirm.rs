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

/// Asks before a new Recovery key replaces the one `email`'s Account has:
/// the old one stops working.
pub(super) fn new_recovery_key(
    account: AccountId,
    email: &str,
    model: Entity<AccountModel>,
    window: &mut Window,
    cx: &mut App,
) {
    let description = format!("For {email}. {NEW_KEY_NOTE}");
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title(NEW_KEY_TITLE)
            .description(description.clone())
            .ok_text("Make a new key")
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
    let title = format!("Remove {email} from this Machine?");
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let model = model.clone();
        alert
            .confirm()
            .title(title.clone())
            .description(
                "Its Tasks and Projects leave this Machine, and so do the changes that never \
                 reached the Sync server. The server keeps what it already has.",
            )
            .ok_text("Remove")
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
            .title("Sign out on this Machine only?")
            .description(
                "This Account's Tasks and Projects leave this Machine. The Sync server \
                 couldn't be told, so it still lists this Machine and refuses this Machine's \
                 next sign-in until another Machine or the server's operator signs it out.",
            )
            .ok_text("Sign out on this Machine only")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.forget_account(account, cx));
                true
            })
    });
}
