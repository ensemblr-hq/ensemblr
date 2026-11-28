//! The question before a file of the Project's Memory is deleted. Cancel,
//! Escape or clicking away deletes nothing.

use ensemblr_ui::dialog::{self, Size};
use gpui::{App, Entity, Window};
use gpui_component::button::ButtonVariant;

use crate::model::projects::screen::deleting_memory;
use crate::state::project::ProjectModel;
use crate::words::tr;

/// Asks before deleting the Memory file `name`, and has `model` delete
/// exactly that one when the user says yes.
pub(super) fn confirm_delete(
    name: String,
    model: Entity<ProjectModel>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, description) = deleting_memory(&name);
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let (model, name) = (model.clone(), name.clone());
        alert
            .confirm()
            .title(title.clone())
            .description(description.clone())
            .ok_text(tr("main-window-confirm-delete"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.delete_memory_file(&name, cx));
                true
            })
    });
}
