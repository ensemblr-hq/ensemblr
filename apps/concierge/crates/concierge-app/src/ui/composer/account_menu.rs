//! The composer's Account button and its menu: the Machine's Accounts and
//! This Machine only, the Task's checked, each with the server it syncs
//! through. The button shows until the first message and only once the
//! Machine has two Accounts (ADR 0097, 0099); after that the sidebar's
//! groups say where the Task lives.

use ensemblr_ui::tooltip::Tipped as _;
use std::rc::Rc;

use concierge_core::AccountChoice;
use ensemblr_ui::menu::Menu;
use ensemblr_ui::parts::{Dense as _, MenuCaret as _};
use gpui::assets::IconName as Lucide;
use gpui::{App, Entity, IntoElement, Styled as _, Window, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu};
use gpui_component::{Disableable as _, Icon};

use crate::model::placement::{Accounts, CHIP_TOOLTIP, offers_account, short_name};
use crate::state::composer::ComposerState;
use crate::state::task::TaskModel;
use crate::ui::access::{ICON_LEAD, MENU_WIDTH, choice_extra, choice_with_icon};

/// What picking a place does.
type Choose = Rc<dyn Fn(AccountChoice, &mut App)>;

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
    let state = state.clone();
    let choose: Choose = Rc::new(move |account, cx| {
        state.update(cx, |state, cx| state.set_account(account, cx));
    });
    Some(
        Button::new("account")
            .dense()
            .ghost()
            .icon(account_icon(current))
            .label(short_name(&accounts.name(current)))
            .max_w(px(CHIP_MAX_WIDTH))
            .loading(task.is_changing_account())
            .disabled(task.is_sending())
            .menu_caret(task.is_sending())
            .tip(tooltip)
            .dropdown_menu(move |menu, window, cx| {
                account_menu(menu, current, &accounts, &choose, window, cx)
            }),
    )
}

/// How wide the chip grows before its label is cut short: room for an
/// address's own part and its domain's first label, as the sidebar shows them.
pub(crate) const CHIP_MAX_WIDTH: f32 = 260.;

/// Every place, with `current` checked. Picking the checked one does
/// nothing.
pub(crate) fn account_menu(
    menu: PopupMenu,
    current: AccountChoice,
    accounts: &Accounts,
    choose: &Choose,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    // Rows come from the Machine's Accounts, so a long list may scroll.
    accounts
        .choices()
        .into_iter()
        .fold(Menu::new(), |rows, choice| {
            let checked = choice == current;
            let choose = Rc::clone(choose);
            let detail = accounts.detail(choice);
            let extra = choice_extra(MENU_WIDTH, ICON_LEAD, &detail);
            rows.tall_item(
                choice_with_icon(
                    MENU_WIDTH,
                    Some(account_icon(choice)),
                    accounts.name(choice),
                    detail,
                    checked,
                    false,
                )
                .on_click(move |_, _, cx| {
                    if !checked {
                        choose(choice, cx);
                    }
                }),
                extra,
            )
        })
        .build(menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)), window, cx)
}
