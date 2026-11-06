//! A Folder's mode in the views (ADR 0093): the lock a read-only Folder
//! shows, the menu that picks Read and write or Read only, and the button
//! that attaches a Folder with that menu.

use ensemblr_ui::tooltip::Tipped as _;
use std::rc::Rc;

use concierge_core::FolderMode;
use ensemblr_ui::parts::Dense as _;
use gpui::assets::IconName as Lucide;
use gpui::{Anchor, App, Context, ElementId, IntoElement, Window, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu};
use gpui_component::{Disableable as _, Icon};

use crate::model::folder_mode::{ModeChoice, attach_choices};
use crate::ui::access::choice;

/// How wide the menu is: room for the longest line under a choice.
const MENU_WIDTH: f32 = 300.;

/// The glyph a read-only Folder shows in place of its folder. Its SVG is
/// one `crate::ui::assets` serves, or the icon draws nothing.
pub(crate) const READ_ONLY_GLYPH: Lucide = Lucide::Lock;

/// The tooltip of the button that opens an attached Folder's menu.
pub(crate) const MODE_TOOLTIP: &str = "Read and write or read only";

/// `menu` holding `choices`, each with the line saying what it lets Claude
/// do. `pick` runs with the mode picked, unless it is the checked one.
pub(crate) fn mode_menu(
    menu: PopupMenu,
    choices: [ModeChoice; 2],
    pick: impl Fn(FolderMode, &mut Window, &mut App) + 'static,
) -> PopupMenu {
    let pick = Rc::new(pick);
    let menu = menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH));
    choices.into_iter().fold(menu, |menu, mode| {
        let item = choice(
            MENU_WIDTH,
            mode.label(),
            mode.detail,
            mode.checked,
            !mode.enabled,
        );
        if mode.checked {
            return menu.item(item);
        }
        let pick = pick.clone();
        menu.item(item.on_click(move |_, window, cx| pick(mode.mode, window, cx)))
    })
}

/// The leading button of an attached Folder's chip: its folder, or the lock
/// when Claude only reads it, opening the menu `menu` builds from its
/// `anchor` corner unless `disabled`.
pub(crate) fn mode_button(
    id: impl Into<ElementId>,
    glyph: Icon,
    disabled: bool,
    anchor: Anchor,
    menu: impl Fn(PopupMenu, &mut Window, &mut Context<'_, PopupMenu>) -> PopupMenu + 'static,
) -> impl IntoElement {
    Button::new(id)
        .ghost()
        .dense()
        .icon(glyph)
        .tip(MODE_TOOLTIP)
        .disabled(disabled)
        .dropdown_menu_with_anchor(anchor, menu)
}

/// A button that attaches a Folder: `button`, disabled when `disabled`,
/// opening the two modes to attach it with from its `anchor` corner.
/// `attach` runs with the one picked.
pub(crate) fn attach_menu_button(
    button: Button,
    disabled: bool,
    anchor: Anchor,
    attach: impl Fn(FolderMode, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let attach = Rc::new(attach);
    button
        .disabled(disabled)
        .dropdown_menu_with_anchor(anchor, move |menu, _, _| {
            let attach = attach.clone();
            mode_menu(menu, attach_choices(), move |mode, window, cx| {
                attach(mode, window, cx);
            })
        })
}
