//! The question the sidebar asks before it deletes a Task, a Project or an
//! Automation.

use std::rc::Rc;

use gpui::{App, SharedString, Window};
use gpui_component::WindowExt as _;
use gpui_component::button::ButtonVariant;

/// Asks the user whether to delete what `title` names, saying in
/// `description` what goes with it, and calls `delete` when they say yes.
/// Cancel, Escape or clicking away deletes nothing.
pub(crate) fn confirm_delete(
    title: SharedString,
    description: SharedString,
    delete: impl Fn(&mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let delete = Rc::new(delete);
    window.open_alert_dialog(cx, move |alert, _, _| {
        let delete = Rc::clone(&delete);
        alert
            .confirm()
            .title(title.clone())
            .description(description.clone())
            .ok_text("Delete")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                delete(cx);
                true
            })
    });
}
