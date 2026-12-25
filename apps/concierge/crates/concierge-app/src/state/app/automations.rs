//! What [`AppState`] knows of Automations: the list and the open one's Runs,
//! read from the daemon and kept current. What the user does to an Automation
//! is in `commands`.
//!
//! Automations don't notify the app: a view that shows them subscribes to
//! [`ListChanged`], [`RunsChanged`] or both.

use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_client::{AutomationInfo, RunInfo};
use concierge_core::{AutomationId, TaskId};
use gpui::{Context, EventEmitter, Task};

use super::AppState;
use crate::model::automations::{AutomationList, run_deletion_note};
use crate::model::selection::Selection;

mod commands;

/// How many Runs the history asks for. The daemon may send fewer.
const RUN_HISTORY_LIMIT: u32 = 50;

/// How long the question before deleting a Task waits to hear whether the
/// Task is a Run. Past it, the question goes without the note.
const RUN_LOOKUP_WAIT: Duration = Duration::from_millis(500);

/// The Automations in their order, or one of them, changed.
pub(crate) struct ListChanged;

/// The Runs the open Automation's history shows, or whether reading them
/// failed, changed.
pub(crate) struct RunsChanged;

impl EventEmitter<ListChanged> for AppState {}

impl EventEmitter<RunsChanged> for AppState {}

/// The Automations and their Runs, and the reads that keep them current.
#[derive(Default)]
pub(super) struct Automations {
    list: AutomationList,
    /// The read of the list on its way.
    listing: Option<Task<()>>,
    /// The read of the open Automation's Runs on its way.
    history: Option<Task<()>>,
    /// The Runs moved during that read, so they are read once more after it.
    again: bool,
}

impl Automations {
    /// Returns the Automations and the Runs read for them.
    pub(super) const fn list(&self) -> &AutomationList {
        &self.list
    }
}

impl AppState {
    /// Returns the Automations and the Runs read for them.
    pub(crate) const fn automations(&self) -> &AutomationList {
        self.automations.list()
    }

    /// Writes Automations' prompts into `directory` to open them in the
    /// user's own editor (ADR 0062).
    pub(crate) fn keep_prompts_in(&mut self, directory: Option<PathBuf>) {
        self.prompt_directory = directory;
    }

    /// Where an Automation's prompt goes to open in the user's editor.
    pub(crate) fn prompt_directory(&self) -> Option<&Path> {
        self.prompt_directory.as_deref()
    }

    /// Reads the Automations from the daemon again, dropping a read still on
    /// its way. There is no subscription to them, so this runs on every
    /// connect, when the Main window comes back to the front, and after this
    /// UI changes one.
    pub(crate) fn load_automations(&mut self, cx: &mut Context<'_, Self>) {
        self.automations.listing = self.read(
            "Automations",
            |client| async move { client.list_automations().await },
            |this| this.automations.listing = None,
            |this, automations, cx| {
                if let Some(automations) = automations {
                    this.automations_loaded(automations, cx);
                }
            },
            cx,
        );
    }

    /// Takes in the Automations the daemon listed. An open Automation that
    /// is no longer there, deleted from another client, closes.
    pub(crate) fn automations_loaded(
        &mut self,
        automations: Vec<AutomationInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        let moved = self.automations.list.reset(automations);
        self.forget_deleted_automation_tabs(cx);
        if let Some(Selection::Automation(open)) = self.selection
            && self.automations().get(open).is_none()
        {
            // Deleted from another client: nothing left to keep the edits for.
            self.open(None, cx);
        }
        if moved {
            cx.emit(ListChanged);
        }
    }

    /// Reads the Automations and the open one's history after a sync brought
    /// changes to either.
    pub(super) fn automations_synced(&mut self, cx: &mut Context<'_, Self>) {
        self.load_automations(cx);
        self.runs_moved(cx);
    }

    /// Replaces the read of the open Automation's Runs with a new one, for
    /// when another Automation opens, the daemon comes back or the user tries
    /// again. When it can't, the history says so and offers to try again,
    /// unless it already has Runs to show. With no saved Automation open,
    /// nothing is read.
    pub(crate) fn reload_runs(&mut self, cx: &mut Context<'_, Self>) {
        self.automations.history = None;
        self.automations.again = false;
        let Some(Selection::Automation(open)) = self.selection else {
            return;
        };
        if self.automations.list.set_runs_failed(open, false) {
            cx.emit(RunsChanged);
        }
        self.automations.history = self.read(
            "Runs",
            move |client| async move { client.automation_runs(open, RUN_HISTORY_LIMIT).await },
            |this| this.automations.history = None,
            move |this, runs, cx| {
                match runs {
                    Some(runs) => this.runs_loaded(open, runs, cx),
                    None => this.runs_not_loaded(open, cx),
                }
                if std::mem::take(&mut this.automations.again) {
                    this.reload_runs(cx);
                }
            },
            cx,
        );
        if self.automations.history.is_none() {
            self.runs_not_loaded(open, cx);
        }
    }

    /// Reads the open Automation's Runs again because they may have moved. A
    /// burst of these makes one read after the one on its way, not one each.
    fn runs_moved(&mut self, cx: &mut Context<'_, Self>) {
        if self.automations.history.is_some() {
            self.automations.again = true;
        } else {
            self.reload_runs(cx);
        }
    }

    /// Reads the open Automation's Runs again if the Task `task`, which just
    /// changed or was deleted, may be one of them: it is one the history
    /// lists, or it is `new`, and a new Task may be a Run that just started.
    /// Other Tasks changing, as they do while Claude answers, leave the
    /// history alone.
    pub(super) fn run_task_changed(&mut self, task: TaskId, new: bool, cx: &mut Context<'_, Self>) {
        let Some(Selection::Automation(open)) = self.selection else {
            return;
        };
        if new
            || self
                .automations()
                .runs(open)
                .iter()
                .any(|run| run.task == task)
        {
            self.runs_moved(cx);
        }
    }

    /// Takes in the Runs the daemon listed for `automation`.
    pub(crate) fn runs_loaded(
        &mut self,
        automation: AutomationId,
        runs: Vec<RunInfo>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.automations.list.set_runs(automation, runs) {
            cx.emit(RunsChanged);
        }
    }

    /// Says in the history of `automation` that its Runs couldn't be read.
    fn runs_not_loaded(&mut self, automation: AutomationId, cx: &mut Context<'_, Self>) {
        if self.automations.list.set_runs_failed(automation, true) {
            cx.emit(RunsChanged);
        }
    }

    /// What the question before deleting `task` should add: that the Task is
    /// a Run of an Automation, and Run history keeps the Run. Resolves to
    /// `None` when it isn't a Run, when the Automation isn't listed, or when
    /// the daemon doesn't say; deleting never waits on the answer being
    /// there.
    pub(crate) fn run_deletion_note(
        &self,
        task: TaskId,
        cx: &mut Context<'_, Self>,
    ) -> Task<Option<String>> {
        let Some(client) = self.client.clone() else {
            return Task::ready(None);
        };
        let asked = self.io.run(async move {
            tokio::time::timeout(RUN_LOOKUP_WAIT, client.run_of_task(task)).await
        });
        cx.spawn(async move |this, cx| {
            let run = match asked.await {
                Some(Ok(Ok(Some(run)))) => run,
                Some(Ok(Ok(None))) | None => return None,
                Some(Err(_)) => {
                    tracing::debug!("the daemon didn't say in time whether the Task is a Run");
                    return None;
                }
                Some(Ok(Err(error))) => {
                    tracing::debug!(%error, "couldn't tell whether the Task is a Run");
                    return None;
                }
            };
            this.update(cx, |this, _| {
                this.automations()
                    .get(run.automation)
                    .map(|automation| run_deletion_note(&automation.spec.name))
            })
            .ok()
            .flatten()
        })
    }
}

#[cfg(test)]
mod tests;
