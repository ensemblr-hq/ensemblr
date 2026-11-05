//! The Task view's header: the title and status, the buttons and pickers
//! beside them (Folders, Access, Connectors, Collaborators, Publish and the
//! Outputs toggle), the line about changes that wait for the turn at work, and the
//! strip of Folders.

use concierge_client::TaskInfo;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::reach::reach_picker;
use super::{HEADER_HEIGHT, TITLE_ROOM, TaskView};
use crate::model::subagents::{running_label, shown_running};
use crate::model::waiting;
use crate::ui::collaborators::collaborators_button;
use crate::ui::conflicts::conflict_badge;
use crate::ui::connectors::connectors_popover;
use crate::ui::folders::{attach_button, folder_chips, folders_overflow, places_button};
use crate::ui::outputs::{Outputs, outputs_toggle};
use crate::ui::parts::{RING_ROOM, no_text_selection};
use crate::ui::publishing::publish_button;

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
        let project = info
            .and_then(|info| info.project)
            .and_then(|id| self.model.read(cx).app().read(cx).projects().get(id));
        let chips = info.map(|info| folder_chips(&self.model, info, project, cx));
        no_text_selection(v_flex())
            .flex_none()
            .child(self.title_row(info, chips.unwrap_or_default(), outputs, dialog_up, cx))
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

    /// The Task's one band of chrome: its Folders at the left, after what
    /// runs in it, and its buttons and pickers at the right with, once it has
    /// Outputs, the button that shows or hides their panel. Its title and
    /// status are in the title bar's breadcrumb. When the row is too narrow,
    /// the Folders give way first, down to [`TITLE_ROOM`], scrolling
    /// sideways; then the buttons scroll too, rather than run past the view,
    /// over the Outputs panel or out of reach.
    fn title_row(
        &self,
        info: Option<&TaskInfo>,
        chips: Vec<AnyElement>,
        outputs: Option<Outputs>,
        dialog_up: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let folders = chips.len();
        h_flex()
            .id("task-header")
            .debug_selector(|| "task-header".to_owned())
            .h(px(HEADER_HEIGHT))
            .flex_none()
            // Only a pane narrower than the title's room has anything to
            // clip; the menus the buttons open draw outside it.
            .overflow_hidden()
            .gap_1()
            .pl_4()
            // The rest of the edge is the buttons' ring room.
            .pr(px(8. - RING_ROOM))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .id("task-places")
                    .debug_selector(|| "task-title".to_owned())
                    // Its own width is its basis, so in a narrow pane it
                    // shrinks with the buttons rather than give them all of
                    // the room first.
                    // Compact, it holds no chips: it takes no room, and the
                    // buttons start at the header's left edge.
                    .map(|places| {
                        if self.fold.compact {
                            places.flex_none().min_w_0()
                        } else {
                            places.flex_auto().min_w(px(TITLE_ROOM))
                        }
                    })
                    .h_full()
                    .overflow_x_scroll()
                    .gap_2()
                    .children(self.subagents_running(cx))
                    .children(self.project_conflicts(info, cx))
                    // Compact, the Folders are one labelled button in the
                    // buttons' row, so the chips give their room up.
                    .when(!self.fold.compact, |places| places.children(chips)),
            )
            // No scrollbar: one would lie over the buttons' lower edge and
            // take their clicks (`docs/gpui.md`).
            .child(
                h_flex()
                    .id("task-controls")
                    .debug_selector(|| "task-controls".to_owned())
                    // A wide pane gives the Folders way first; a narrow one
                    // lets the buttons scroll too.
                    .when(!self.fold.compact, Styled::flex_shrink_0)
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .child(
                        h_flex()
                            .debug_selector(|| "task-buttons".to_owned())
                            .flex_none()
                            // The scroll box clips: keep the end buttons' focus rings in it.
                            .px(px(RING_ROOM))
                            .gap_2()
                            // A narrow header folds Open and Add Folder into
                            // one menu, so the Folders and the Access level
                            // keep their room.
                            .when(!self.fold.compact, |row| {
                                row.children(
                                    info.map(|info| places_button(&self.model, info, cx)),
                                )
                                .child(attach_button(&self.model, true, cx))
                            })
                            .when(self.fold.compact, |row| {
                                row.children(
                                    info.map(|info| folders_overflow(&self.model, info, folders, cx)),
                                )
                            })
                            // The Task's places on one side, what it may do
                            // on the other.
                            .child(rule(cx))
                            .children(info.map(|info| {
                                reach_picker(
                                    &self.model,
                                    info,
                                    self.model.read(cx).is_changing_access(),
                                    // A window too narrow for the Outputs is
                                    // too narrow for the picker's words.
                                    self.fold.compact,
                                    cx,
                                )
                            }))
                            // What it may do, then who else is in it.
                            .child(rule(cx))
                            // The Connectors it gets, then, apart, who else
                            // sees it: Collaborators and Published copies.
                            .when_some(self.connectors_button(cx), |row, button| {
                                row.child(button).child(rule(cx))
                            })
                            .children(
                                info.map(|info| self.collaborators_button(info, dialog_up, cx)),
                            )
                            .children(info.map(|_| self.publish_button(dialog_up, cx)))
                            .when(outputs.is_some(), |row| row.child(rule(cx)))
                            .children(
                                outputs.map(|outputs| {
                                    // Labelled at every width: the panel's
                                    // glyph alone reads as any panel.
                                    outputs_toggle(cx.entity().downgrade(), outputs, true)
                                }),
                            ),
                    ),
            )
    }

    /// How many Connectors the Task gets, opening the list where it can
    /// choose otherwise, once the daemon has said.
    fn connectors_button(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let view = cx.entity().downgrade();
        connectors_popover(
            &self.connectors,
            &self.connector_list,
            self.model.read(cx).harness(),
            self.connectors_open,
            move |open, _, cx| {
                let open = *open;
                let _gone = view.update(cx, |view, cx| view.set_connectors_open(open, cx));
            },
            cx,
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
            !self.fold.compact,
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
            !self.fold.compact,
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

    /// Opens or closes the header's Connectors panel.
    pub(crate) fn set_connectors_open(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if self.connectors_open != open {
            self.connectors_open = open;
            cx.notify();
        }
    }

    /// The badge beside the title while the Task's Project holds a Conflict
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

    /// How many Subagents are running, beside the status, while any are.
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

/// A short upright rule between the header's groups of buttons.
fn rule(cx: &App) -> impl IntoElement {
    div().w(px(1.)).h(px(16.)).mx_1().bg(cx.theme().border)
}
