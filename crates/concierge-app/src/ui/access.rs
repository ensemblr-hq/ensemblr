//! The Access level and Grant menus the Task view and the Automation editor
//! share. Each item names what it does; one the daemon would refuse is
//! greyed out with the reason under it.

use concierge_core::{AccessLevel, Grant};
use gpui::{
    App, FontWeight, InteractiveElement as _, ParentElement as _, SharedString, Styled as _, div,
    px,
};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::grants::{AccessItem, GrantItem};

/// How wide the menus are, so a reason wraps instead of stretching them.
pub(crate) const MENU_WIDTH: f32 = 340.;

/// How wide the Task header's submenus are: narrower, so they open beside
/// the header's menu on the right more often.
pub(crate) const SUBMENU_WIDTH: f32 = 300.;

/// How wide the check column is: an extra-small icon.
const CHECK_WIDTH: f32 = 12.;

/// The space between the check and an item's text.
const CHECK_GAP: f32 = 8.;

/// How wide an item's own icon is: a small icon.
const ICON_WIDTH: f32 = 14.;

/// How wide an item's text gets in a menu `width` wide: the menu less its
/// check column and padding.
fn text_width(width: f32) -> f32 {
    width - 40. - CHECK_WIDTH - CHECK_GAP
}

/// A menu item for a menu `width` wide: its name, and a line under it saying
/// what it does or why it can't be chosen. The item draws its own check,
/// beside the name: the menu's check centres on the whole item, between the
/// two lines.
pub(crate) fn choice(
    width: f32,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
) -> PopupMenuItem {
    choice_with_icon(width, None, title, detail, checked, disabled)
}

/// A [`choice`] whose title follows `icon`, such as a Harness's mark. The
/// detail lines up under the title.
pub(crate) fn choice_with_icon(
    width: f32,
    icon: Option<Icon>,
    title: impl Into<SharedString>,
    detail: impl Into<SharedString>,
    checked: bool,
    disabled: bool,
) -> PopupMenuItem {
    let (title, detail) = (title.into(), detail.into());
    // The icon takes its own column, after the check's.
    let icon_column = if icon.is_some() {
        ICON_WIDTH + CHECK_GAP
    } else {
        0.
    };
    let indent = CHECK_WIDTH + CHECK_GAP + icon_column;
    let text = text_width(width) - icon_column;
    PopupMenuItem::element(move |_, cx| {
        let check = if checked {
            Icon::new(IconName::Check)
        } else {
            Icon::empty()
        };
        let name = title.clone();
        v_flex()
            .debug_selector(move || format!("choice-{name}"))
            .py_0p5()
            .gap_0p5()
            .child(
                h_flex()
                    .gap(px(CHECK_GAP))
                    .child(check.xsmall())
                    .children(icon.clone().map(Icon::small))
                    .child(
                        div()
                            .w(px(text))
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(title.clone()),
                    ),
            )
            .child(
                div()
                    .ml(px(indent))
                    .w(px(text))
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail.clone()),
            )
    })
    .disabled(disabled)
}

/// A line of small print under the items of a menu `width` wide, wrapped to
/// it and lined up with the items' text.
fn note_item(width: f32, note: SharedString) -> PopupMenuItem {
    let text = text_width(width);
    PopupMenuItem::element(move |_, cx| {
        div()
            .ml(px(CHECK_WIDTH + CHECK_GAP))
            .w(px(text))
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(note.clone())
    })
    .disabled(true)
}

/// The Access levels in `items`, then `note`, in a menu `width` wide.
/// `choose` runs with the level picked, unless it is the current one.
pub(crate) fn access_menu(
    menu: PopupMenu,
    width: f32,
    items: Vec<AccessItem>,
    note: Option<SharedString>,
    disabled: bool,
    choose: impl Fn(AccessLevel, &mut App) + Clone + 'static,
) -> PopupMenu {
    let menu = items
        .into_iter()
        .fold(menu.min_w(px(width)).max_w(px(width)), |menu, item| {
            let choose = choose.clone();
            let (level, current) = (item.level, item.current);
            let disabled = disabled || item.held_back;
            menu.item(
                choice(width, level.to_string(), item.detail(), current, disabled).on_click(
                    move |_, _, cx| {
                        if !current {
                            choose(level, cx);
                        }
                    },
                ),
            )
        });
    match note {
        Some(note) => menu.separator().item(note_item(width, note)),
        None => menu,
    }
}

/// The Grants in `items`, then `note`, in a menu `width` wide. `toggle` runs
/// with the Grant clicked and whether it should now be on.
pub(crate) fn grant_menu(
    menu: PopupMenu,
    width: f32,
    items: Vec<GrantItem>,
    note: Option<SharedString>,
    switching: impl Fn(Grant) -> bool,
    toggle: impl Fn(Grant, bool, &mut App) + Clone + 'static,
) -> PopupMenu {
    let menu = items
        .into_iter()
        .fold(menu.min_w(px(width)).max_w(px(width)), |menu, item| {
            let toggle = toggle.clone();
            let (grant, on) = (item.grant, item.on);
            menu.item(
                choice(
                    width,
                    grant.to_string(),
                    item.note,
                    on,
                    !item.enabled || switching(grant),
                )
                .on_click(move |_, _, cx| toggle(grant, !on, cx)),
            )
        });
    match note {
        Some(note) => menu.separator().item(note_item(width, note)),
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
    h_flex()
        .size_full()
        .items_start()
        .gap_6()
        .p_6()
        .bg(cx.theme().background)
        .child(access)
        .child(grants)
}
