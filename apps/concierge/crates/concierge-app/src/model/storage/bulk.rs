//! Deleting several Tasks at once from Storage's list (ADR 0101): which
//! Tasks can be picked, what goes with the ones picked, and what the pane
//! and the question before it say. A live Task goes as the sidebar deletes
//! it, without the files it made outside its Scratch; a deleted one gives
//! up the Scratch and session files "Clean up deleted Tasks" would take.

use std::path::PathBuf;

use concierge_client::{StorageItem, TaskStorage};
use concierge_core::TaskId;

use super::deletion::Deletion;
use super::title;
use crate::model::previews::size;

/// Why a deleted Task can't be picked.
pub(crate) const NOTHING_TO_CLEAN: &str =
    "Only files in your Folders or home directory are left: remove them one by one.";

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
        format!("{}, {}", tasks(self.tasks.len()), size(self.size()))
    }

    /// The question before it runs: its title, then what goes and what
    /// stays.
    pub(crate) fn question(&self) -> (String, String) {
        let title = match self.tasks.as_slice() {
            [one] => format!("Delete “{}”?", one.title),
            many => format!("Delete {}?", tasks(many.len())),
        };
        (title, self.description())
    }

    fn description(&self) -> String {
        let one = self.tasks.len() == 1;
        let files = |whose: &str| {
            format!(
                "{whose} Scratch and session files ({}) move to the trash.",
                size(self.size())
            )
        };
        let already = self.tasks.iter().filter(|goes| goes.deleted).count();
        let goes = match (self.live.len(), already, one) {
            (0, _, true) => format!("It was deleted already. {}", files("Its")),
            (0, _, false) => format!("They were deleted already. {}", files("Their")),
            (_, 0, true) => format!("Its conversation goes, and {}", files("its")),
            (_, 0, false) => format!("Their conversations go, and {}", files("their")),
            (_, 1, _) => format!(
                "Their conversations go, and {} 1 of them was deleted already and has only \
                 its files left.",
                files("their")
            ),
            (_, already, _) => format!(
                "Their conversations go, and {} {already} of them were deleted already and \
                 have only their files left.",
                files("their")
            ),
        };
        let made = if one { "it" } else { "they" };
        format!("{goes} Files {made} made in your Folders or home directory stay.")
    }
}

/// What the row over the list says: "Select all" while nothing is picked,
/// else how many of the `selectable` Tasks are, and what they take.
pub(crate) fn selection_line(picked: &BulkDeletion, selectable: usize) -> String {
    if picked.is_empty() {
        return "Select all".to_owned();
    }
    format!(
        "{} of {selectable} selected · {}",
        picked.tasks.len(),
        size(picked.size())
    )
}

/// "Deleted 3 Tasks.", or `None` when none was.
pub(crate) fn deleted_line(count: usize) -> Option<String> {
    (count > 0).then(|| format!("Deleted {}.", tasks(count)))
}

/// Why `failed` of the `asked` live Tasks weren't deleted, with the first
/// `error`.
pub(crate) fn failed_line(failed: usize, asked: usize, error: &str) -> String {
    if asked == 1 {
        format!("Couldn't delete the Task. ({error})")
    } else {
        format!("Couldn't delete {failed} of {asked} Tasks. ({error})")
    }
}

/// "1 Task", "3 Tasks".
fn tasks(count: usize) -> String {
    if count == 1 {
        "1 Task".to_owned()
    } else {
        format!("{count} Tasks")
    }
}

#[cfg(test)]
mod tests;
