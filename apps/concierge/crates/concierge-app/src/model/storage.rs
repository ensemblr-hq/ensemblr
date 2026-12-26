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
use ensemblr_lang::Msg;

use crate::model::automations::relative;
use crate::words::{msg, tr, tr_with};
use concierge_client::readable_size as size;

/// The line at the top of the pane.
pub(crate) const INTRO: Msg = msg("settings-m-storage-intro");

/// What "Clean up deleted Tasks" takes, and what it leaves.
pub(crate) const CLEANUP_LINE: Msg = msg("settings-m-storage-cleanup-line");

/// What the list of Tasks is.
pub(crate) const TASKS_LINE: Msg = msg("settings-m-storage-tasks-line");

/// What an orphan is.
pub(crate) const ORPHANS_LINE: Msg = msg("settings-m-storage-orphans-line");

/// What removing the speech model costs.
pub(crate) const SPEECH_MODEL_NOTE: Msg = msg("settings-m-storage-speech-model-note");

/// Why a live Task's Scratch or Claude Code files can't be removed.
pub(crate) const IN_USE: Msg = msg("settings-m-storage-in-use");

/// Why an Output that is there can't be removed.
pub(crate) const OUTSIDE: Msg = msg("settings-m-storage-outside");

/// What shows for a Task that has no title yet.
pub(crate) const UNTITLED: Msg = msg("settings-m-storage-untitled");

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

    /// What the control calls this choice.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => tr("settings-m-storage-shown-all"),
            Self::Live => tr("settings-m-storage-shown-live"),
            Self::Deleted => tr("settings-m-storage-shown-deleted"),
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

    /// What the control calls this order.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Size => tr("settings-m-storage-sort-size"),
            Self::Date => tr("settings-m-storage-sort-date"),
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
    let count = report.hidden_deleted_tasks;
    if listing.shown == Shown::Live || listing.project != ProjectFilter::Any || count == 0 {
        return None;
    }
    Some(tr_with(
        "settings-m-storage-hidden-tasks",
        &[("count", count.into())],
    ))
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
                    .unwrap_or_else(|| tr("settings-m-storage-unnamed-project").to_owned()),
            });
        }
    }
    choices.sort_by_cached_key(|choice| choice.name.to_lowercase());
    if tasks.iter().any(|task| task.project.is_none()) {
        choices.push(ProjectChoice {
            filter: ProjectFilter::NoProject,
            name: tr("settings-m-storage-no-project").to_owned(),
        });
    }
    choices
}

/// What the Project filter's button says for `filter`.
pub(crate) fn project_label(filter: ProjectFilter, choices: &[ProjectChoice]) -> String {
    choices
        .iter()
        .find(|choice| choice.filter == filter)
        .map_or_else(
            || tr("settings-m-storage-all-projects").to_owned(),
            |choice| choice.name.clone(),
        )
}

/// `task`'s title, or [`UNTITLED`].
pub(crate) fn title(task: &TaskStorage) -> &str {
    task.title
        .as_deref()
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| UNTITLED.get())
}

/// The question before a deleted Task goes from the Sync server for good
/// (ADR 0079): its title, and what follows.
pub(crate) fn remove_from_server_question(task: &TaskStorage, server: &str) -> (String, String) {
    (
        tr_with(
            "settings-m-storage-remove-title",
            &[("title", title_or_untitled(task).into())],
        ),
        tr_with(
            "settings-m-storage-remove-note",
            &[("server", server.into())],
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
        .unwrap_or_else(|| tr("settings-m-storage-untitled-task"))
}

/// What the line under a Task's title says: its Project, and when it was
/// deleted or last active, next to `now`.
pub(crate) fn task_facts(task: &TaskStorage, now: u64) -> Vec<String> {
    let when = task.deleted.map_or_else(
        || {
            tr_with(
                "settings-m-storage-active",
                &[("when", relative(task.last_activity, now).into())],
            )
        },
        |deleted| {
            tr_with(
                "settings-m-storage-deleted",
                &[("when", relative(deleted, now).into())],
            )
        },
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
pub(crate) fn shares(totals: &StorageTotals) -> [Share; 8] {
    [
        Share {
            label: tr("settings-m-storage-share-scratch"),
            bytes: totals.scratch,
        },
        Share {
            label: tr("settings-m-storage-share-attachments"),
            bytes: totals.attachments,
        },
        Share {
            label: tr("settings-m-storage-share-outputs-elsewhere"),
            bytes: totals.outputs_elsewhere,
        },
        Share {
            label: tr("settings-m-storage-share-claude-sessions"),
            bytes: totals.claude_sessions,
        },
        Share {
            label: tr("settings-m-storage-share-codex-sessions"),
            bytes: totals.codex_sessions,
        },
        Share {
            label: tr("settings-m-storage-share-pi-sessions"),
            bytes: totals.pi_sessions,
        },
        Share {
            label: tr("settings-m-storage-share-speech-models"),
            bytes: totals.speech_models,
        },
        Share {
            label: tr("settings-m-storage-share-database"),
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
pub(crate) fn kind_label(item: &StorageItem) -> &'static str {
    match item.kind {
        StorageItemKind::Scratch { .. } => tr("settings-m-storage-kind-scratch"),
        StorageItemKind::Output {
            change: OutputChange::Created,
            ..
        } => tr("settings-m-storage-kind-created"),
        StorageItemKind::Output {
            change: OutputChange::Changed,
            ..
        } => tr("settings-m-storage-kind-changed"),
        StorageItemKind::WorkFolder => tr("settings-m-storage-kind-work-folder"),
        StorageItemKind::ClaudeCode => "Claude Code",
        StorageItemKind::Codex => "Codex",
        StorageItemKind::Pi => "Pi",
        StorageItemKind::SpeechModel => tr("settings-m-storage-kind-speech-model"),
    }
}

/// What the line under an item's path says: its size, the attachments a
/// Scratch holds, and whether it's in the Scratch, as a work folder always
/// is; or that it's gone.
pub(crate) fn item_facts(item: &StorageItem) -> String {
    if !item.exists {
        return tr("settings-m-storage-missing").to_owned();
    }
    let extra = match item.kind {
        StorageItemKind::Scratch { attachments } if attachments > 0 => Some(tr_with(
            "settings-m-storage-in-attachments",
            &[("size", size(attachments).into())],
        )),
        StorageItemKind::Output {
            in_scratch: true, ..
        }
        | StorageItemKind::WorkFolder => Some(tr("settings-m-storage-in-scratch").to_owned()),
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
    Unavailable(Msg),
}

/// `item`'s Move to trash button, or `None` for an item that is gone,
/// which gets none.
pub(crate) fn trash_button(item: &StorageItem) -> Option<TrashButton> {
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
        tr_with(
            "settings-m-storage-batch-summary",
            &[
                ("count", self.paths.len().into()),
                ("size", size(self.size).into()),
            ],
        )
    }
}

/// "1 item", "3 items".
pub(crate) fn items(count: usize) -> String {
    tr_with("settings-m-storage-items", &[("count", count.into())])
}

/// What moving files to the trash says it did, or `None` when nothing went.
pub(crate) fn trashed_message(outcome: &TrashOutcome) -> Option<String> {
    (!outcome.trashed.is_empty()).then(|| {
        tr_with(
            "settings-m-storage-trashed",
            &[
                ("count", outcome.trashed.len().into()),
                ("size", size(outcome.freed).into()),
            ],
        )
    })
}

#[cfg(test)]
mod tests;
