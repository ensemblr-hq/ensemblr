//! The composer's Account button and its menu: the Machine's Accounts and
//! This Machine only, the Task's checked, each with the server it syncs
//! through. The button shows until the first message and only once the
//! Machine has two Accounts (ADR 0097, 0099); after that the sidebar's
//! groups say where the Task lives.

use concierge_core::AccountChoice;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::settings_parts::choices::Lead;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use gpui::{Anchor, App, Entity, IntoElement, Styled as _, px};
use gpui_component::Icon;
use gpui_component::button::{Button, ButtonVariants as _};

use crate::model::placement::{CHIP_TOOLTIP, offers_account, short_name};
use crate::state::composer::ComposerState;
use crate::state::task::TaskModel;
use crate::ui::settings::choices::{Pick, PickRow, wide_pick_button};

/// The icon for `choice`: a person for an Account, a screen for This
/// Machine only.
pub(crate) fn account_icon(choice: AccountChoice) -> Icon {
    match choice {
        AccountChoice::Account(_) => Icon::new(Lucide::CircleUser),
        AccountChoice::ThisMachineOnly => Icon::new(Lucide::Monitor),
    }
}

/// The Account `task` goes to with its first message, and the menu that
/// changes it. Only while the Task has had no message, can be written to,
/// and the Machine has two Accounts.
///
/// A long address stops short of the model picker; the tooltip and the menu
/// name it in full.
///
/// `task` is the Task, `state` the composer's, and `cx` reads both; `None`
/// when there is no choice to make.
pub(crate) fn account_picker(
    task: &Entity<TaskModel>,
    state: &Entity<ComposerState>,
    cx: &App,
) -> Option<impl IntoElement> {
    let task = task.read(cx);
    let accounts = task.app().read(cx).accounts().clone();
    let info = task.info()?;
    if !offers_account(info.can_change_account, task.can_write(), &accounts) {
        return None;
    }
    let current = info.account;
    let tooltip = format!(
        "{}\n{}\n{}",
        accounts.name(current),
        accounts.detail(current),
        CHIP_TOOLTIP
    );
    let choices = accounts.choices();
    let state = state.clone();
    Some(wide_pick_button(
        Button::new("account")
            .dense()
            .ghost()
            .icon(account_icon(current))
            .max_w(px(CHIP_MAX_WIDTH))
            .loading(task.is_changing_account())
            .tip(tooltip),
        short_name(&accounts.name(current)),
        Anchor::TopLeft,
        task.is_sending(),
        choices,
        move |_, &choice, _| PickRow {
            pick: Pick {
                label: accounts.name(choice).into(),
                detail: accounts.detail(choice).into(),
                checked: choice == current,
            },
            lead: Some(Lead::icon(account_icon(choice))),
            disabled: false,
            separate: false,
        },
        move |&choice, _, cx| state.update(cx, |state, cx| state.set_account(choice, cx)),
    ))
}

/// How wide the chip grows before its label is cut short: room for an
/// address's own part and its domain's first label, as the sidebar shows them.
pub(crate) const CHIP_MAX_WIDTH: f32 = 260.;
