//! The Task's context, on one quiet line under its composer: its Access
//! level and Approval mode, the Connectors it gets, and its Folders with
//! the button that attaches another. Small muted text whose controls show
//! only under the pointer; it wraps in a narrow window, and every menu and
//! panel it opens hangs upward.

use concierge_client::TaskInfo;
use ensemblr_ui::parts::SmallText as _;
use gpui::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex};

use super::TaskView;
use super::reach::reach_picker;
use crate::ui::connectors::connectors_popover;
use crate::ui::folders::{attach_button, folder_chips};

/// How tall the hairline between the line's groups is: a control's
/// text, not its whole height.
const SEPARATOR_HEIGHT: f32 = 14.;

impl TaskView {
    /// The line for the Task `info`: what it may do and the Connectors it
    /// gets, then the places it reaches, each group kept whole as the line
    /// wraps.
    pub(super) fn context_line(&self, info: &TaskInfo, cx: &Context<'_, Self>) -> impl IntoElement {
        let project = info
            .project
            .and_then(|id| self.model.read(cx).app().read(cx).projects().get(id));
        let chips = folder_chips(&self.model, info, project, cx);
        let labelled = chips.is_empty();
        h_flex()
            .id("task-context")
            .debug_selector(|| "task-context".to_owned())
            .w_full()
            .flex_wrap()
            .gap_x_3()
            .gap_y_1()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(
                h_flex()
                    .flex_none()
                    .gap_1()
                    .child(reach_picker(
                        &self.model,
                        info,
                        self.model.read(cx).is_changing_access(),
                        cx,
                    ))
                    .children(self.connectors_button(cx)),
            )
            // A hairline between what the Task may do and where it works,
            // so the two groups read apart.
            .child(
                div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(SEPARATOR_HEIGHT))
                    .bg(cx.theme().border),
            )
            .child(
                h_flex()
                    .debug_selector(|| "task-folders".to_owned())
                    .max_w_full()
                    .min_w_0()
                    .flex_wrap()
                    .gap_1()
                    .children(chips)
                    .child(attach_button(&self.model, labelled, cx)),
            )
    }

    /// How many Connectors the Task gets, opening the list where it can
    /// choose otherwise, once the daemon has said.
    fn connectors_button(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let view = cx.entity().downgrade();
        let measured = cx.entity().downgrade();
        let probe = ensemblr_ui::model_picker::height_probe(move |height, cx| {
            let room = ensemblr_ui::model_picker::rise(height);
            let _gone = measured.update(cx, |view, cx| view.connectors_measured(room, cx));
        });
        let popover = connectors_popover(
            &self.connectors,
            &self.connector_list,
            &self.connector_others,
            self.model.read(cx).harness(),
            self.connectors_open,
            move |open, _, cx| {
                let open = *open;
                let _gone = view.update(cx, |view, cx| view.set_connectors_open(open, cx));
            },
            &self.connectors_lift,
            cx,
        )?
        .offset(self.connectors_lift.offset())
        .child(probe);
        Some(
            div()
                .relative()
                .flex_none()
                .child(popover)
                .child(self.connectors_lift.trigger()),
        )
    }

    /// The open Connectors panel painted `room` tall above the composer.
    fn connectors_measured(&mut self, room: f32, cx: &mut Context<'_, Self>) {
        if (self.connectors_room - room).abs() > 0.5 {
            self.connectors_room = room;
            self.overlay_changed(cx);
        }
    }

    /// Opens or closes the Connectors panel.
    pub(crate) fn set_connectors_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.connectors_open != open {
            self.connectors_open = open;
            self.overlay_changed(cx);
        }
    }
}
