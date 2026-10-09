//! The Access level and Grant menus the Task view and the Automation editor
//! share. Each item names what it does; one the daemon would refuse is
//! greyed out with the reason under it.

use concierge_core::{AccessLevel, Grant};
use gpui::{App, FontWeight, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, v_flex};

use crate::model::grants::{AccessItem, GrantItem};

/// How wide the menus are, so a reason wraps instead of stretching them.
const MENU_WIDTH: f32 = 340.;

/// How wide an item's text gets: the menu less its check column and padding.
const TEXT_WIDTH: f32 = MENU_WIDTH - 56.;

/// A menu item: its name, and a line under it saying what it does or why it
/// can't be chosen.
fn choice(
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
) -> PopupMenuItem {
    let (title, detail) = (title.into(), detail.into());
    PopupMenuItem::element(move |_, cx| {
        v_flex()
            .w(px(TEXT_WIDTH))
            .py_0p5()
            .gap_0p5()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(title.clone()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail.clone()),
            )
    })
    .checked(checked)
    .disabled(disabled)
}

/// A line of small print under the items, wrapped to the menu's width.
fn note_item(note: &'static str) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        div()
            .w(px(TEXT_WIDTH))
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(note)
    })
    .disabled(true)
}

/// The Access levels in `items`, then `note`. `choose` runs with the level
/// picked, unless it is the current one.
pub(crate) fn access_menu(
    menu: PopupMenu,
    items: Vec<AccessItem>,
    note: Option<&'static str>,
    disabled: bool,
    choose: impl Fn(AccessLevel, &mut App) + Clone + 'static,
) -> PopupMenu {
    let menu = items.into_iter().fold(
        menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)),
        |menu, item| {
            let choose = choose.clone();
            let (level, current) = (item.level, item.current);
            let disabled = disabled || item.held_back;
            menu.item(
                choice(level.to_string(), item.detail(), current, disabled).on_click(
                    move |_, _, cx| {
                        if !current {
                            choose(level, cx);
                        }
                    },
                ),
            )
        },
    );
    match note {
        Some(note) => menu.separator().item(note_item(note)),
        None => menu,
    }
}

/// The Grants in `items`, then `note`. `toggle` runs with the Grant clicked
/// and whether it should now be on.
pub(crate) fn grant_menu(
    menu: PopupMenu,
    items: Vec<GrantItem>,
    note: Option<&'static str>,
    switching: impl Fn(Grant) -> bool,
    toggle: impl Fn(Grant, bool, &mut App) + Clone + 'static,
) -> PopupMenu {
    let menu = items.into_iter().fold(
        menu.min_w(px(MENU_WIDTH)).max_w(px(MENU_WIDTH)),
        |menu, item| {
            let toggle = toggle.clone();
            let (grant, on) = (item.grant, item.on);
            menu.item(
                choice(
                    grant.to_string(),
                    item.note,
                    on,
                    !item.enabled || switching(grant),
                )
                .on_click(move |_, _, cx| toggle(grant, !on, cx)),
            )
        },
    );
    match note {
        Some(note) => menu.separator().item(note_item(note)),
        None => menu,
    }
}

/// The menus as they would drop down, side by side, for the snapshots.
#[cfg(test)]
pub(crate) fn preview(
    access: gpui::Entity<PopupMenu>,
    grants: gpui::Entity<PopupMenu>,
    cx: &App,
) -> impl gpui::IntoElement {
    gpui_component::h_flex()
        .size_full()
        .items_start()
        .gap_6()
        .p_6()
        .bg(cx.theme().background)
        .child(access)
        .child(grants)
}
