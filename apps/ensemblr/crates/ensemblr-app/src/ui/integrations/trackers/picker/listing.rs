//! The issue picked while the picker's list changes by itself: the Machine
//! that listed it drops out, or its Backlog is read again.

use gpui::{App, Context};

use super::IssuePicker;
use crate::model::trackers::{self, AssigneeFilter, Standing};

impl IssuePicker {
    /// Once the Machine that listed the picker's clone has dropped out,
    /// lists a connected copy, so long as a Machine is picked and nothing is
    /// being made. The destination stays, and so do the issue picked and a
    /// failure shown.
    pub(super) fn follow_listing(&mut self, cx: &mut Context<'_, Self>) {
        let Some(machine) = self.machine.filter(|_| self.making.is_none()) else {
            return;
        };
        let app = self.app.read(cx);
        if let Some(listing) = self
            .project
            .and_then(|project| app.listing_after_drop(project, machine))
        {
            let failed = self.failed.take();
            let selected = self.selected.take();
            self.retarget(listing, cx);
            self.failed = failed;
            self.selected = selected;
            self.held = true;
            self.keep_selection(cx);
        }
    }

    /// Selects the first visible row in `cx` when the selection is empty or
    /// not among the visible rows, so Enter in the search always has a target.
    /// After the list moved by itself the issue picked stays picked. Does
    /// nothing while a Workspace is being made.
    pub(super) fn keep_selection(&mut self, cx: &mut App) {
        if self.making.is_some() {
            return;
        }
        self.forget_missing_person(cx);
        let rows = self.rows(cx);
        if (!self.held || self.selected.is_none())
            && trackers::visible_selection(&rows, self.selected.as_ref()).is_none()
        {
            self.selected = rows.first().map(|issue| issue.key.clone());
        }
        if self.held {
            self.say_lost_failure(cx);
        }
    }

    /// Says the failure shown in a toast, and drops it, once the Backlog of
    /// the shown repository in `cx` holds no row for it. A list that moved by
    /// itself says nothing until it has been read, and a search or a filter
    /// that hides the row is no reason.
    pub(super) fn say_lost_failure(&mut self, cx: &mut App) {
        let (Some((key, _)), Some(project)) = (&self.failed, self.project) else {
            return;
        };
        let app = self.app.read(cx);
        if self.held && app.backlog_standing(project) != Standing::Ready {
            return;
        }
        let issues = app.backlog_issues_for(project);
        let listed = trackers::picker(issues, project, "", &AssigneeFilter::Anyone)
            .into_iter()
            .any(|index| issues.get(index).is_some_and(|issue| issue.key == *key));
        if listed {
            return;
        }
        if let Some((_, why)) = self.failed.take() {
            crate::state::toast::error(self.window, why, cx);
        }
    }

    /// A Person filter names someone of one Machine's Backlog: once the shown
    /// repository's Backlog in `cx` is loaded without them, the filter is
    /// Anyone again, as its button already reads.
    fn forget_missing_person(&mut self, cx: &App) {
        let AssigneeFilter::Person(id) = &self.assignee else {
            return;
        };
        let missing = self
            .project
            .and_then(|project| self.app.read(cx).backlog_for(project))
            .is_some_and(|backlog| {
                backlog.loaded
                    && trackers::assignees(backlog.issues())
                        .iter()
                        .all(|person| person.id != *id)
            });
        if missing {
            self.assignee = AssigneeFilter::Anyone;
        }
    }
}
