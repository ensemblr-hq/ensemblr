//! Which view the centre shows, and Settings and the wizard over it
//! (phase 7; phase 15 adds the views that cover the window).

use ensemblr_core::{ProjectId, WorkspaceId};
use gpui::Context;

use super::AppState;
use crate::model::View;

impl AppState {
    /// Shows `view` in the centre. Leaving a Workspace stops following its
    /// detail; coming back follows it again. Settings and the wizard cover
    /// the view they open over, which stays followed (phase 15).
    pub(crate) fn show(&mut self, view: View, cx: &mut Context<'_, Self>) {
        if self.view == view {
            return;
        }
        self.cutover_view_change(view, cx);
        self.view = view;
        self.sync_visible_refresh(cx);
        if view.covers_window() {
            cx.notify();
            return;
        }
        let under = std::mem::replace(&mut self.under, view);
        if under == view {
            cx.notify();
            return;
        }
        if let Some(selected) = self.selected() {
            if view == View::Workspace {
                self.open(selected, cx);
            } else {
                self.close(selected, cx);
            }
        }
        if view == View::Board && self.cursor.is_none() {
            self.cursor = self.selected;
        }
        cx.notify();
    }

    /// Shows History, of `project`'s archived Workspaces or, with `None`,
    /// of every Project's.
    pub(crate) fn show_history(&mut self, project: Option<ProjectId>, cx: &mut Context<'_, Self>) {
        let project = project.map(|id| self.project_key(id));
        if self.history_project != project {
            self.history_project = project;
            cx.notify();
        }
        self.show(View::History, cx);
    }

    /// The Project History is narrowed to, if any.
    pub(crate) fn history_project(&self) -> Option<ProjectId> {
        self.history_project.map(|key| key.id)
    }

    /// Keeps `ticked` as the rows History has ticked, and notifies through
    /// `cx` when they changed.
    pub(crate) fn tick_history(&mut self, ticked: Vec<WorkspaceId>, cx: &mut Context<'_, Self>) {
        if self.history_ticked != ticked {
            self.history_ticked = ticked;
            cx.notify();
        }
    }

    /// The archived Workspaces ticked in History, while History shows; none
    /// under any other view.
    pub(crate) fn history_ticked(&self) -> &[WorkspaceId] {
        if self.view == View::History {
            &self.history_ticked
        } else {
            &[]
        }
    }

    /// Leaves an overlay for the view under it.
    pub(crate) fn back(&mut self, cx: &mut Context<'_, Self>) {
        let under = if self.cutover_is_covered() {
            View::Cutover
        } else {
            self.under
        };
        self.show(under, cx);
    }
}
