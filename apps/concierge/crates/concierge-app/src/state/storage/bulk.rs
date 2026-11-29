//! The Tasks picked in Storage's list, and deleting them together (ADR
//! 0101). The daemon deletes the live ones one by one, as the sidebar
//! deletes one, then moves the files the deleted ones left to the trash in
//! one go. The pane then shows the report measured afterwards.

use std::collections::HashSet;
use std::path::PathBuf;

use concierge_client::{Client, ClientError, StorageReport, TaskStorage, TrashOutcome};
use concierge_core::TaskId;
use gpui::Context;

use super::{StorageModel, TrashNotice};
use crate::model::publishing::STILL_RUNNING;
use crate::model::storage::bulk::{BulkDeletion, deleted_line, failed_line, selectable};
use crate::model::storage::trashed_message;
use crate::state::app::NOT_CONNECTED;
use crate::words::tr_with;

/// Whole sentences read as one note, spaced as the language on screen spaces them.
///
/// # Arguments
/// * `sentences` - the sentences, in order.
///
/// # Returns
/// The joined text.
fn join_all(sentences: &[String]) -> String {
    let parts: Vec<&str> = sentences.iter().map(String::as_str).collect();
    ensemblr_lang::join_sentences(&parts)
}

/// What the daemon said to a bulk deletion.
struct Outcome {
    /// How many live Tasks it was asked to delete.
    asked: usize,
    /// Why it refused each live Task it didn't delete.
    failed: Vec<String>,
    /// Its answer to moving the deleted Tasks' files, when there were any.
    trashed: Option<Result<TrashOutcome, ClientError>>,
    /// The report measured afterwards, when the trash brought none.
    report: Option<StorageReport>,
}

impl StorageModel {
    /// Picks `task`, or lets it go.
    pub(crate) fn set_selected(
        &mut self,
        task: TaskId,
        selected: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if selected {
            self.selected.insert(task);
        } else {
            self.selected.remove(&task);
        }
        cx.notify();
    }

    /// Picks every Task the list shows that can be picked, or none.
    pub(crate) fn select_all(&mut self, all: bool, cx: &mut Context<'_, Self>) {
        self.selected = if all {
            self.selectable_ids()
        } else {
            HashSet::new()
        };
        cx.notify();
    }

    pub(crate) fn is_selected(&self, task: TaskId) -> bool {
        self.selected.contains(&task)
    }

    /// The picked Tasks, in the list's order.
    pub(crate) fn selected(&self) -> Vec<&TaskStorage> {
        self.listed()
            .into_iter()
            .filter(|task| self.selected.contains(&task.id))
            .collect()
    }

    /// How many Tasks the list shows that can be picked.
    pub(crate) fn selectable_count(&self) -> usize {
        self.selectable_ids().len()
    }

    /// Lets go of the picked Tasks the list no longer shows, or that can't
    /// be picked any longer, so what goes is what the user sees checked.
    pub(super) fn keep_selection_listed(&mut self) {
        let shown = self.selectable_ids();
        self.selected.retain(|task| shown.contains(task));
    }

    fn selectable_ids(&self) -> HashSet<TaskId> {
        self.listed()
            .into_iter()
            .filter(|task| selectable(task))
            .map(|task| task.id)
            .collect()
    }

    /// Deletes what `bulk` names, exactly as the question listed it.
    /// Shares the trash's one-at-a-time slot, so the pane locks while it
    /// runs. Whether it went out.
    pub(crate) fn delete_tasks(&mut self, bulk: BulkDeletion, cx: &mut Context<'_, Self>) -> bool {
        if bulk.is_empty() {
            return false;
        }
        if self.trashing.is_some() {
            self.refusal = Some(STILL_RUNNING.to_string());
            cx.notify();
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
        let ran = app
            .io()
            .run(async move { run(&client, &bulk.live, bulk.leftovers).await });
        self.trashing = Some(cx.spawn(async move |this, cx| {
            let ran = ran.await;
            let _gone = this.update(cx, |this, cx| {
                this.trashing = None;
                // `None`: the runtime stopped, as it does when the app quits.
                if let Some(outcome) = ran {
                    this.bulk_deleted(outcome, cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
        true
    }

    /// Takes in what the daemon said to a bulk deletion: what went, what
    /// it refused, and the report measured afterwards.
    fn bulk_deleted(&mut self, outcome: Outcome, cx: &mut Context<'_, Self>) {
        self.selected = HashSet::new();
        let mut moved: Vec<String> = deleted_line(outcome.asked - outcome.failed.len())
            .into_iter()
            .collect();
        let mut problems: Vec<String> = outcome
            .failed
            .first()
            .map(|error| failed_line(outcome.failed.len(), outcome.asked, error))
            .into_iter()
            .collect();
        let mut refused = Vec::new();
        let mut report = outcome.report;
        match outcome.trashed {
            Some(Ok(trash)) => {
                moved.extend(trashed_message(&trash));
                refused = trash.refused;
                report = Some(trash.report);
            }
            Some(Err(error)) => {
                tracing::warn!(%error, "couldn't move deleted Tasks' files to the trash");
                problems.push(tr_with(
                    "settings-m-storage-bulk-trash-failed",
                    &[("error", error.to_string().into())],
                ));
            }
            None => {}
        }
        if !moved.is_empty() || !refused.is_empty() {
            self.notice = Some(TrashNotice {
                moved: (!moved.is_empty()).then(|| join_all(&moved)),
                refused,
            });
        }
        self.refusal = (!problems.is_empty()).then(|| join_all(&problems));
        match report {
            Some(report) => {
                self.trash_reports += 1;
                self.set_report(report);
            }
            None => self.load(cx),
        }
    }
}

/// Deletes each of `live`, then moves `leftovers` to the trash, then
/// measures again unless the trash's answer carries the report. A Task the
/// daemon refuses doesn't stop the others.
async fn run(client: &Client, live: &[TaskId], leftovers: Vec<PathBuf>) -> Outcome {
    let mut failed = Vec::new();
    for task in live {
        if let Err(error) = client.delete_task(*task).await {
            tracing::warn!(%error, %task, "couldn't delete a Task");
            failed.push(error.to_string());
        }
    }
    let trashed = if leftovers.is_empty() {
        None
    } else {
        Some(client.trash_files(leftovers).await)
    };
    let report = match &trashed {
        Some(Ok(_)) => None,
        _ => client.storage().await.ok(),
    };
    Outcome {
        asked: live.len(),
        failed,
        trashed,
        report,
    }
}
