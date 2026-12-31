//! What the daemon would say about this machine's storage, for Settings'
//! Storage section and the question before deleting a Task: live and
//! deleted Tasks with their files, an orphan, the speech model, and what a
//! cleanup did.

use std::path::PathBuf;

use concierge_client::{
    StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage, TrashOutcome,
    TrashRefusal,
};
use concierge_core::{OutputChange, TaskId};

use super::{project_id, task_id};
use crate::model::storage::deletion::Deletion;

const HOUR: u64 = 60 * 60 * 1000;
const DAY: u64 = 24 * HOUR;

const DATA: &str = "/home/me/.local/share/concierge";
const CLAUDE: &str = "/home/me/.claude/projects";

fn item(path: String, kind: StorageItemKind, size: u64, removable: bool) -> StorageItem {
    StorageItem {
        directory: matches!(
            kind,
            StorageItemKind::Scratch { .. }
                | StorageItemKind::WorkFolder
                | StorageItemKind::SpeechModel
        ),
        path: PathBuf::from(path),
        kind,
        exists: true,
        size,
        removable,
        cleanup: false,
    }
}

fn scratch(task: TaskId, size: u64, attachments: u64, live: bool) -> StorageItem {
    StorageItem {
        cleanup: !live,
        ..item(
            format!("{DATA}/scratch/{task}"),
            StorageItemKind::Scratch { attachments },
            size,
            !live,
        )
    }
}

/// The work folder in `task`'s Scratch, which the Scratch's size counts.
fn work_folder(task: TaskId, size: u64) -> StorageItem {
    item(
        format!("{DATA}/scratch/{task}/.work"),
        StorageItemKind::WorkFolder,
        size,
        true,
    )
}

fn session(task: TaskId, size: u64, live: bool) -> StorageItem {
    StorageItem {
        cleanup: !live,
        ..item(
            format!("{CLAUDE}/-home-me--local-share-concierge-scratch-{task}/{task}.jsonl"),
            StorageItemKind::ClaudeCode,
            size,
            !live,
        )
    }
}

/// The state directory of `task`'s Muse Code session, `size` bytes, which the
/// Task still uses.
fn muse_session(task: TaskId, size: u64) -> StorageItem {
    item(
        format!("{DATA}/muse/{task}"),
        StorageItemKind::Muse,
        size,
        false,
    )
}

fn output(path: &str, change: OutputChange, size: u64) -> StorageItem {
    let kind = StorageItemKind::Output {
        change,
        in_scratch: false,
    };
    item(path.to_owned(), kind, size, true)
}

fn task(
    n: u8,
    title: Option<&str>,
    project: Option<(u8, &str)>,
    items: Vec<StorageItem>,
) -> TaskStorage {
    TaskStorage {
        id: task_id(n),
        title: title.map(str::to_owned),
        project: project.map(|(n, _)| project_id(n)),
        project_name: project.map(|(_, name)| name.to_owned()),
        created: 0,
        last_activity: 0,
        deleted: None,
        size: task_size(&items),
        items,
        removable_from_server: false,
    }
}

/// A Task's size from its items: those that exist, but not its work
/// folder, which the Scratch's size already counts.
fn task_size(items: &[StorageItem]) -> u64 {
    items
        .iter()
        .filter(|item| item.exists && item.kind != StorageItemKind::WorkFolder)
        .map(|item| item.size)
        .sum()
}

/// The Tasks, most recently active first, as the daemon sends them.
fn tasks(now: u64) -> Vec<TaskStorage> {
    let lisbon = task(
        1,
        Some("Plan the Lisbon trip"),
        Some((1, "Travel")),
        vec![
            scratch(task_id(1), 3_400_000, 2_900_000, true),
            work_folder(task_id(1), 410_000),
            output(
                "/home/me/Documents/Travel/lisbon-itinerary.md",
                OutputChange::Created,
                6_200,
            ),
            output(
                "/home/me/Documents/Travel/budget.ods",
                OutputChange::Changed,
                18_400,
            ),
            session(task_id(1), 412_000, true),
        ],
    );
    let mut gone = output(
        "/home/me/Downloads/receipts-2025.csv",
        OutputChange::Created,
        0,
    );
    gone.exists = false;
    let receipts = task(
        2,
        Some("Sort the 2025 receipts"),
        None,
        vec![
            scratch(task_id(2), 12_800_000, 11_000_000, false),
            work_folder(task_id(2), 1_300_000),
            output(
                "/home/me/Documents/Taxes/receipts-summary.pdf",
                OutputChange::Created,
                240_000,
            ),
            gone,
            session(task_id(2), 1_900_000, false),
        ],
    );
    let untitled = task(
        3,
        None,
        None,
        vec![
            scratch(task_id(3), 0, 0, false),
            session(task_id(3), 96_000, false),
        ],
    );
    let notes = task(
        4,
        Some("Tidy the meeting notes"),
        Some((2, "Work")),
        vec![
            scratch(task_id(4), 210_000, 0, true),
            output(
                "/home/me/Notes/2026-10-09 standup.md",
                OutputChange::Changed,
                3_100,
            ),
            muse_session(task_id(4), 88_000),
        ],
    );
    vec![
        TaskStorage {
            last_activity: now - 2 * HOUR,
            ..lisbon
        },
        TaskStorage {
            last_activity: now - 9 * DAY,
            deleted: Some(now - 2 * DAY),
            ..receipts
        },
        TaskStorage {
            last_activity: now - 6 * DAY,
            deleted: Some(now - 5 * DAY),
            ..untitled
        },
        TaskStorage {
            last_activity: now - 3 * DAY,
            ..notes
        },
    ]
}

/// A report with live and deleted Tasks, an orphan and the speech model.
pub(super) fn report(now: u64) -> StorageReport {
    let orphan = item(
        format!(
            "{CLAUDE}/-home-me--local-share-concierge-scratch-01a12724-507a-735d-8673-a1c0667535cd"
        ),
        StorageItemKind::ClaudeCode,
        848_000,
        true,
    );
    let speech = item(
        format!("{DATA}/models"),
        StorageItemKind::SpeechModel,
        606_000_000,
        true,
    );
    StorageReport {
        totals: StorageTotals {
            scratch: 2_510_000,
            attachments: 13_900_000,
            outputs_elsewhere: 267_700,
            claude_sessions: 3_344_000,
            codex_sessions: 0,
            pi_sessions: 0,
            speech_models: 606_000_000,
            database: 18_350_080,
            muse_sessions: 88_000,
        },
        tasks: tasks(now),
        hidden_deleted_tasks: 41,
        orphans: vec![orphan],
        speech_model: Some(speech),
        sync_server: None,
    }
}

/// A report from a fresh install: no Tasks yet, only the database.
pub(super) fn empty_report() -> StorageReport {
    StorageReport {
        totals: StorageTotals {
            database: 98_304,
            ..StorageTotals::default()
        },
        tasks: Vec::new(),
        hidden_deleted_tasks: 0,
        orphans: Vec::new(),
        speech_model: None,
        sync_server: None,
    }
}

/// What "Clean up deleted Tasks" did, one path refused, with the report
/// measured afterwards.
pub(super) fn cleanup_outcome(now: u64) -> TrashOutcome {
    let before = report(now);
    let refused = session(task_id(3), 0, false).path;
    let trashed: Vec<PathBuf> = before
        .deleted_task_cleanup()
        .iter()
        .map(|item| item.path.clone())
        .filter(|path| *path != refused)
        .collect();
    // A deleted Task with nothing left leaves the list, as the daemon does.
    let (tasks, emptied): (Vec<TaskStorage>, Vec<TaskStorage>) = before
        .tasks
        .iter()
        .map(|task| {
            let items: Vec<StorageItem> = task
                .items
                .iter()
                // A trashed Scratch takes its work folder, inside it, along.
                .filter(|item| !trashed.iter().any(|path| item.path.starts_with(path)))
                .cloned()
                .collect();
            TaskStorage {
                size: task_size(&items),
                items,
                ..task.clone()
            }
        })
        .partition(|task| task.deleted.is_none() || task.items.iter().any(|item| item.exists));
    let report = StorageReport {
        totals: StorageTotals {
            scratch: 710_000,
            attachments: 2_900_000,
            claude_sessions: 1_444_000,
            ..before.totals
        },
        tasks,
        hidden_deleted_tasks: before.hidden_deleted_tasks
            + u64::try_from(emptied.len()).unwrap_or_default(),
        ..before
    };
    TrashOutcome {
        trashed,
        freed: 14_700_000,
        refused: vec![TrashRefusal {
            path: refused,
            reason: "It's a symlink now, so Concierge leaves it where it is.".to_owned(),
        }],
        report,
    }
}

/// What goes with the Lisbon Task when it is deleted.
pub(super) fn lisbon_deletion() -> Deletion {
    let now = crate::state::now_ms();
    tasks(now).first().map(Deletion::of).unwrap_or_default()
}
