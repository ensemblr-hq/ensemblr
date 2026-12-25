//! A Folder's mode in the views (ADR 0093): the lock a read-only Folder
//! shows, the menu that picks Read and write or Read only, and the button
//! that attaches a Folder with that menu.

use ensemblr_ui::tooltip::Tipped as _;
use std::rc::Rc;

use concierge_core::FolderMode;
use ensemblr_ui::parts::{Dense as _, MenuCaret as _};
use gpui::assets::IconName as Lucide;
use gpui::{Anchor, App, Context, ElementId, IntoElement, Window, px};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu};
use gpui_component::{Disableable as _, Icon};

use crate::model::folder_mode::{ModeChoice, attach_choices};
use crate::ui::access::{choice, choice_extra};
use crate::words::msg;
use ensemblr_lang::Msg;
use ensemblr_ui::menu::Menu;

/// How wide the menu is: room for the longest line under a choice.
const MENU_WIDTH: f32 = 300.;

/// The glyph a read-only Folder shows in place of its folder. Its SVG is
/// one `crate::ui::assets` serves, or the icon draws nothing.
pub(crate) const READ_ONLY_GLYPH: Lucide = Lucide::Lock;

/// The tooltip of the button that opens an attached Folder's menu.
pub(crate) const MODE_TOOLTIP: Msg = msg("projects-mode-tooltip");

/// `menu` holding `choices`, each with the line saying what it lets Claude
/// do. `pick` runs with the mode picked, unless it is the checked one.
pub(crate) fn mode_menu(
    menu: PopupMenu,
    choices: [ModeChoice; 2],
    window: &Window,
    cx: &App,
    pick: impl Fn(FolderMode, &mut Window, &mut App) + 'static,
) -> PopupMenu {
    let pick = Rc::new(pick);
    choices
        .into_iter()
        .fold(Menu::new(), |rows, mode| {
            let extra = choice_extra(MENU_WIDTH, 0., mode.detail);
            let item = choice(
                MENU_WIDTH,
                mode.label(),
                mode.detail,
                mode.checked,
                !mode.enabled,
            );
            if mode.checked {
                return rows.tall_item(item, extra);
            }
            let pick = pick.clone();
            rows.tall_item(
                item.on_click(move |_, window, cx| pick(mode.mode, window, cx)),
                extra,
            )
        })
        .build(menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)), window, cx)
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

/// A button that attaches a Folder: `button` with its caret, disabled when
/// `disabled`, opening the two modes to attach it with from its `anchor` corner.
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
        .menu_caret(disabled)
        .dropdown_menu_with_anchor(anchor, move |menu, window, cx| {
            let attach = attach.clone();
            mode_menu(
                menu,
                attach_choices(),
                window,
                cx,
                move |mode, window, cx| {
                    attach(mode, window, cx);
                },
            )
        })
}
