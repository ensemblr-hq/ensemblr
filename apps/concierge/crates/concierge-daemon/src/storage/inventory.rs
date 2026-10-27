//! What the history knows about the files on disk: every Task, live and
//! deleted, with its Outputs, and every Project, deleted ones included.
//! Read from the store in one go, before anything on disk is looked at.

use std::collections::HashSet;
use std::path::PathBuf;

use concierge_core::{Output, Project, ProjectId, Task, TaskId};
use concierge_store::{Reader, StoreError};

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
        })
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
