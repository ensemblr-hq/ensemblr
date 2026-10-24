//! The menus, from the table (phase 7, Builder B): the macOS menu bar
//! (ADR 0063's shape: the app menu, then File, Edit, View, Window and
//! Help), the Linux title-band menu with the same five, and the Workspace
//! row and card menu. No menu starts or ends with a separator.

use ensemblr_core::WorkspaceId;
use gpui::{App, Context, Window};
use gpui_component::menu::PopupMenu;

use super::Ctx;

/// Sets the macOS menu bar, with Open at Login checked when `open_at_login`
/// says. The start calls it once, and again when that setting changes;
/// nothing else rebuilds it (AppKit asks `is_action_available` for each
/// item).
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn set_menu_bar(open_at_login: bool, cx: &mut App) {
    let _ = (open_at_login, cx);
    unimplemented!("phase 7, Builder B")
}

/// `menu` with the Linux title-band menu's five submenus, items disabled
/// where `ctx` says.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn main_menu(
    menu: PopupMenu,
    ctx: &Ctx,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let _ = (menu, ctx, window, cx);
    unimplemented!("phase 7, Builder B")
}

/// `menu` with `workspace`'s row and card menu.
#[expect(clippy::unimplemented, reason = "phase 7 step 0: Builder B implements")]
pub(crate) fn workspace_menu(
    menu: PopupMenu,
    ctx: &Ctx,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let _ = (menu, ctx, workspace, window, cx);
    unimplemented!("phase 7, Builder B")
}
