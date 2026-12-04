//! History's bar over its rows (phase 7 Q5): the box that ticks every row,
//! saying how many are ticked once some are, and Delete N for those,
//! which asks once for them all.

use std::rc::Rc;

use ensemblr_core::WorkspaceId;
use ensemblr_ui::dialog::{self, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, WeakEntity, Window, px,
};
use gpui_component::button::{Button, ButtonVariant};
use gpui_component::checkbox::Checkbox;
use gpui_component::{Disableable as _, h_flex};

use super::HistoryView;
use super::selection::{All, Selection};
use crate::command::{Availability, CommandId, Ctx, availability};
use crate::state::app::AppState;
use crate::strings::{commands, shell, sidebar as words};

/// The bar's height: one line, a dense control's row.
const BAR: f32 = ensemblr_ui::space::rows::ROW;

/// The bar: the select-all box at the rows' boxes' edge, and Delete N at
/// their far edge once some are ticked.
pub(super) fn bar(
    selection: &Selection,
    tickable: &[WorkspaceId],
    ctx: &Ctx,
    app: &Entity<AppState>,
    view: &WeakEntity<HistoryView>,
    cx: &App,
) -> impl IntoElement + use<> {
    let count = selection.len();
    let label: SharedString = if count == 0 {
        shell::SELECT_ALL.into()
    } else {
        shell::selected(count).into()
    };
    let select_all = {
        let view = view.clone();
        Checkbox::new("history-select-all")
            .debug_selector(|| "history-select-all".to_owned())
            .checked(selection.all(tickable) == All::Every)
            .disabled(tickable.is_empty())
            .gap(px(super::TICK_GAP))
            .label(label)
            .on_click(move |_, _, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, HistoryView::select_all_clicked);
                }
            })
    };
    h_flex()
        .debug_selector(|| "history-bar".to_owned())
        .flex_none()
        .h(px(BAR))
        .px(px(ensemblr_ui::space::CARD))
        .justify_between()
        .child(select_all)
        .when(count > 0, |bar| {
            bar.child(delete(selection, ctx, app, view, cx))
        })
}

/// Delete N, the trash and the label in the danger ink on its tint, its
/// edge on the rows' inset: live when every ticked Workspace can be
/// deleted now, otherwise disabled with the first one's reason (ADR 0116).
fn delete(
    selection: &Selection,
    ctx: &Ctx,
    app: &Entity<AppState>,
    view: &WeakEntity<HistoryView>,
    cx: &App,
) -> Button {
    let ticked: Rc<[WorkspaceId]> = selection.ids().collect();
    let label = shell::delete_selected(ticked.len());
    let button = crate::ui::destructive::tinted(
        Button::new("history-delete-selected")
            .debug_selector(|| "history-delete-selected".to_owned())
            .dense()
            .label(label.clone()),
        cx,
    );
    let refused = ticked.iter().find_map(|workspace| {
        match availability(CommandId::DeleteWorkspace, &ctx.for_workspace(*workspace)) {
            Availability::Live => None,
            Availability::Disabled(why) => Some(why),
        }
    });
    if let Some(why) = refused {
        return button
            .disabled(true)
            .tip(shell::disabled(&label, commands::reason(why)));
    }
    let (app, view) = (app.clone(), view.clone());
    button.on_click(move |_, window, cx| confirm(&ticked, &app, &view, window, cx))
}

/// Asks before deleting `ticked`: one alone as its row's Delete asks, more
/// in one dialog that names how many. Once confirmed, each is deleted, the
/// daemon taking them one by one, and the ticks are cleared. The daemon
/// refuses any that was locked after it was ticked, and deletes the rest.
fn confirm(
    ticked: &Rc<[WorkspaceId]>,
    app: &Entity<AppState>,
    view: &WeakEntity<HistoryView>,
    window: &mut Window,
    cx: &mut App,
) {
    if let [one] = **ticked {
        crate::ui::sidebar::dialogs::delete_ticked(app.clone(), one, window, cx);
        return;
    }
    let title = shell::delete_many_title(ticked.len());
    let (ticked, app, view) = (Rc::clone(ticked), app.clone(), view.clone());
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let (ticked, app, view) = (Rc::clone(&ticked), app.clone(), view.clone());
        alert
            .confirm()
            .title(title.clone())
            .description(shell::DELETE_MANY_BODY)
            .ok_text(words::DELETE)
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                app.update(cx, |app, cx| {
                    for workspace in ticked.iter() {
                        app.delete_unlocked(*workspace, handle, cx).detach();
                    }
                });
                if let Some(view) = view.upgrade() {
                    view.update(cx, HistoryView::clear_selection);
                }
                true
            })
    });
}
