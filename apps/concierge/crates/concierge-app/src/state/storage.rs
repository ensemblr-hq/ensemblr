//! [`StorageModel`]: what Concierge and its Tasks keep on disk, as the
//! daemon measures it, for Settings' Storage section (ADR 0051). It reads
//! the report when the pane opens, when the daemon comes back and when the
//! user asks, and runs the user's requests to move files to the trash, one
//! at a time. Each answer carries the report measured again, which takes
//! the old one's place. `bulk` keeps the Tasks picked in the list and
//! deletes them together (ADR 0101).

mod bulk;

use std::collections::HashSet;
use std::path::PathBuf;

use concierge_client::{
    Client, ClientError, StorageReport, TaskStorage, TrashOutcome, TrashRefusal,
};
use concierge_core::TaskId;
use gpui::{Context, Entity, Subscription, Task};

use crate::model::storage::{
    Listing, ProjectChoice, ProjectFilter, Shown, Sort, listed, project_choices, trashed_message,
};
use crate::state::app::{AppState, NOT_CONNECTED};
use crate::words::tr_with;

/// What the last move to the trash did, for the pane to say.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct TrashNotice {
    /// "Moved 3 items (2.1 MB) to the trash.", when anything went.
    pub(crate) moved: Option<String>,
    /// What stayed, and why.
    pub(crate) refused: Vec<TrashRefusal>,
}

/// The storage report and what the user does with it.
pub(crate) struct StorageModel {
    app: Entity<AppState>,
    /// What the daemon measured last.
    report: Option<StorageReport>,
    /// Why the report couldn't be read.
    load_failed: Option<String>,
    /// The connection the report was read on.
    generation: u64,
    /// Counts the reports a move to the trash brought, so a measurement
    /// asked for before one landed doesn't put the older report back.
    trash_reports: u64,
    listing: Listing,
    /// The Tasks whose files show.
    expanded: HashSet<TaskId>,
    /// The Tasks picked to delete together, all of them in the list.
    selected: HashSet<TaskId>,
    /// What the last move to the trash did.
    notice: Option<TrashNotice>,
    /// Why the daemon refused the last move to the trash.
    refusal: Option<String>,
    loading: Option<Task<()>>,
    trashing: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl StorageModel {
    /// Reads the report now, and again whenever the daemon comes back.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let subscriptions = vec![cx.observe(&app, |this, app, cx| {
            if app.read(cx).generation() != this.generation {
                this.load(cx);
            }
            cx.notify();
        })];
        let mut this = Self {
            app,
            report: None,
            load_failed: None,
            generation: 0,
            trash_reports: 0,
            listing: Listing::default(),
            expanded: HashSet::new(),
            selected: HashSet::new(),
            notice: None,
            refusal: None,
            loading: None,
            trashing: None,
            _subscriptions: subscriptions,
        };
        this.load(cx);
        this
    }

    /// Asks the daemon to measure again. The report shown stays until the
    /// new one arrives.
    pub(crate) fn load(&mut self, cx: &mut Context<'_, Self>) {
        let app = self.app.read(cx);
        self.generation = app.generation();
        let Some(client) = app.client().cloned() else {
            return;
        };
        let read = app.io().run(async move { client.storage().await });
        let asked_at = self.trash_reports;
        self.loading = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else {
                return;
            };
            let _gone = this.update(cx, |this, cx| {
                this.loading = None;
                // A move to the trash landed meanwhile: its report is newer.
                if this.trash_reports != asked_at {
                    cx.notify();
                    return;
                }
                match read {
                    Ok(report) => this.set_report(report),
                    Err(error) => {
                        tracing::warn!(%error, "couldn't measure what Concierge keeps on disk");
                        this.load_failed = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Moves `paths` to the trash, unless a move is on its way already or
    /// there is nothing to move. Whether it went out.
    pub(crate) fn trash(&mut self, paths: Vec<PathBuf>, cx: &mut Context<'_, Self>) -> bool {
        if paths.is_empty() || self.trashing.is_some() {
            return false;
        }
        let app = self.app.read(cx);
        let Some(client) = app.client().cloned() else {
            self.refusal = Some(NOT_CONNECTED.to_string());
            cx.notify();
            return false;
        };
        self.refusal = None;
        self.notice = None;
        let moved = app.io().run(async move { client.trash_files(paths).await });
        self.trashing = Some(cx.spawn(async move |this, cx| {
            let moved = moved.await;
            let _gone = this.update(cx, |this, cx| {
                this.trashing = None;
                // `None`: the runtime stopped, as it does when the app quits.
                if let Some(moved) = moved {
                    this.trashed(moved);
                }
                cx.notify();
            });
        }));
        cx.notify();
        true
    }

    /// Takes the trash's one-at-a-time slot: refuses while a deletion runs
    /// or with no daemon to ask, else clears the last refusal and notice.
    /// Returns the client to ask, or `None` after saying why not.
    fn take_trash_slot(&mut self, cx: &mut Context<'_, Self>) -> Option<Client> {
        let refusal = if self.trashing.is_some() {
            crate::model::publishing::STILL_RUNNING
        } else if let Some(client) = self.app.read(cx).client().cloned() {
            self.refusal = None;
            self.notice = None;
            return Some(client);
        } else {
            NOT_CONNECTED
        };
        self.refusal = Some(refusal.to_string());
        cx.notify();
        None
    }

    /// Removes the deleted Task `task` from the Sync server for good, then
    /// measures again. Shares the trash's one-at-a-time slot, so the pane
    /// locks while it runs. Whether the request went out.
    ///
    /// The Task is gone either way; a failed measure only leaves the old report
    /// until the pane asks again.
    pub(crate) fn remove_from_server(&mut self, task: TaskId, cx: &mut Context<'_, Self>) -> bool {
        let Some(client) = self.take_trash_slot(cx) else {
            return false;
        };
        let app = self.app.read(cx);
        let removed = app.io().run(async move {
            client.remove_from_server(task).await?;
            Ok::<_, ClientError>(client.storage().await.ok())
        });
        self.trashing = Some(cx.spawn(async move |this, cx| {
            let removed = removed.await;
            let _gone = this.update(cx, |this, cx| {
                this.trashing = None;
                match removed {
                    Some(Ok(Some(report))) => {
                        this.refusal = None;
                        this.trash_reports += 1;
                        this.set_report(report);
                    }
                    Some(Ok(None)) => {
                        this.refusal = None;
                        this.load(cx);
                    }
                    Some(Err(error)) => {
                        tracing::warn!(%error, "couldn't remove a Task from the Sync server");
                        this.refusal = Some(tr_with(
                            "settings-m-storage-remove-failed",
                            &[("error", error.to_string().into())],
                        ));
                    }
                    None => {}
                }
                cx.notify();
            });
        }));
        cx.notify();
        true
    }

    /// Takes in the daemon's answer to a move to the trash.
    fn trashed(&mut self, moved: Result<TrashOutcome, ClientError>) {
        match moved {
            Ok(outcome) => {
                self.notice = Some(TrashNotice {
                    moved: trashed_message(&outcome),
                    refused: outcome.refused,
                });
                self.trash_reports += 1;
                self.set_report(outcome.report);
            }
            Err(error) => {
                tracing::warn!(%error, "couldn't move files to the trash");
                self.refusal = Some(tr_with(
                    "settings-m-storage-trash-failed",
                    &[("error", error.to_string().into())],
                ));
            }
        }
    }

    /// Shows `report`, dropping a Project filter none of its Tasks is in,
    /// and the picked Tasks it no longer lists. A fresh report ends a
    /// failed Refresh before it.
    fn set_report(&mut self, report: StorageReport) {
        self.load_failed = None;
        let project = self.listing.project;
        if project != ProjectFilter::Any
            && project_choices(&report.tasks)
                .iter()
                .all(|choice| choice.filter != project)
        {
            self.listing.project = ProjectFilter::Any;
        }
        self.report = Some(report);
        self.keep_selection_listed();
    }

    /// Shows the Tasks `shown` admits. The picked Tasks it hides are no
    /// longer picked.
    pub(crate) fn set_shown(&mut self, shown: Shown, cx: &mut Context<'_, Self>) {
        self.listing.shown = shown;
        self.filtered(cx);
    }

    /// Shows the Tasks of `project`. The picked Tasks it hides are no
    /// longer picked.
    pub(crate) fn set_project(&mut self, project: ProjectFilter, cx: &mut Context<'_, Self>) {
        self.listing.project = project;
        self.filtered(cx);
    }

    /// Lets go of the picked Tasks a new filter hides, and redraws.
    fn filtered(&mut self, cx: &mut Context<'_, Self>) {
        self.keep_selection_listed();
        cx.notify();
    }

    pub(crate) fn set_sort(&mut self, sort: Sort, cx: &mut Context<'_, Self>) {
        self.listing.sort = sort;
        cx.notify();
    }

    /// Shows `task`'s files, or hides them.
    pub(crate) fn toggle(&mut self, task: TaskId, cx: &mut Context<'_, Self>) {
        if !self.expanded.remove(&task) {
            self.expanded.insert(task);
        }
        cx.notify();
    }

    pub(crate) fn is_expanded(&self, task: TaskId) -> bool {
        self.expanded.contains(&task)
    }

    /// Stops saying what the last move to the trash did.
    pub(crate) fn dismiss_notice(&mut self, cx: &mut Context<'_, Self>) {
        self.notice = None;
        self.refusal = None;
        cx.notify();
    }

    /// The Tasks the list shows, in its order.
    pub(crate) fn listed(&self) -> Vec<&TaskStorage> {
        self.report
            .as_ref()
            .map_or_else(Vec::new, |report| listed(&report.tasks, &self.listing))
    }

    /// The choices of the Project filter.
    pub(crate) fn project_choices(&self) -> Vec<ProjectChoice> {
        self.report
            .as_ref()
            .map_or_else(Vec::new, |report| project_choices(&report.tasks))
    }

    /// Takes in a report read elsewhere, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn loaded(&mut self, report: StorageReport, cx: &mut Context<'_, Self>) {
        self.set_report(report);
        cx.notify();
    }

    /// Takes in what a move to the trash did, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn show_outcome(&mut self, outcome: TrashOutcome, cx: &mut Context<'_, Self>) {
        self.trashed(Ok(outcome));
        cx.notify();
    }

    /// Takes in a failure to read the report, as the snapshots do.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn failed(&mut self, error: &str, cx: &mut Context<'_, Self>) {
        self.load_failed = Some(error.to_owned());
        cx.notify();
    }

    pub(crate) const fn report(&self) -> Option<&StorageReport> {
        self.report.as_ref()
    }

    pub(crate) const fn listing(&self) -> &Listing {
        &self.listing
    }

    pub(crate) const fn notice(&self) -> Option<&TrashNotice> {
        self.notice.as_ref()
    }

    pub(crate) fn refusal(&self) -> Option<&str> {
        self.refusal.as_deref()
    }

    pub(crate) fn load_failed(&self) -> Option<&str> {
        self.load_failed.as_deref()
    }

    /// Whether the daemon is measuring.
    pub(crate) const fn is_measuring(&self) -> bool {
        self.loading.is_some()
    }

    /// Whether a move to the trash is on its way.
    pub(crate) const fn is_trashing(&self) -> bool {
        self.trashing.is_some()
    }

    pub(crate) const fn app(&self) -> &Entity<AppState> {
        &self.app
    }
}

impl crate::state::loading::Loading for StorageModel {
    fn app(&self) -> &Entity<AppState> {
        StorageModel::app(self)
    }

    fn load_failed(&self) -> Option<&str> {
        StorageModel::load_failed(self)
    }

    fn load(&mut self, cx: &mut Context<'_, Self>) {
        StorageModel::load(self, cx);
    }
}

#[cfg(test)]
mod tests;
