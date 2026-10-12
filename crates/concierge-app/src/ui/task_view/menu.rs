//! What a message's row in the history does besides showing it: it notes
//! when the pointer is over it, for Ctrl+A (⌘A on macOS), and a right click
//! opens a menu with Copy and Select All, or, on one of the message's
//! Attachments, the file's menu (`ui::file_menu`).

use std::rc::Rc;

use gpui::base::TextSelection;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, Entity, InteractiveElement as _, IntoElement,
    StatefulInteractiveElement as _, WeakEntity, Window,
};
use gpui_component::input::{Copy, SelectAll as SelectAllText};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_component::{Icon, IconName};

use crate::ui::file_menu::{file_items, take_pressed};
use crate::ui::task_view::TaskView;

/// The hover group of a message's row, so what it shows on hover, such as
/// an earlier answer's copy button, follows the whole row.
pub(super) const ROW_GROUP: &str = "transcript-row";

/// What Select All does in a menu: select the message it was opened on.
pub(crate) type SelectAll = Rc<dyn Fn(&mut Window, &mut App)>;

/// `row`, the row of the message at `item`, with its menu.
pub(super) fn message_row(row: Div, view: &Entity<TaskView>, item: usize, cx: &App) -> AnyElement {
    let pointed = view.read(cx).pointed.clone();
    let weak = view.downgrade();
    row.id(("transcript-row", item))
        .group(ROW_GROUP)
        .on_hover(move |hovered, _, _| {
            if *hovered {
                pointed.set(Some(item));
            } else if pointed.get() == Some(item) {
                pointed.set(None);
            }
        })
        .context_menu(move |menu, window, cx| transcript_menu(menu, &weak, item, window, cx))
        .into_any_element()
}

/// The menu of the message at `item`, or of the Attachment the right click
/// landed on. What is selected is read now, as the menu opens: the press on
/// Copy clears the selection before Copy runs.
fn transcript_menu(
    menu: PopupMenu,
    view: &WeakEntity<TaskView>,
    item: usize,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    if let Some(file) = take_pressed(item, cx)
        && let Some(view) = view.upgrade()
    {
        let app = view.read(cx).model.read(cx).app().clone();
        return file_items(menu, &file, &app, cx);
    }
    let selected = TextSelection::selected_text(window, cx);
    let view = view.clone();
    transcript_items(
        menu,
        &selected,
        Rc::new(move |window, cx| {
            // The view is gone only when its window closed.
            let _gone = view.update(cx, |view, cx| view.select_message(item, window, cx));
        }),
    )
}

/// The menu's items: Copy puts `selected` on the clipboard, and is greyed
/// out when it is empty; Select All runs `select_all`.
pub(crate) fn transcript_items(
    menu: PopupMenu,
    selected: &str,
    select_all: SelectAll,
) -> PopupMenu {
    menu.item(copy_item(selected))
        .item(select_all_item(select_all))
}

/// Copy, for the text that was selected when the menu opened. It copies
/// what Ctrl+C (⌘C on macOS) would: the selection without the space around
/// it.
pub(super) fn copy_item(selected: &str) -> PopupMenuItem {
    let text = selected.trim().to_owned();
    PopupMenuItem::new("Copy")
        .icon(IconName::Copy)
        .action(Box::new(Copy))
        .disabled(text.is_empty())
        .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())))
}

fn select_all_item(select_all: SelectAll) -> PopupMenuItem {
    PopupMenuItem::new("Select All")
        .icon(Icon::empty())
        .action(Box::new(SelectAllText))
        .on_click(move |_, window, cx| select_all(window, cx))
}
