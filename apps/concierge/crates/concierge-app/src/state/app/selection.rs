//! What [`AppState`] has open in the Main window.

use concierge_core::{AutomationId, ProjectId, TaskId};
use gpui::Context;

use super::AppState;
use crate::model::projects::step;
use crate::model::selection::{Selection, Switch};

impl AppState {
    /// Opens `task` in the Main window, or nothing.
    pub(crate) fn select(&mut self, task: Option<TaskId>, cx: &mut Context<'_, Self>) {
        self.set_selection(task.map(Selection::Task), cx);
    }

    /// Opens the Task one row below the open one in the sidebar, or above
    /// it when not `down`. In Settings, the Task open before it counts as
    /// the open one. Past either end nothing changes.
    #[cfg(test)]
    pub(crate) fn select_adjacent(&mut self, down: bool, cx: &mut Context<'_, Self>) {
        self.select_adjacent_in(down, cx, |app, selected| {
            crate::model::projects::sidebar(&app.tasks, &app.projects)
                .shown_order(|project| app.layout.project_collapsed(project), selected)
        });
    }

    /// [`Self::select_adjacent`] over the order `order` gives for the open
    /// Task: the window passes the rows it shows, which the Account groups
    /// and their folds decide.
    pub(crate) fn select_adjacent_in(
        &mut self,
        down: bool,
        cx: &mut Context<'_, Self>,
        order: impl FnOnce(&Self, Option<TaskId>) -> Vec<TaskId>,
    ) {
        let selected = self.selected().or(match self.before_settings {
            Some(Selection::Task(task)) if self.settings_open() => Some(task),
            _ => None,
        });
        let order = order(self, selected);
        if let Some(task) = step(&order, selected, down) {
            self.select(Some(task), cx);
        }
    }

    /// Opens `automation`'s editor and Run history in the Main window.
    pub(crate) fn select_automation(
        &mut self,
        automation: AutomationId,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_selection(Some(Selection::Automation(automation)), cx);
    }

    /// Opens the editor for an Automation that isn't saved yet.
    pub(crate) fn start_new_automation(&mut self, cx: &mut Context<'_, Self>) {
        self.start_new_automation_in(None, cx);
    }

    /// Opens the editor for an Automation that isn't saved yet, set to run
    /// in `project`, or in none.
    pub(crate) fn start_new_automation_in(
        &mut self,
        project: Option<ProjectId>,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_selection(Some(Selection::NewAutomation(project)), cx);
    }

    /// Opens `project`'s screen in the Main window.
    pub(crate) fn select_project(&mut self, project: ProjectId, cx: &mut Context<'_, Self>) {
        self.set_selection(Some(Selection::Project(project)), cx);
    }

    /// Opens `selection`, unless the editor's draft would be lost: see
    /// [`AppState::leave`].
    pub(super) fn set_selection(
        &mut self,
        selection: Option<Selection>,
        cx: &mut Context<'_, Self>,
    ) {
        self.leave(Switch::Open(selection), cx);
    }

    /// Opens `selection` whatever the editor holds: its draft is gone, or
    /// its Automation is. Moving between Settings' sections keeps the draft,
    /// which the Skills section holds. Leaving Settings stops pointing out
    /// the Connectors a notice named.
    pub(super) fn open(&mut self, selection: Option<Selection>, cx: &mut Context<'_, Self>) {
        let into_settings = matches!(selection, Some(Selection::Settings(_)));
        if !(into_settings && self.settings_open()) {
            self.forget_draft();
        }
        if self.selection != selection {
            if into_settings && !self.settings_open() {
                self.before_settings = self.selection;
            } else if !into_settings && self.settings_open() {
                self.pointed_connectors = Vec::new();
            }
            self.selection = selection;
            self.reload_runs(cx);
        }
        cx.notify();
    }
}
