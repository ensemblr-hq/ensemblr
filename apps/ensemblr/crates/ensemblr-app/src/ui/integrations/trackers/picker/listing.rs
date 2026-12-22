//! The picker's picked issue, which only the user moves, and the list it is
//! picked from.

use gpui::{App, Context};

use super::IssuePicker;
use crate::model::trackers::{self, AssigneeFilter, Standing};

impl IssuePicker {
    /// Once the Machine that listed the picker's clone has dropped out,
    /// lists a connected copy, so long as a Machine is picked and nothing is
    /// being made. The destination stays.
    pub(super) fn follow_listing(&mut self, cx: &mut Context<'_, Self>) {
        let Some(machine) = self.machine.filter(|_| self.making.is_none()) else {
            return;
        };
        let app = self.app.read(cx);
        if let Some(listing) = self
            .project
            .and_then(|project| app.listing_after_drop(project, machine))
        {
            self.retarget(listing, cx);
        }
    }

    /// Takes the first visible issue in `cx` while none is picked, and says a
    /// failure that has no row. An issue picked stays picked, listed or not.
    /// Does nothing while a Workspace is being made.
    pub(super) fn keep_selection(&mut self, cx: &mut App) {
        if self.making.is_some() {
            return;
        }
        self.forget_missing_person(cx);
        if self.selected.is_none() {
            self.selected = self.rows(cx).first().map(|issue| issue.key.clone());
        }
        self.say_lost_failure(cx);
    }

    /// Follows the user changing the search, a filter or the repository in
    /// `cx`: the issue picked stays while it is listed, else the first is
    /// taken.
    pub(super) fn narrowed(&mut self, cx: &mut Context<'_, Self>) {
        self.forget_missing_person(cx);
        let rows = self.rows(cx);
        if trackers::visible_selection(&rows, self.selected.as_ref()).is_none() {
            self.selected = None;
        }
        self.keep_selection(cx);
        cx.notify();
    }

    /// Says the failure in a toast, and drops it, once the Backlog of the
    /// shown repository in `cx` has been read and no visible row holds it.
    fn say_lost_failure(&mut self, cx: &mut App) {
        let (Some((key, _)), Some(project)) = (&self.failed, self.project) else {
            return;
        };
        if self.app.read(cx).backlog_standing(project) != Standing::Ready
            || self.rows(cx).iter().any(|issue| issue.key == *key)
        {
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
