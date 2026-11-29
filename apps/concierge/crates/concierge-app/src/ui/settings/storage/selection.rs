//! Picking Tasks in the Storage pane's list to delete them together (ADR
//! 0101): each Task's checkbox, and the row over the list that picks them
//! all, says what is picked and asks before deleting it.

use crate::words::msg;
use concierge_client::TaskStorage;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _, div,
};
use gpui_component::button::Button;
use gpui_component::checkbox::Checkbox;
use gpui_component::{Disableable as _, h_flex};

use super::confirm::confirm_delete_tasks;
use crate::model::storage::bulk::{BulkDeletion, NOTHING_TO_CLEAN, selectable, selection_line};
use crate::state::storage::StorageModel;

/// How much room a Task's checkbox takes before its chevron, with the gap
/// after it, so its files line up under its title.
pub(super) const CHECKBOX_ROOM: f32 = 26.;

/// The row over the list: "Select all", or how many are picked and what
/// they take, and Delete. `None` while the list shows nothing to pick.
pub(super) fn selection_row(
    model: &Entity<StorageModel>,
    locked: bool,
    cx: &App,
) -> Option<AnyElement> {
    let state = model.read(cx);
    let selectable = state.selectable_count();
    if selectable == 0 {
        return None;
    }
    let picked = BulkDeletion::of(&state.selected());
    let toggled = model.downgrade();
    let all = Checkbox::new("storage-select-all")
        .checked(picked.tasks.len() == selectable)
        .label(selection_line(&picked, selectable))
        // A deletion's end clears the selection (ADR 0101), so none is
        // picked while one runs.
        .disabled(locked)
        .on_click(move |checked: &bool, _, cx| {
            let _gone = toggled.update(cx, |model, cx| model.select_all(*checked, cx));
        });
    let model = model.clone();
    let empty = picked.is_empty();
    let delete = Button::new("storage-delete-selected")
        .dense()
        .outline()
        .label(msg("settings-storage-delete"))
        .disabled(locked || empty)
        .on_click(move |_, window, cx| {
            confirm_delete_tasks(picked.clone(), model.clone(), window, cx);
        });
    Some(
        h_flex()
            .gap_2()
            .px_4()
            .py_2()
            .child(all)
            .child(div().flex_1())
            .child(delete)
            .into_any_element(),
    )
}

/// `task`'s checkbox, off while the pane is `locked`. A deleted Task with
/// nothing but files in Folders or the home directory left can't be
/// picked, and says why.
pub(super) fn task_checkbox(
    task: &TaskStorage,
    model: &Entity<StorageModel>,
    locked: bool,
    cx: &App,
) -> AnyElement {
    let id = task.id;
    let offered = selectable(task);
    let toggled = model.downgrade();
    Checkbox::new(SharedString::from(format!("storage-select-{id}")))
        .checked(offered && model.read(cx).is_selected(id))
        .disabled(locked || !offered)
        .when(!offered, |checkbox| checkbox.tip(NOTHING_TO_CLEAN))
        .on_click(move |checked: &bool, _, cx| {
            let _gone = toggled.update(cx, |model, cx| model.set_selected(id, *checked, cx));
        })
        .into_any_element()
}
