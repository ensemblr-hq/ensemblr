//! What the history knows about the files on disk: every Task, live and
//! deleted, with its Outputs, and every Project, deleted ones included.
//! Read from the store in one go, before anything on disk is looked at.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use concierge_core::{Output, Project, ProjectId, Task, TaskId};
use concierge_store::{Reader, StoreError};

use crate::sync::files;

/// A Task the history knows.
#[derive(Debug, Clone)]
pub(crate) struct Known {
    /// The Task as it is, or was when it was deleted.
    pub(crate) task: Task,
    /// Its title, once it had one.
    pub(crate) title: Option<String>,
    /// When it started, in milliseconds since the Unix epoch.
    pub(crate) created: u64,
    /// When anything last happened in it, in milliseconds since the Unix
    /// epoch.
    pub(crate) last_activity: u64,
    /// When it was deleted, in milliseconds since the Unix epoch.
    pub(crate) deleted: Option<u64>,
    /// The files it created or changed.
    pub(crate) outputs: Vec<Output>,
}

/// Everything the history knows that Storage measures.
#[derive(Debug, Clone, Default)]
pub(crate) struct Inventory {
    /// Every Task, live ones first and each kind in the order the store
    /// lists it.
    pub(crate) tasks: Vec<Known>,
    /// Every Project, deleted ones included: a Task may have left its
    /// transcript in one's entry under `~/.claude/projects`.
    pub(crate) projects: Vec<Project>,
    /// The Tasks the warm spare holds a Scratch for, which no Chat has
    /// recorded yet (ADR 0023). Their Scratch is no orphan.
    pub(crate) reserved: Vec<TaskId>,
    /// Codex's home directory, where the rollouts of its Tasks are.
    pub(crate) codex_home: PathBuf,
    /// Pi's home directory, where the sessions of its Tasks are.
    pub(crate) pi_home: PathBuf,
    /// Codex's rollouts by thread id, found by walking its `sessions` tree
    /// once, when the first Codex Task asks.
    codex_rollouts: OnceLock<HashMap<String, PathBuf>>,
}

impl Inventory {
    /// Reads every Task and Project from `reader`, and the Outputs of the
    /// Tasks `only` names, or of all when it names none.
    ///
    /// # Errors
    ///
    /// When the store can't be read.
    pub(crate) fn read(reader: &Reader, only: Option<TaskId>) -> Result<Self, StoreError> {
        let wanted = |task: TaskId| only.is_none_or(|only| only == task);
        let mut tasks = Vec::new();
        let mut live = HashSet::new();
        for summary in reader.tasks()? {
            live.insert(summary.task.id());
            if !wanted(summary.task.id()) {
                continue;
            }
            tasks.push(Known {
                outputs: reader.outputs(summary.task.id())?,
                title: summary.title.map(|title| title.to_string()),
                created: summary.created.wall_millis(),
                last_activity: summary.last_activity.wall_millis(),
                deleted: None,
                task: summary.task,
            });
        }
        for deleted in reader.deleted_tasks()? {
            // A Task recorded again after it was deleted is live.
            if live.contains(&deleted.task.id()) || !wanted(deleted.task.id()) {
                continue;
            }
            tasks.push(Known {
                outputs: reader.outputs(deleted.task.id())?,
                title: deleted.title.map(|title| title.to_string()),
                created: deleted.created.wall_millis(),
                last_activity: deleted.last_activity.wall_millis(),
                deleted: Some(deleted.deleted.wall_millis()),
                task: deleted.task,
            });
        }
        Ok(Self {
            tasks,
            projects: reader.every_project()?,
            reserved: Vec::new(),
            codex_home: PathBuf::new(),
            pi_home: PathBuf::new(),
            codex_rollouts: OnceLock::new(),
        })
    }

    /// The rollout of Codex thread `thread` under `codex_home`, if there is
    /// one.
    pub(crate) fn codex_rollout(&self, thread: &str) -> Option<&Path> {
        self.codex_rollouts
            .get_or_init(|| rollouts_in(&files::codex_sessions(&self.codex_home)))
            .get(thread)
            .map(PathBuf::as_path)
    }

    /// The Project `id`, deleted or not.
    pub(crate) fn project(&self, id: ProjectId) -> Option<&Project> {
        self.projects.iter().find(|project| project.id() == id)
    }

    /// The Task `id`, live or deleted.
    pub(crate) fn task(&self, id: TaskId) -> Option<&Known> {
        self.tasks.iter().find(|known| known.task.id() == id)
    }

    /// Whether `id` is a Task the history knows, or the warm spare's.
    pub(crate) fn owns(&self, id: TaskId) -> bool {
        self.reserved.contains(&id) || self.task(id).is_some()
    }
}

/// The directories directly in `parent`. Links aren't looked through.
fn subdirectories(parent: &Path) -> Vec<PathBuf> {
    fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

/// Every rollout in `sessions/<year>/<month>/<day>`, by the thread id its
/// name ends with: `rollout-<time>-<thread>.jsonl`, the thread a 36-character
/// UUID. The first of a thread's files wins.
fn rollouts_in(sessions: &Path) -> HashMap<String, PathBuf> {
    let mut found = HashMap::new();
    let days = subdirectories(sessions)
        .iter()
        .flat_map(|year| subdirectories(year))
        .flat_map(|month| subdirectories(&month))
        .collect::<Vec<_>>();
    for day in days {
        for entry in fs::read_dir(day).into_iter().flatten().flatten() {
            if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let thread = name
                .strip_prefix("rollout-")
                .and_then(|name| name.strip_suffix(".jsonl"))
                .and_then(|stem| stem.get(stem.len().checked_sub(37)?..))
                .and_then(|tail| tail.strip_prefix('-'));
            if let Some(thread) = thread {
                found
                    .entry(thread.to_owned())
                    .or_insert_with(|| entry.path());
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07";
    const TWO: &str = "0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c08";

    #[test]
    fn a_codex_rollout_is_found_by_its_thread_and_an_unknown_thread_by_none() {
        let home = tempfile::tempdir().unwrap();
        let day = files::codex_sessions(home.path()).join("2026/11/20");
        fs::create_dir_all(&day).unwrap();
        let first = day.join(format!("rollout-2026-11-20T01-02-03-{ONE}.jsonl"));
        let second = day.join(format!("rollout-2026-11-20T04-05-06-{TWO}.jsonl"));
        fs::write(&first, "").unwrap();
        fs::write(&second, "").unwrap();
        fs::write(day.join(format!("notes-{ONE}.jsonl")), "").unwrap();
        let inventory = Inventory {
            codex_home: home.path().to_path_buf(),
            ..Inventory::default()
        };

        assert_eq!(inventory.codex_rollout(ONE), Some(first.as_path()));
        assert_eq!(inventory.codex_rollout(TWO), Some(second.as_path()));
        assert_eq!(
            inventory.codex_rollout("0198c3a5-6e0b-7c2a-9d41-000000000000"),
            None
        );
    }
}
