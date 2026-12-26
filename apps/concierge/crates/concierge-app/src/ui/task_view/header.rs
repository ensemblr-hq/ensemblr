//! The Task view's header: a quiet band of icons at its right (Open,
//! Collaborators, Publish and the Outputs toggle), what runs in the Task and
//! its Project's Conflict copies at its left, and the line about changes
//! that wait for the turn at work. The Task's title and status are in the
//! title bar's breadcrumb; its Folders, Access level and Connectors are in
//! the context line under the composer (`context_line`).

use concierge_client::TaskInfo;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{HEADER_HEIGHT, TaskView};
use crate::model::subagents::{running_label, shown_running};
use crate::model::waiting;
use crate::ui::collaborators::collaborators_button;
use crate::ui::conflicts::conflict_badge;
use crate::ui::folders::places_button;
use crate::ui::outputs::{Outputs, outputs_toggle};
use crate::ui::parts::{RING_ROOM, no_text_selection};
use crate::ui::publishing::publish_button;

/// How tall the hairline between the header's groups is.
const GROUP_RULE: f32 = 16.;

impl TaskView {
    /// `dialog_up` is whether a dialog is open in the window: the
    /// Collaborators and Publish panels hide under it (`docs/gpui.md`).
    pub(super) fn header(
        &self,
        info: Option<&TaskInfo>,
        outputs: Option<Outputs>,
        dialog_up: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        no_text_selection(v_flex())
            .flex_none()
            .child(self.title_row(info, outputs, dialog_up, cx))
            .children(self.waiting_line(cx).map(|line| waiting_strip(line, cx)))
    }

    /// What the header says about the changes that wait for the turn at
    /// work to end, if any do (ADR 0083).
    fn waiting_line(&self, cx: &Context<'_, Self>) -> Option<String> {
        let model = self.model.read(cx);
        let projects = model.app().read(cx).projects();
        waiting::waiting_line(model.waiting(), |id| {
            projects.get(id).map(|project| project.name.as_str())
        })
    }

    /// The Task's one band of chrome, as tall as the Outputs panel's
    /// heading beside it and, like the title bar above, with no rule under
    /// it: what runs in the Task at its left, and its icons
    /// at its right with, once it has Outputs, the one that shows or hides
    /// their panel. In a column too narrow for the icons, as beside Outputs
    /// opened in a narrow window, they scroll rather than run over the
    /// panel or out of reach.
    fn title_row(
        &self,
        info: Option<&TaskInfo>,
        outputs: Option<Outputs>,
        dialog_up: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        h_flex()
            .id("task-header")
            .debug_selector(|| "task-header".to_owned())
            .h(px(HEADER_HEIGHT))
            .flex_none()
            // The menus the icons open draw outside it.
            .overflow_hidden()
            .gap_2()
            .pl_4()
            // The rest of the edge is the icons' ring room.
            .pr(px(8. - RING_ROOM))
            .child(
                h_flex()
                    .id("task-status")
                    .debug_selector(|| "task-status".to_owned())
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .gap_2()
                    .children(self.subagents_running(cx))
                    .children(self.project_conflicts(info, cx)),
            )
            // No scrollbar: one would lie over the icons' lower edge and
            // take their clicks (`docs/gpui.md`).
            .child(
                h_flex()
                    .id("task-controls")
                    .debug_selector(|| "task-controls".to_owned())
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .child(
                        h_flex()
                            .debug_selector(|| "task-buttons".to_owned())
                            .flex_none()
                            // The scroll box clips: keep the end icons' focus rings in it.
                            .px(px(RING_ROOM))
                            .gap_1()
                            .children(info.map(|info| places_button(&self.model, info, cx)))
                            // A hairline between the window's actions and
                            // the ones that share the Task.
                            .children(info.map(|_| {
                                div()
                                    .flex_none()
                                    .mx_1()
                                    .w(px(1.))
                                    .h(px(GROUP_RULE))
                                    .bg(cx.theme().border)
                            }))
                            .children(
                                info.map(|info| self.collaborators_button(info, dialog_up, cx)),
                            )
                            .children(info.map(|_| self.publish_button(dialog_up, cx)))
                            .children(
                                outputs.map(|outputs| {
                                    outputs_toggle(cx.entity().downgrade(), outputs)
                                }),
                            ),
                    ),
            )
    }

    /// The Collaborators button: it opens the panel that invites and removes
    /// them, or says who started the Task. The panel hides while a dialog is
    /// up, such as its question before removing someone, and comes back
    /// when it closes.
    fn collaborators_button(
        &self,
        info: &TaskInfo,
        dialog_up: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let view = cx.entity().downgrade();
        collaborators_button(
            &self.model,
            info,
            &self.invite,
            self.collaborators_open && !dialog_up,
            move |open, _, cx| {
                let open = *open;
                let _gone = view.update(cx, |view, cx| view.set_collaborators_open(open, cx));
            },
            cx,
        )
    }

    /// The Publish button: it opens the panel that publishes the Task and
    /// lists its Published copies. The panel hides while a dialog is up,
    /// such as its question before unpublishing, and comes back when it
    /// closes, to show how the request went.
    fn publish_button(&self, dialog_up: bool, cx: &Context<'_, Self>) -> AnyElement {
        let view = cx.entity().downgrade();
        publish_button(
            &self.model,
            self.publish_open && !dialog_up,
            move |open, _, cx| {
                let open = *open;
                let _gone = view.update(cx, |view, cx| view.set_publish_open(open, cx));
            },
            cx,
        )
    }

    /// Opens or closes the header's Publish panel, reading the copies
    /// afresh as it opens.
    pub(crate) fn set_publish_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.publish_open != open {
            self.publish_open = open;
            if open {
                self.model
                    .update(cx, crate::state::task::TaskModel::refresh_publishing);
            }
            cx.notify();
        }
    }

    /// Opens or closes the header's Collaborators panel, reading the
    /// fingerprints afresh as it opens.
    pub(crate) fn set_collaborators_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.collaborators_open != open {
            self.collaborators_open = open;
            if open {
                self.model
                    .update(cx, crate::state::task::TaskModel::refresh_collaborator_keys);
            }
            cx.notify();
        }
    }

    /// The badge at the header's left while the Task's Project holds a Conflict
    /// copy of its Instructions or Memory.
    fn project_conflicts(
        &self,
        info: Option<&TaskInfo>,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let app = self.model.read(cx).app();
        let project = info?
            .project
            .and_then(|id| app.read(cx).projects().get(id))?;
        conflict_badge("task-project", project, app, cx)
    }

    /// How many Subagents are running, at the header's left, while any are.
    fn subagents_running(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let model = self.model.read(cx);
        let running = shown_running(model.harness(), model.timeline().running().len());
        (running > 0).then(|| {
            div()
                .flex_none()
                .debug_selector(|| "subagents-running".to_owned())
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(running_label(running))
        })
    }
}

/// The line under the title while changes that widen what the Task can do
/// wait for the turn at work to end.
fn waiting_strip(line: String, cx: &App) -> impl IntoElement {
    h_flex()
        .id("task-waiting")
        .debug_selector(|| "task-waiting".to_owned())
        .flex_none()
        .px_4()
        .py_1()
        .border_b_1()
        .border_color(cx.theme().border)
        .text_small()
        .text_color(cx.theme().muted_foreground)
        .child(line)
}
