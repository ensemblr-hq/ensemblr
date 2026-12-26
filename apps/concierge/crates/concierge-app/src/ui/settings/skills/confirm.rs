//! The question before a Concierge Skill is deleted: it goes from every
//! Machine, so it is asked first. Cancel, Escape or clicking away deletes
//! nothing.

use ensemblr_ui::dialog::{self, Question};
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
    dialog::confirm(
        Question {
            title: title.into(),
            description: description.into(),
            ok: msg("settings-skills-delete-confirm").into(),
            variant: ButtonVariant::Danger,
        },
        move |cx| model.update(cx, |model, cx| model.delete(&name, cx)),
        window,
        cx,
    );
}
