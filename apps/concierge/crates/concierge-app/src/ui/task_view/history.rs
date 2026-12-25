//! The rows of the Task's history, drawn by the shared timeline (ADR 0131):
//! each row of `model::rows` becomes a line (`task_view::lines`), which the
//! history's column (`task_view::column`) draws with the room above it the
//! spacing rules give. A row with text to select takes the message menu.

use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, App, IntoElement, Styled as _, WeakEntity, div, px};

use crate::model::rows::Row;
use crate::model::timeline::Item;
use crate::ui::task_view::TaskView;
use crate::ui::task_view::lines::line_of;
use crate::ui::task_view::menu::message_row;

/// The room under the history's last row.
const END_GAP: f32 = ensemblr_ui::space::STACK;

/// The row at `index` of the history.
pub(super) fn render_row(view: &WeakEntity<TaskView>, index: usize, cx: &mut App) -> AnyElement {
    let Some(view) = view.upgrade() else {
        return div().into_any_element();
    };
    let (column, before, row, last) = {
        let this = view.read(cx);
        (
            this.column.clone(),
            index
                .checked_sub(1)
                .and_then(|before| this.history.rows().get(before).cloned()),
            this.history.rows().get(index).cloned(),
            index + 1 == this.history.rows().len(),
        )
    };
    let Some(row) = row else {
        return div().into_any_element();
    };
    // The row before decides the room above this one.
    let mut lines = Vec::with_capacity(2);
    if let Some(before) = &before {
        lines.push(line_of(&view, index - 1, before, cx));
    }
    lines.push(line_of(&view, index, &row, cx));
    let element = column
        .row(&lines, lines.len() - 1, cx)
        .when(last, |row| row.pb(px(END_GAP)));
    match row {
        Row::Item { item, .. } if has_text(&view, item, cx) => {
            message_row(element, &view, item, cx)
        }
        _ => element.into_any_element(),
    }
}

/// Whether the item at `item` is a message or a command's output with text
/// to select.
fn has_text(view: &gpui::Entity<TaskView>, item: usize, cx: &App) -> bool {
    match view.read(cx).model.read(cx).timeline().items().get(item) {
        Some(Item::Message { text, .. }) => !text.is_empty(),
        Some(Item::CommandOutput { .. }) => true,
        _ => false,
    }
}
