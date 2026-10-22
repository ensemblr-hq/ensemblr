//! What Concierge and its Tasks keep on disk, as Settings' Storage section
//! and `concierge storage` show it, and what the daemon moves to the trash
//! when the user asks (ADR 0051).

use std::path::PathBuf;

use concierge_core::{OutputChange, ProjectId, TaskId};
use serde::{Deserialize, Serialize};

use crate::wire;

/// Everything Concierge keeps on disk, measured when it was asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageReport {
    /// The space each kind of file takes, every path counted once.
    pub totals: StorageTotals,
    /// Every live Task, and every deleted Task that still has something on
    /// disk, the most recently active first. A deleted Task none of whose
    /// items is still there is left out and counted in
    /// [`hidden_deleted_tasks`](Self::hidden_deleted_tasks); the history
    /// keeps its record.
    pub tasks: Vec<TaskStorage>,
    /// How many deleted Tasks [`tasks`](Self::tasks) leaves out because
    /// nothing they made is left on disk.
    #[serde(default)]
    pub hidden_deleted_tasks: u64,
    /// What belongs to no Task the history knows: Scratch folders, and
    /// Claude Code's files under `~/.claude/projects`.
    #[serde(default)]
    pub orphans: Vec<StorageItem>,
    /// The speech model dictation downloaded, or `None` when there is none.
    #[serde(default)]
    pub speech_model: Option<StorageItem>,
    /// The address of the first Sync server this Machine is signed in to,
    /// or `None` when it is signed in to none. While it is signed in, a
    /// deleted Task of an Account offers
    /// "Remove from the server" ([`Request::RemoveFromServer`](crate::Request::RemoveFromServer)).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_server: Option<String>,
}

impl StorageReport {
    /// What "Clean up deleted Tasks" moves to the trash: the Scratch and
    /// Claude Code files of every deleted Task that are still there. Files
    /// in Folders or the home directory are never part of it.
    #[must_use]
    pub fn deleted_task_cleanup(&self) -> Vec<&StorageItem> {
        self.tasks
            .iter()
            .flat_map(|task| &task.items)
            .filter(|item| item.cleanup && item.exists)
            .collect()
    }

    /// The orphans that are still there and can be moved to the trash.
    #[must_use]
    pub fn removable_orphans(&self) -> Vec<&StorageItem> {
        self.orphans
            .iter()
            .filter(|item| item.exists && item.removable)
            .collect()
    }

    /// The line under the list of Tasks that says how many deleted Tasks
    /// it leaves out, or `None` when it leaves out none (ADR 0085).
    #[must_use]
    pub fn hidden_line(&self) -> Option<String> {
        match self.hidden_deleted_tasks {
            0 => None,
            1 => Some("1 deleted Task with nothing left on disk is hidden.".to_owned()),
            count => Some(format!(
                "{count} deleted Tasks with nothing left on disk are hidden."
            )),
        }
    }
}

/// The space each kind of file takes, in bytes. A file two Tasks both
/// changed counts once, and the kinds don't overlap, so they add up to
/// everything Concierge keeps.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageTotals {
    /// Every Scratch folder, orphans included, without its attachments.
    pub scratch: u64,
    /// The files attached to messages, kept in each Scratch.
    pub attachments: u64,
    /// The Outputs outside any Scratch that are still there: files Tasks
    /// made or changed in Folders, Project directories and the home
    /// directory.
    pub outputs_elsewhere: u64,
    /// Claude Code's session files for Tasks, orphans included.
    pub claude_sessions: u64,
    /// Codex's files for Tasks: each one's rollout and its state
    /// directory.
    #[serde(default)]
    pub codex_sessions: u64,
    /// Pi's session files for Tasks: each one's session directory.
    #[serde(default)]
    pub pi_sessions: u64,
    /// The speech models dictation downloaded.
    pub speech_models: u64,
    /// The history database with its journals.
    pub database: u64,
}

impl StorageTotals {
    /// Everything added up.
    #[must_use]
    pub const fn sum(&self) -> u64 {
        self.scratch
            .saturating_add(self.attachments)
            .saturating_add(self.outputs_elsewhere)
            .saturating_add(self.claude_sessions)
            .saturating_add(self.codex_sessions)
            .saturating_add(self.pi_sessions)
            .saturating_add(self.speech_models)
            .saturating_add(self.database)
    }
}

/// One Task and the files it keeps on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskStorage {
    /// The Task.
    #[serde(with = "wire::id")]
    pub id: TaskId,
    /// Its title, once it had one.
    pub title: Option<String>,
    /// The Project it is in, or was in when it was deleted.
    #[serde(default, with = "wire::optional_id")]
    pub project: Option<ProjectId>,
    /// That Project's name, deleted Projects' included.
    #[serde(default)]
    pub project_name: Option<String>,
    /// When it started, in milliseconds since the Unix epoch.
    pub created: u64,
    /// When anything last happened in it, in milliseconds since the Unix
    /// epoch.
    pub last_activity: u64,
    /// When it was deleted, in milliseconds since the Unix epoch, or `None`
    /// for a live Task.
    #[serde(default)]
    pub deleted: Option<u64>,
    /// The bytes its items that are still there take.
    pub size: u64,
    /// Its Scratch, its work folder, its Outputs and its Claude Code files:
    /// the Scratch first, then its work folder, then the Outputs by path,
    /// then Claude Code's files. Work files in the Scratch aren't listed
    /// one by one; the Scratch's size counts them.
    pub items: Vec<StorageItem>,
    /// Whether Storage offers "Remove from the server" for it
    /// ([`Request::RemoveFromServer`](crate::Request::RemoveFromServer)): it
    /// is deleted, this Machine is signed in to a Sync server, and this
    /// Account started it, since only the Account that started a Task may
    /// remove it (ADR 0095).
    #[serde(default)]
    pub removable_from_server: bool,
}

/// A file or folder Concierge knows a Task, or no Task, left on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "four independent facts about one path, each its own field on the wire"
)]
pub struct StorageItem {
    /// Where it is.
    pub path: PathBuf,
    /// What it is.
    pub kind: StorageItemKind,
    /// Whether it is still there. An Output stays listed after it is gone.
    pub exists: bool,
    /// Whether it is a folder.
    #[serde(default)]
    pub directory: bool,
    /// The bytes it takes, everything inside a folder included; 0 when it
    /// is gone.
    pub size: u64,
    /// Whether the daemon moves it to the trash when asked. A live Task's
    /// Scratch and Claude Code files aren't: the Task still needs them.
    #[serde(default)]
    pub removable: bool,
    /// Whether "Clean up deleted Tasks" takes it: a deleted Task's Scratch
    /// or Claude Code file.
    #[serde(default)]
    pub cleanup: bool,
}

/// What a [`StorageItem`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StorageItemKind {
    /// A Task's Scratch (ADR 0006), everything in it included.
    Scratch {
        /// The bytes its attachments take, part of the Scratch's size.
        #[serde(default)]
        attachments: u64,
    },
    /// A file the Task created or changed (ADR 0014).
    Output {
        /// Whether the Task made the file or changed one that was there.
        #[serde(with = "wire::output_change")]
        change: OutputChange,
        /// Whether it is in the Task's Scratch, so the Scratch's size
        /// already counts it.
        #[serde(default)]
        in_scratch: bool,
    },
    /// The work folder in a Task's Scratch, `.work`, where Claude keeps the
    /// files only it needs. The Scratch's size already counts it, and it
    /// goes to the trash with the Scratch.
    WorkFolder,
    /// Claude Code's files under `~/.claude/projects`: a session's
    /// transcript, the folder beside it, or the whole entry of a Scratch,
    /// which no other Task shares.
    ClaudeCode,
    /// A Codex Task's files (ADR 0087): its rollout under Codex's
    /// `sessions` directory, and the state directory of its own databases
    /// and logs.
    Codex,
    /// A Pi Task's session directory under Pi's `sessions` (ADR 0089),
    /// which holds its session file.
    Pi,
    /// The folder of speech models dictation downloaded (ADR 0027). It
    /// downloads one again the next time it is used.
    SpeechModel,
}

/// What moving files to the trash did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashOutcome {
    /// What went to the trash.
    pub trashed: Vec<PathBuf>,
    /// The bytes those took.
    pub freed: u64,
    /// What stayed, and why.
    #[serde(default)]
    pub refused: Vec<TrashRefusal>,
    /// Everything Concierge keeps on disk, measured again afterwards.
    pub report: StorageReport,
}

/// A path the daemon didn't move to the trash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrashRefusal {
    /// The path asked for.
    pub path: PathBuf,
    /// Why it stayed, in words a person can act on.
    pub reason: String,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use concierge_core::{OutputChange, TaskId};
    use serde_json::json;

    use super::{StorageItem, StorageItemKind, StorageReport, StorageTotals, TaskStorage};

    fn item(path: &str, kind: StorageItemKind, cleanup: bool, exists: bool) -> StorageItem {
        StorageItem {
            path: PathBuf::from(path),
            kind,
            exists,
            directory: false,
            size: 10,
            removable: true,
            cleanup,
        }
    }

    #[test]
    fn an_item_kind_is_tagged_by_its_type() {
        let output = StorageItemKind::Output {
            change: OutputChange::Created,
            in_scratch: false,
        };

        assert_eq!(
            serde_json::to_value(output).unwrap(),
            json!({"type": "output", "change": "created", "in_scratch": false})
        );
        assert_eq!(
            serde_json::from_value::<StorageItemKind>(json!({"type": "scratch"})).unwrap(),
            StorageItemKind::Scratch { attachments: 0 }
        );
    }

    #[test]
    fn a_codex_item_is_tagged_codex_and_a_total_without_codex_reads_as_zero() {
        assert_eq!(
            serde_json::to_value(StorageItemKind::Codex).unwrap(),
            json!({"type": "codex"})
        );
        let totals: StorageTotals = serde_json::from_value(json!({
            "scratch": 0, "attachments": 0, "outputs_elsewhere": 0,
            "claude_sessions": 0, "speech_models": 0, "database": 0,
        }))
        .unwrap();
        assert_eq!(totals.codex_sessions, 0);
    }

    #[test]
    fn a_pi_item_is_tagged_pi_and_a_total_without_pi_reads_as_zero() {
        assert_eq!(
            serde_json::to_value(StorageItemKind::Pi).unwrap(),
            json!({"type": "pi"})
        );
        let totals: StorageTotals = serde_json::from_value(json!({
            "scratch": 0, "attachments": 0, "outputs_elsewhere": 0,
            "claude_sessions": 0, "speech_models": 0, "database": 0,
        }))
        .unwrap();
        assert_eq!(totals.pi_sessions, 0);
    }

    #[test]
    fn the_totals_add_up_every_kind() {
        let totals = StorageTotals {
            scratch: 1,
            attachments: 2,
            outputs_elsewhere: 4,
            claude_sessions: 8,
            codex_sessions: 64,
            pi_sessions: 128,
            speech_models: 16,
            database: 32,
        };

        assert_eq!(totals.sum(), 255);
    }

    #[test]
    fn cleaning_up_deleted_tasks_takes_only_what_is_marked_and_still_there() {
        let report = StorageReport {
            totals: StorageTotals::default(),
            tasks: vec![TaskStorage {
                id: "00000000-0000-0000-0000-000000000001"
                    .parse::<TaskId>()
                    .unwrap(),
                title: None,
                project: None,
                project_name: None,
                created: 0,
                last_activity: 0,
                deleted: Some(5),
                size: 20,
                items: vec![
                    item(
                        "/s",
                        StorageItemKind::Scratch { attachments: 0 },
                        true,
                        true,
                    ),
                    item("/gone", StorageItemKind::ClaudeCode, true, false),
                    item(
                        "/home/notes.md",
                        StorageItemKind::Output {
                            change: OutputChange::Created,
                            in_scratch: false,
                        },
                        false,
                        true,
                    ),
                ],
                removable_from_server: false,
            }],
            hidden_deleted_tasks: 0,
            orphans: vec![item("/o", StorageItemKind::ClaudeCode, false, true)],
            speech_model: None,
            sync_server: None,
        };

        let paths: Vec<_> = report
            .deleted_task_cleanup()
            .iter()
            .map(|item| item.path.clone())
            .collect();

        assert_eq!(paths, [PathBuf::from("/s")]);
        assert_eq!(report.removable_orphans().len(), 1);
    }

    #[test]
    fn the_hidden_line_counts_the_deleted_tasks_left_out_and_says_nothing_for_none() {
        let mut report: StorageReport = serde_json::from_value(json!({
            "totals": serde_json::to_value(StorageTotals::default()).unwrap(),
            "tasks": [],
        }))
        .unwrap();
        assert_eq!(report.hidden_deleted_tasks, 0);
        assert_eq!(report.hidden_line(), None);

        report.hidden_deleted_tasks = 1;
        assert_eq!(
            report.hidden_line().as_deref(),
            Some("1 deleted Task with nothing left on disk is hidden.")
        );

        report.hidden_deleted_tasks = 41;
        assert_eq!(
            report.hidden_line().as_deref(),
            Some("41 deleted Tasks with nothing left on disk are hidden.")
        );
    }
}
