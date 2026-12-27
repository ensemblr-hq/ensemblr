//! Deleting several Tasks at once from Storage's list (ADR 0101): which
//! Tasks can be picked, what goes with the ones picked, and what the pane
//! and the question before it say. A live Task goes as the sidebar deletes
//! it, without the files it made outside its Scratch; a deleted one gives
//! up the Scratch and session files "Clean up deleted Tasks" would take.

use std::path::PathBuf;

use concierge_client::{StorageItem, TaskStorage};
use concierge_core::TaskId;
use ensemblr_lang::Msg;

use super::deletion::Deletion;
use super::title;
use crate::words::{msg, tr, tr_with};
use concierge_client::readable_size as size;

/// Why a deleted Task can't be picked.
pub(crate) const NOTHING_TO_CLEAN: Msg = msg("settings-m-storage-nothing-to-clean");

/// Whether `task` can be picked: a live Task always, a deleted one while
/// its Scratch or session files are still there.
pub(crate) fn selectable(task: &TaskStorage) -> bool {
    task.deleted.is_none() || !leftovers(task).is_empty()
}

/// The Scratch and session files a deleted Task left that are still there,
/// as the daemon marks them for "Clean up deleted Tasks".
fn leftovers(task: &TaskStorage) -> Vec<&StorageItem> {
    task.items
        .iter()
        .filter(|item| item.cleanup && item.exists)
        .collect()
}

/// One Task of a bulk deletion, as the question lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Goes {
    pub(crate) title: String,
    /// Whether it was deleted already, so only its files go.
    pub(crate) deleted: bool,
    /// The bytes that go to the trash with it.
    pub(crate) size: u64,
}

impl Goes {
    fn of(task: &TaskStorage) -> Self {
        let size = if task.deleted.is_some() {
            leftovers(task)
                .iter()
                .fold(0_u64, |total, item| total.saturating_add(item.size))
        } else {
            let deletion = Deletion::of(task);
            [
                deletion.scratch,
                deletion.session,
                deletion.codex,
                deletion.pi,
            ]
            .into_iter()
            .flatten()
            .fold(0, u64::saturating_add)
        };
        Self {
            title: title(task).to_owned(),
            deleted: task.deleted.is_some(),
            size,
        }
    }
}

/// What deleting the picked Tasks does, worked out when the user asks so
/// the question and the deletion name the same Tasks and files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct BulkDeletion {
    /// The live Tasks to delete. The daemon moves each one's Scratch and
    /// session files to the trash as it deletes it.
    pub(crate) live: Vec<TaskId>,
    /// The Scratch and session files the deleted Tasks left, to move to the
    /// trash.
    pub(crate) leftovers: Vec<PathBuf>,
    /// Each Task, in the order given.
    pub(crate) tasks: Vec<Goes>,
}

impl BulkDeletion {
    /// What deleting `tasks` does. A Task that can't be picked is left out.
    pub(crate) fn of(tasks: &[&TaskStorage]) -> Self {
        let picked: Vec<&TaskStorage> = tasks.iter().copied().filter(|t| selectable(t)).collect();
        Self {
            live: picked
                .iter()
                .filter(|task| task.deleted.is_none())
                .map(|task| task.id)
                .collect(),
            leftovers: picked
                .iter()
                .filter(|task| task.deleted.is_some())
                .flat_map(|task| leftovers(task))
                .map(|item| item.path.clone())
                .collect(),
            tasks: picked.iter().map(|task| Goes::of(task)).collect(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.tasks.is_empty()
    }

    /// The bytes that go to the trash.
    pub(crate) fn size(&self) -> u64 {
        self.tasks
            .iter()
            .fold(0, |total, goes| total.saturating_add(goes.size))
    }

    /// "3 Tasks, 2.1 MB".
    pub(crate) fn summary(&self) -> String {
        tr_with(
            "settings-m-storage-bulk-summary",
            &[
                ("count", self.tasks.len().into()),
                ("size", size(self.size()).into()),
            ],
        )
    }

    /// The question before it runs: its title, then what goes and what
    /// stays.
    pub(crate) fn question(&self) -> (String, String) {
        let title = match self.tasks.as_slice() {
            [one] => tr_with(
                "settings-m-storage-bulk-delete-one",
                &[("title", one.title.as_str().into())],
            ),
            many => tr_with(
                "settings-m-storage-bulk-delete-many",
                &[("count", many.len().into())],
            ),
        };
        (title, self.description())
    }

    /// What goes and what stays, for the question's text.
    fn description(&self) -> String {
        let one = self.tasks.len() == 1;
        let size = size(self.size());
        let already = self.tasks.iter().filter(|goes| goes.deleted).count();
        let size = ("size", size.into());
        match (self.live.len(), already, one) {
            (0, _, true) => tr_with("settings-m-storage-bulk-description-already-one", &[size]),
            (0, _, false) => tr_with("settings-m-storage-bulk-description-already-many", &[size]),
            (_, 0, true) => tr_with("settings-m-storage-bulk-description-live-one", &[size]),
            (_, 0, false) => tr_with("settings-m-storage-bulk-description-live-many", &[size]),
            (_, 1, _) => tr_with("settings-m-storage-bulk-description-mixed-one", &[size]),
            (_, already, _) => tr_with(
                "settings-m-storage-bulk-description-mixed-many",
                &[size, ("already", already.into())],
            ),
        }
    }
}

/// What the row over the list says: "Select all" while nothing is picked,
/// else how many of the `selectable` Tasks are, and what they take.
pub(crate) fn selection_line(picked: &BulkDeletion, selectable: usize) -> String {
    if picked.is_empty() {
        return tr("settings-m-storage-select-all").to_owned();
    }
    tr_with(
        "settings-m-storage-selection-line",
        &[
            ("picked", picked.tasks.len().into()),
            ("selectable", selectable.into()),
            ("size", size(picked.size()).into()),
        ],
    )
}

/// "Deleted 3 Tasks.", or `None` when none was.
pub(crate) fn deleted_line(count: usize) -> Option<String> {
    (count > 0).then(|| {
        tr_with(
            "settings-m-storage-bulk-deleted",
            &[("count", count.into())],
        )
    })
}

/// Why `failed` of the `asked` live Tasks weren't deleted, with the first
/// `error`.
pub(crate) fn failed_line(failed: usize, asked: usize, error: &str) -> String {
    if asked == 1 {
        tr_with(
            "settings-m-storage-bulk-failed-one",
            &[("error", error.into())],
        )
    } else {
        tr_with(
            "settings-m-storage-bulk-failed-many",
            &[
                ("failed", failed.into()),
                ("asked", asked.into()),
                ("error", error.into()),
            ],
        )
    }
}

#[cfg(test)]
mod tests;
