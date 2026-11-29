//! What the Task view shows for a Task the daemon has no record of: one
//! that was deleted, opened from a Run in the history, a search result or a
//! stale link. Nothing to follow and nothing to type into, so it is a
//! plain line and the way back, not an empty Task with a spinner.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{AnyElement, Context, FontWeight, IntoElement, ParentElement as _, Styled as _, div};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, v_flex};

use super::TaskView;
use crate::words::{msg, tr};
use ensemblr_lang::Msg;

/// What the screen says.
pub(super) const DELETED: Msg = msg("timeline-task-deleted");

impl TaskView {
    /// The screen for a deleted Task. "Back" closes the Task, which shows
    /// the welcome.
    pub(super) fn deleted_screen(&self, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.model.read(cx).app().clone();
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_3()
            .child(
                div()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().muted_foreground)
                    .child(DELETED),
            )
            .child(
                Button::new("deleted-task-back")
                    .dense()
                    .outline()
                    .label(tr("timeline-deleted-back"))
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| app.select(None, cx));
                    }),
            )
            .into_any_element()
    }
}
