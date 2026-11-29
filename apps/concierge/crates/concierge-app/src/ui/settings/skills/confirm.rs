//! The question before a Concierge Skill is deleted: it goes from every
//! Machine, so it is asked first. Cancel, Escape or clicking away deletes
//! nothing.

use ensemblr_ui::dialog::{self, Size};
use gpui::{App, Entity, Window};
use gpui_component::button::ButtonVariant;

use crate::model::skills::deleting;
use crate::state::skills::SkillsModel;
use crate::words::msg;

/// Asks before deleting the Skill `name`, and has `model` delete exactly
/// that one when the user says yes.
pub(super) fn confirm_delete(
    name: String,
    model: Entity<SkillsModel>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, description) = deleting(&name);
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let (model, name) = (model.clone(), name.clone());
        alert
            .confirm()
            .title(title.clone())
            .description(description)
            .ok_text(msg("settings-skills-delete-confirm"))
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                model.update(cx, |model, cx| model.delete(&name, cx));
                true
            })
    });
}
