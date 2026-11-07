//! What the Task can reach, on one quiet button in its context line under
//! the composer: the Access level, the Approval mode and the Grants, each a
//! row of its menu that opens a submenu of its choices.

use concierge_client::TaskInfo;
use concierge_core::{ApprovalMode, Grant};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::assets::IconName as Lucide;
use gpui::{Anchor, App, Context, Entity, InteractiveElement as _, IntoElement, Window, px};
use gpui_component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon};

use crate::model::approval::is_warning;
use crate::ui::never_ask::confirm_never_ask;
use ensemblr_ui::settings_parts::choices::brief_choice;

use crate::model::grants::{
    HELD_BACK, access_change_note, access_items, access_row, approval_row, grant_change_note,
    grant_items, grants_row, hold_back_grants, hold_back_levels, reach_label, widens_approval,
};
use crate::state::task::TaskModel;
use crate::ui::access::{SUBMENU_WIDTH, access_menu, grant_menu};
use crate::ui::parts::quiet;

/// How wide the menu of the three rows is. Every row fits in it, so the
/// menu is never wider.
const ROWS_WIDTH: f32 = 260.;

/// The menu's `max_w`, which gpui-component also reads to choose a side
/// for a submenu: it opens one on the right unless the menu's left edge,
/// as it measures it, plus its `max_w` would run past the window, and
/// never asks how wide the submenu is (`update_submenu_menu_anchor` in
/// `popup_menu.rs`). It measures from 4 px in, and a submenu on the right
/// starts 4 px past the menu's right edge, so the menu's width plus the
/// submenu's is exactly where that submenu would end: it opens on the
/// right when it fits there, and on the left when it doesn't.
const SUBMENU_REACH: f32 = ROWS_WIDTH + SUBMENU_WIDTH;

/// The glyph of the button. Its SVG must be one `crate::ui::assets`
/// serves, or the icon draws nothing.
const REACH_GLYPH: Lucide = Lucide::Shield;

/// The button, labelled with the Access level and Approval mode and any
/// Grant that is on, in the line's muted ink but for Never ask. It spins
/// while the Access level changes. Its menu opens upward, from under the
/// composer.
pub(super) fn reach_picker(
    model: &Entity<TaskModel>,
    info: &TaskInfo,
    changing: bool,
    cx: &App,
) -> impl IntoElement {
    let model = model.clone();
    let button = Button::new("task-reach");
    let button = if is_warning(info.approval_mode) {
        button.custom(warning_variant(cx))
    } else {
        quiet(button, cx)
    };
    button
        .dense()
        .icon(Icon::new(REACH_GLYPH))
        .label(reach_label(info.access, info.approval_mode, &info.grants))
        .loading(changing)
        .tip("Access level, Approval mode and Grants")
        .debug_selector(|| "task-reach".to_owned())
        .dropdown_caret(true)
        .dropdown_menu_with_anchor(Anchor::BottomLeft, move |menu, window, cx| {
            reach_menu(menu, &model, window, cx)
        })
}

/// The button while the Task is in Never ask: ghost, in the theme's
/// warning colour, so the one mode that never stops to ask stays in view.
fn warning_variant(cx: &App) -> ButtonCustomVariant {
    let theme = cx.theme();
    ButtonCustomVariant::new(cx)
        .foreground(theme.warning)
        .hover(Fill::Quiet.color(cx))
        .active(Fill::QuietPressed.color(cx))
}

/// The three rows, each opening its choices. The menu shows the Task's
/// settings as they are when it opens.
fn reach_menu(
    menu: PopupMenu,
    model: &Entity<TaskModel>,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let Some(info) = model.read(cx).info().cloned() else {
        return menu;
    };
    let menu = menu.min_w(px(ROWS_WIDTH)).max_w(px(SUBMENU_REACH));
    let (access, approval, grants) = (model.clone(), model.clone(), model.clone());
    menu.submenu(access_row(info.access), window, cx, move |menu, _, cx| {
        access_submenu(menu, &access, cx)
    })
    .submenu(
        approval_row(info.approval_mode),
        window,
        cx,
        move |menu, _, cx| approval_submenu(menu, &approval, cx),
    )
    .submenu(grants_row(&info.grants), window, cx, move |menu, _, cx| {
        grants_submenu(menu, &grants, cx)
    })
}

/// The Access levels. Each says what it allows and which Grants a lower
/// one switches off; the daemon refuses a level this machine can't
/// sandbox, and the refusal shows under the history.
fn access_submenu(menu: PopupMenu, model: &Entity<TaskModel>, cx: &App) -> PopupMenu {
    let task = model.read(cx);
    let Some(info) = task.info() else {
        return menu;
    };
    let mut items = access_items(info.access, &info.grants);
    if task.held_back(cx) {
        items = hold_back_levels(items);
    }
    let busy = task.is_changing_access();
    let model = model.clone();
    access_menu(
        menu,
        SUBMENU_WIDTH,
        items,
        Some(access_change_note(task.harness()).into()),
        busy,
        move |level, cx| {
            model.update(cx, |model, cx| model.set_access_level(level, cx));
        },
    )
}

/// Every Approval mode. While Claude uses the computer, a mode that asks
/// less can't be chosen: its pointer could choose it. Never ask asks first.
fn approval_submenu(menu: PopupMenu, model: &Entity<TaskModel>, cx: &App) -> PopupMenu {
    let task = model.read(cx);
    let Some(current) = task.info().map(|info| info.approval_mode) else {
        return menu;
    };
    let held_back = task.held_back(cx);
    let menu = ApprovalMode::ALL.into_iter().fold(menu, |menu, mode| {
        let model = model.clone();
        // What each mode does in a word or two, on its own line, so the
        // submenu keeps its height and opens beside its item.
        menu.item(
            brief_choice(
                SUBMENU_WIDTH,
                mode.to_string(),
                approval_brief(mode),
                mode == current,
                held_back && widens_approval(current, mode),
            )
            .on_click(move |_, window, cx| {
                let asked = model.update(cx, |model, cx| model.pick_approval_mode(mode, cx));
                if let Some(question) = asked {
                    let model = model.clone();
                    confirm_never_ask(question, window, cx, move |cx| {
                        model.update(cx, |model, cx| model.set_approval_mode(mode, cx));
                    });
                }
            }),
        )
    });
    if held_back {
        menu.separator().item(PopupMenuItem::label(HELD_BACK))
    } else {
        menu
    }
}

/// When `mode` stops to ask, in a few words; Settings and the Automation
/// picker say it in full.
pub(crate) const fn approval_brief(mode: ApprovalMode) -> &'static str {
    match mode {
        ApprovalMode::Ask => "asks before acting",
        ApprovalMode::Auto => "asks before deleting for good",
        ApprovalMode::NeverAsk => "asks only for Connectors",
    }
}

/// The Grants. One the Access level or this machine doesn't allow is
/// greyed out with the reason; the daemon still has the last word, and its
/// refusal shows under the history.
fn grants_submenu(menu: PopupMenu, model: &Entity<TaskModel>, cx: &App) -> PopupMenu {
    let task = model.read(cx);
    let Some(info) = task.info() else {
        return menu;
    };
    let mut items = grant_items(
        info.access,
        &info.grants,
        task.app().read(cx).grant_statuses(),
        task.harness(),
    );
    if task.held_back(cx) {
        items = hold_back_grants(items);
    }
    let switching: Vec<Grant> = Grant::ALL
        .into_iter()
        .filter(|grant| task.is_switching(*grant))
        .collect();
    let model = model.clone();
    grant_menu(
        menu,
        SUBMENU_WIDTH,
        items,
        Some(grant_change_note(task.harness()).into()),
        move |grant| switching.contains(&grant),
        move |grant, on, cx| model.update(cx, |model, cx| model.set_grant(grant, on, cx)),
    )
}

#[cfg(test)]
mod tests;
