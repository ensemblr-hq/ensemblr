//! The Access level and Grant menus the Task view and the Automation editor
//! share. Each item names what it does; one the daemon would refuse is
//! greyed out with the reason under it. The items are drawn by
//! `ensemblr_ui::settings_parts::choices`' `choice`, which every menu of
//! choices in both apps shares (ADR 0116).

use concierge_core::{AccessLevel, Grant};
use ensemblr_ui::menu::Menu;
pub(crate) use ensemblr_ui::settings_parts::choices::{choice, choice_extra};
use ensemblr_ui::type_ramp::TypeRamp as _;
#[cfg(any(test, feature = "ui-snapshots"))]
use gpui::Window;
use gpui::{App, ParentElement as _, SharedString, Styled as _, div, px};
use gpui_component::ActiveTheme as _;
#[cfg(any(test, feature = "ui-snapshots"))]
use gpui_component::menu::PopupMenu;
use gpui_component::menu::PopupMenuItem;

use crate::model::grants::{AccessItem, GrantItem, HELD_BACK};

/// How wide the Task header's submenus are: narrower, so they open beside
/// the header's menu on the right more often.
pub(crate) const SUBMENU_WIDTH: f32 = 300.;

/// How wide the check column is: an extra-small icon, as `choice` draws
/// it, so a note lines up with the items' text.
const CHECK_WIDTH: f32 = 12.;

/// The space between the check and an item's text, as `choice` leaves it.
const CHECK_GAP: f32 = 8.;

/// How wide an item's text gets in a menu `width` wide: the menu less its
/// check column and padding.
fn text_width(width: f32) -> f32 {
    width - 40. - CHECK_WIDTH - CHECK_GAP
}

/// A line of small print under the items of a menu `width` wide, wrapped to
/// it and lined up with the items' text.
fn note_item(width: f32, note: SharedString) -> PopupMenuItem {
    let text = text_width(width);
    PopupMenuItem::element(move |_, cx| {
        div()
            .ml(px(CHECK_WIDTH + CHECK_GAP))
            .w(px(text))
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(note.clone())
    })
    .disabled(true)
}

/// `rows`, then `note` under a separator, in a menu `width` wide.
fn with_note(rows: Menu, width: f32, note: Option<SharedString>) -> Menu {
    match note {
        Some(note) => {
            let extra = choice_extra(width, 0., &note);
            rows.separator().tall_item(note_item(width, note), extra)
        }
        None => rows,
    }
}

/// `rows`, then why some can't be chosen while a Task uses the computer,
/// in the muted ink under a separator, lined up with the rows' labels.
pub(crate) fn held_back(rows: Menu) -> Menu {
    rows.separator().item(
        PopupMenuItem::element(|_, cx| {
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(HELD_BACK)
        })
        .disabled(true),
    )
}

/// The Access levels in `items`, then `note`, in a menu `width` wide.
/// `choose` runs with the level picked, unless it is the current one.
pub(crate) fn access_rows(
    width: f32,
    items: Vec<AccessItem>,
    note: Option<SharedString>,
    disabled: bool,
    choose: impl Fn(AccessLevel, &mut App) + Clone + 'static,
) -> Menu {
    let rows = items.into_iter().fold(Menu::new(), |rows, item| {
        let choose = choose.clone();
        let (level, current) = (item.level, item.current);
        let disabled = disabled || item.held_back;
        let detail = item.detail();
        let extra = choice_extra(width, 0., &detail);
        rows.tall_item(
            choice(
                width,
                ensemblr_ui::labels::access_level(level).to_owned(),
                detail,
                current,
                disabled,
            )
            .on_click(move |_, _, cx| {
                if !current {
                    choose(level, cx);
                }
            }),
            extra,
        )
    });
    with_note(rows, width, note)
}

/// [`access_rows`] on `menu`, as the snapshots draw it.
#[cfg(any(test, feature = "ui-snapshots"))]
#[expect(clippy::too_many_arguments, reason = "access_rows' and the menu's")]
pub(crate) fn access_menu(
    menu: PopupMenu,
    width: f32,
    items: Vec<AccessItem>,
    note: Option<SharedString>,
    disabled: bool,
    choose: impl Fn(AccessLevel, &mut App) + Clone + 'static,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    access_rows(width, items, note, disabled, choose).build(
        menu.min_w(px(width)).max_w(px(width)),
        window,
        cx,
    )
}

/// The Grants in `items`, then `note`, in a menu `width` wide. `toggle` runs
/// with the Grant clicked and whether it should now be on.
pub(crate) fn grant_rows(
    width: f32,
    items: Vec<GrantItem>,
    note: Option<SharedString>,
    switching: impl Fn(Grant) -> bool,
    toggle: impl Fn(Grant, bool, &mut App) + Clone + 'static,
) -> Menu {
    let rows = items.into_iter().fold(Menu::new(), |rows, item| {
        let toggle = toggle.clone();
        let (grant, on) = (item.grant, item.on);
        let extra = choice_extra(width, 0., &item.note);
        rows.tall_item(
            choice(
                width,
                ensemblr_ui::labels::grant(grant).to_owned(),
                item.note,
                on,
                !item.enabled || switching(grant),
            )
            .on_click(move |_, _, cx| toggle(grant, !on, cx)),
            extra,
        )
    });
    with_note(rows, width, note)
}

/// `grant_rows` on `menu`, as the snapshots draw it.
#[cfg(any(test, feature = "ui-snapshots"))]
#[expect(clippy::too_many_arguments, reason = "grant_rows' and the menu's")]
pub(crate) fn grant_menu(
    menu: PopupMenu,
    width: f32,
    items: Vec<GrantItem>,
    note: Option<SharedString>,
    switching: impl Fn(Grant) -> bool,
    toggle: impl Fn(Grant, bool, &mut App) + Clone + 'static,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    grant_rows(width, items, note, switching, toggle).build(
        menu.min_w(px(width)).max_w(px(width)),
        window,
        cx,
    )
}

/// The menus as they would drop down, side by side, for the snapshots.
#[cfg(any(test, feature = "ui-snapshots"))]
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
