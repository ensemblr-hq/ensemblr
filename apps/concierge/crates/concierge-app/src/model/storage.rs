//! Settings' Storage section as plain data (ADR 0051): which Tasks the list
//! shows and in what order, the totals as shares of the whole, what each
//! item is, what a bulk action takes, and the lines the pane says.
//! `deletion` is what the question before deleting a Task says goes, and
//! `bulk` what deleting the Tasks picked in the list does (ADR 0101).

pub(crate) mod bulk;
pub(crate) mod deletion;

use std::path::PathBuf;

use concierge_client::{
    StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage, TrashOutcome,
};
use concierge_core::{OutputChange, ProjectId};

use crate::model::automations::relative;
use crate::model::previews::size;

/// The line at the top of the pane.
pub(crate) const INTRO: &str = "Your Tasks, and everything Concierge and its Tasks keep on this \
     computer, deleted Tasks included. Files you remove here go to the trash.";

/// What "Clean up deleted Tasks" takes, and what it leaves.
pub(crate) const CLEANUP_LINE: &str = "Their Scratch, Claude Code, Codex and Pi session files. Files they \
     made in your Folders or home directory stay: remove those one by one under Tasks.";

/// What the list of Tasks is.
pub(crate) const TASKS_LINE: &str = "Every live Task, and each deleted Task that still has files \
     on disk, with what it keeps. Check several to delete them together.";

/// What an orphan is.
pub(crate) const ORPHANS_LINE: &str =
    "Scratch folders and Claude Code files that belong to no Task Concierge knows.";

/// What removing the speech model costs.
pub(crate) const SPEECH_MODEL_NOTE: &str = "Dictation downloads it again the next time it's used.";

/// Why a live Task's Scratch or Claude Code files can't be removed.
pub(crate) const IN_USE: &str = "The Task still uses it. Delete the Task to remove it.";

/// Why an Output that is there can't be removed.
pub(crate) const OUTSIDE: &str = "It is outside the folders Concierge may clean up.";

/// What shows for a Task that has no title yet.
pub(crate) const UNTITLED: &str = "Untitled";

/// Which Tasks the list shows, by whether they were deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Shown {
    #[default]
    All,
    Live,
    Deleted,
}

impl Shown {
    /// Every choice, in the order the control shows them.
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Live, Self::Deleted];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Live => "Live",
            Self::Deleted => "Deleted",
        }
    }

    const fn admits(self, task: &TaskStorage) -> bool {
        match self {
            Self::All => true,
            Self::Live => task.deleted.is_none(),
            Self::Deleted => task.deleted.is_some(),
        }
    }
}

/// Which Tasks the list shows, by Project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ProjectFilter {
    #[default]
    Any,
    /// Tasks in no Project.
    NoProject,
    Project(ProjectId),
}

impl ProjectFilter {
    fn admits(self, task: &TaskStorage) -> bool {
        match self {
            Self::Any => true,
            Self::NoProject => task.project.is_none(),
            Self::Project(project) => task.project == Some(project),
        }
    }
}

/// The order of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Sort {
    /// The largest first.
    #[default]
    Size,
    /// The latest first: the last activity of a live Task, the deletion of
    /// a deleted one.
    Date,
}

impl Sort {
    /// Every choice, in the order the control shows them.
    pub(crate) const ALL: [Self; 2] = [Self::Size, Self::Date];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Size => "Size",
            Self::Date => "Date",
        }
    }
}

/// How the list is filtered and ordered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Listing {
    pub(crate) shown: Shown,
    pub(crate) project: ProjectFilter,
    pub(crate) sort: Sort,
}

/// The Tasks of `tasks` that `listing` admits, in its order. Ties keep the
/// daemon's order, most recently active first.
pub(crate) fn listed<'a>(tasks: &'a [TaskStorage], listing: &Listing) -> Vec<&'a TaskStorage> {
    let mut listed: Vec<&TaskStorage> = tasks
        .iter()
        .filter(|task| listing.shown.admits(task) && listing.project.admits(task))
        .collect();
    match listing.sort {
        Sort::Size => listed.sort_by_key(|task| std::cmp::Reverse(task.size)),
        Sort::Date => listed.sort_by_key(|task| std::cmp::Reverse(date(task))),
    }
    listed
}

/// The quiet line under the list that says how many deleted Tasks with
/// nothing left on disk the daemon left out of `report`, when `listing`
/// would show them: deleted Tasks, from every Project (ADR 0085).
pub(crate) fn hidden_line(report: &StorageReport, listing: &Listing) -> Option<String> {
    if listing.shown == Shown::Live || listing.project != ProjectFilter::Any {
        return None;
    }
    report.hidden_line()
}

/// When `task` last changed: its deletion, or its last activity while it
/// is live.
pub(crate) fn date(task: &TaskStorage) -> u64 {
    task.deleted.unwrap_or(task.last_activity)
}

/// One choice of the Project filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectChoice {
    pub(crate) filter: ProjectFilter,
    pub(crate) name: String,
}

/// The Projects the Tasks in `tasks` are in, by name, then "No Project"
/// when a Task is in none. "All Projects" isn't one of them.
pub(crate) fn project_choices(tasks: &[TaskStorage]) -> Vec<ProjectChoice> {
    let mut choices: Vec<ProjectChoice> = Vec::new();
    for task in tasks {
        let Some(project) = task.project else {
            continue;
        };
        if choices
            .iter()
            .all(|choice| choice.filter != ProjectFilter::Project(project))
        {
            choices.push(ProjectChoice {
                filter: ProjectFilter::Project(project),
                name: task
                    .project_name
                    .clone()
                    .unwrap_or_else(|| "Unnamed Project".to_owned()),
            });
        }
    }
    choices.sort_by_cached_key(|choice| choice.name.to_lowercase());
    if tasks.iter().any(|task| task.project.is_none()) {
        choices.push(ProjectChoice {
            filter: ProjectFilter::NoProject,
            name: "No Project".to_owned(),
        });
    }
    choices
}

/// What the Project filter's button says for `filter`.
pub(crate) fn project_label(filter: ProjectFilter, choices: &[ProjectChoice]) -> String {
    choices
        .iter()
        .find(|choice| choice.filter == filter)
        .map_or_else(|| "All Projects".to_owned(), |choice| choice.name.clone())
}

/// `task`'s title, or [`UNTITLED`].
pub(crate) fn title(task: &TaskStorage) -> &str {
    task.title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(UNTITLED)
}

/// The question before a deleted Task goes from the Sync server for good
/// (ADR 0079): its title, and what follows.
pub(crate) fn remove_from_server_question(task: &TaskStorage, server: &str) -> (String, String) {
    (
        format!("Remove \"{}\" from the server?", title_or_untitled(task)),
        format!(
            "Its history, files and Published copies are deleted from {server} for good, and every \
             Machine that has it, yours and those of anyone it was shared with, drops its own \
             copy the next time it syncs. A Machine that \
             hasn't synced since keeps its copy until it does. This can't be undone."
        ),
    )
}

/// Whether `task`'s row offers "Remove from the server": the daemon says
/// so only for a deleted Task this Account started, while signed in.
pub(crate) const fn offers_removal(task: &TaskStorage) -> bool {
    task.removable_from_server
}

/// A Task's title, or "Untitled Task" where it has none, for a question.
fn title_or_untitled(task: &TaskStorage) -> &str {
    task.title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or("Untitled Task")
}

/// What the line under a Task's title says: its Project, and when it was
/// deleted or last active, next to `now`.
pub(crate) fn task_facts(task: &TaskStorage, now: u64) -> Vec<String> {
    let when = task.deleted.map_or_else(
        || format!("Active {}", relative(task.last_activity, now)),
        |deleted| format!("Deleted {}", relative(deleted, now)),
    );
    task.project_name
        .clone()
        .into_iter()
        .chain([when])
        .collect()
}

/// One kind of file in the totals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Share {
    pub(crate) label: &'static str,
    pub(crate) bytes: u64,
}

/// Each kind of file in `totals`, in the order the pane shows them.
pub(crate) const fn shares(totals: &StorageTotals) -> [Share; 8] {
    [
        Share {
            label: "Scratch",
            bytes: totals.scratch,
        },
        Share {
            label: "Attachments",
            bytes: totals.attachments,
        },
        Share {
            label: "Outputs outside Scratch",
            bytes: totals.outputs_elsewhere,
        },
        Share {
            label: "Claude Code sessions",
            bytes: totals.claude_sessions,
        },
        Share {
            label: "Codex sessions",
            bytes: totals.codex_sessions,
        },
        Share {
            label: "Pi sessions",
            bytes: totals.pi_sessions,
        },
        Share {
            label: "Speech models",
            bytes: totals.speech_models,
        },
        Share {
            label: "Database",
            bytes: totals.database,
        },
    ]
}

/// The part of `whole` that `bytes` is, from 0 to 1.
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "a bar's width needs no more than a float's precision"
)]
pub(crate) fn fraction(bytes: u64, whole: u64) -> f32 {
    if whole == 0 {
        return 0.;
    }
    (bytes as f64 / whole as f64).clamp(0., 1.) as f32
}

/// What `item` is, in a word or two.
pub(crate) const fn kind_label(item: &StorageItem) -> &'static str {
    match item.kind {
        StorageItemKind::Scratch { .. } => "Scratch",
        StorageItemKind::Output {
            change: OutputChange::Created,
            ..
        } => "Created",
        StorageItemKind::Output {
            change: OutputChange::Changed,
            ..
        } => "Changed",
        StorageItemKind::WorkFolder => "Work folder",
        StorageItemKind::ClaudeCode => "Claude Code",
        StorageItemKind::Codex => "Codex",
        StorageItemKind::Pi => "Pi",
        StorageItemKind::SpeechModel => "Speech model",
    }
}

/// What the line under an item's path says: its size, the attachments a
/// Scratch holds, and whether it's in the Scratch, as a work folder always
/// is; or that it's gone.
pub(crate) fn item_facts(item: &StorageItem) -> String {
    if !item.exists {
        return "Missing".to_owned();
    }
    let extra = match item.kind {
        StorageItemKind::Scratch { attachments } if attachments > 0 => {
            Some(format!("{} in attachments", size(attachments)))
        }
        StorageItemKind::Output {
            in_scratch: true, ..
        }
        | StorageItemKind::WorkFolder => Some("In its Scratch".to_owned()),
        _ => None,
    };
    std::iter::once(size(item.size))
        .chain(extra)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What an item's Move to trash button is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TrashButton {
    /// It moves the item to the trash, after asking.
    Offered,
    /// It is shown disabled, with why.
    Unavailable(&'static str),
}

/// `item`'s Move to trash button, or `None` for an item that is gone,
/// which gets none.
pub(crate) const fn trash_button(item: &StorageItem) -> Option<TrashButton> {
    if !item.exists {
        return None;
    }
    if item.removable {
        return Some(TrashButton::Offered);
    }
    Some(TrashButton::Unavailable(match item.kind {
        StorageItemKind::Output { .. } => OUTSIDE,
        StorageItemKind::Scratch { .. }
        | StorageItemKind::WorkFolder
        | StorageItemKind::ClaudeCode
        | StorageItemKind::Codex
        | StorageItemKind::Pi
        | StorageItemKind::SpeechModel => IN_USE,
    }))
}

/// Files a bulk action moves to the trash, and the space they take.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Batch {
    pub(crate) paths: Vec<PathBuf>,
    pub(crate) size: u64,
}

impl Batch {
    /// `items`' paths and their sizes added up.
    pub(crate) fn of(items: &[&StorageItem]) -> Self {
        Self {
            paths: items.iter().map(|item| item.path.clone()).collect(),
            size: items
                .iter()
                .fold(0, |total, item| total.saturating_add(item.size)),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    /// "3 items, 2.1 MB".
    pub(crate) fn summary(&self) -> String {
        format!("{}, {}", items(self.paths.len()), size(self.size))
    }
}

/// "1 item", "3 items".
pub(crate) fn items(count: usize) -> String {
    if count == 1 {
        "1 item".to_owned()
    } else {
        format!("{count} items")
    }
}

/// What moving files to the trash says it did, or `None` when nothing went.
pub(crate) fn trashed_message(outcome: &TrashOutcome) -> Option<String> {
    (!outcome.trashed.is_empty()).then(|| {
        format!(
            "Moved {} ({}) to the trash.",
            items(outcome.trashed.len()),
            size(outcome.freed)
        )
    })
}

#[cfg(test)]
mod tests;
