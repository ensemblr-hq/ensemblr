//! What the Project screen shows, as plain data: its tabs, the Tasks and
//! Automations in the Project, its Outputs with the Task each came from,
//! the names of its Memory's files, and what the question before
//! detaching a Folder says. The view draws them.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};
use std::slice;

use concierge_client::{AutomationInfo, ProjectInfo, ProjectOutput, TaskInfo};
use concierge_core::{FolderMode, MEMORY_INDEX, ProjectId, TaskId, capitalised, detach_takes_away};

use crate::model::automations::{AutomationList, relative};
use crate::model::folders::reachable;
use crate::model::tasks::{self, TaskList};
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// A tab of the Project screen, in the order the bar shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum ProjectTab {
    /// Every Task in the Project.
    #[default]
    Tasks,
    /// Every Output of those Tasks.
    Outputs,
    /// The Folders every Task in it gets.
    Folders,
    /// The Automations that run in it.
    Automations,
    /// Its Instructions.
    Instructions,
    /// What its Tasks remember, whichever agent ran them.
    Memory,
    /// What its Tasks get of each Connector.
    Connectors,
    /// What its Tasks get of the Ensemblr Bridge, and the Ensemblr Projects
    /// they reach. Shown only where Ensemblr is installed.
    Ensemblr,
}

impl ProjectTab {
    /// Every tab, in the bar's order. Ctrl+1 opens the first.
    pub(crate) const ALL: [Self; 8] = [
        Self::Tasks,
        Self::Outputs,
        Self::Folders,
        Self::Automations,
        Self::Instructions,
        Self::Memory,
        Self::Connectors,
        Self::Ensemblr,
    ];

    /// What the bar calls it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Tasks => tr("projects-tab-tasks"),
            Self::Outputs => tr("projects-tab-outputs"),
            Self::Folders => tr("projects-tab-folders"),
            Self::Automations => tr("projects-tab-automations"),
            Self::Instructions => tr("projects-tab-instructions"),
            Self::Memory => tr("projects-tab-memory"),
            Self::Connectors => tr("projects-tab-connectors"),
            Self::Ensemblr => tr("projects-tab-ensemblr"),
        }
    }
}

/// The Tasks in `project`, the most recently active first. Archived ones
/// only when `archived`.
pub(crate) fn project_tasks(
    tasks: &TaskList,
    project: ProjectId,
    archived: bool,
) -> Vec<&TaskInfo> {
    let mut shown: Vec<&TaskInfo> = tasks
        .all()
        .filter(|task| task.project == Some(project) && (archived || !task.archived))
        .collect();
    shown.sort_by_key(|task| Reverse(task.last_activity));
    shown
}

/// How many of `project`'s Tasks are archived.
pub(crate) fn archived_count(tasks: &TaskList, project: ProjectId) -> usize {
    tasks
        .all()
        .filter(|task| task.project == Some(project) && task.archived)
        .count()
}

/// The Automations that run in `project`, in the sidebar's order.
pub(crate) fn project_automations(
    automations: &AutomationList,
    project: ProjectId,
) -> Vec<&AutomationInfo> {
    automations
        .iter()
        .filter(|info| info.spec.project == Some(project))
        .collect()
}

/// The line under the Project's name: how many Folders, Tasks and
/// Automations it has. Archived Tasks don't count.
pub(crate) fn summary(folders: usize, tasks: usize, automations: usize) -> String {
    tr_with(
        "projects-summary",
        &[
            ("folders", folders.into()),
            ("tasks", tasks.into()),
            ("automations", automations.into()),
        ],
    )
}

/// One row of the Outputs tab.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputRow {
    /// Where the file is.
    pub(crate) path: std::path::PathBuf,
    /// The Task that made or changed it, when the app still knows it.
    pub(crate) task: Option<TaskId>,
    /// That Task's title.
    pub(crate) task_title: String,
    /// When the file last changed, in words, when the daemon could tell.
    pub(crate) changed: Option<String>,
    /// The Machine the file is only on, when this one doesn't have it: the
    /// row says so and opens nothing.
    pub(crate) elsewhere: Option<String>,
}

/// The rows of the Outputs tab, in the daemon's order, newest first. A
/// Task the app no longer knows, deleted meanwhile, shows by its title
/// as a Task without one.
pub(crate) fn output_rows(outputs: &[ProjectOutput], tasks: &TaskList, now: u64) -> Vec<OutputRow> {
    outputs
        .iter()
        .map(|output| {
            let task = tasks.get(output.task);
            OutputRow {
                path: output.path.clone(),
                task: task.map(|task| task.id),
                task_title: task.map_or(tasks::UNTITLED.get(), tasks::title).to_owned(),
                changed: output.modified.map(|modified| relative(modified, now)),
                elsewhere: output.elsewhere.clone(),
            }
        })
        .collect()
}

/// What the Memory section says when nothing is remembered yet.
pub(crate) const MEMORY_EMPTY: Msg = msg("projects-memory-empty");

/// What the Memory section says under its title.
pub(crate) const MEMORY_LINE: Msg = msg("projects-memory-line");

/// Whether the file at `path` is the index of the Memory, which the agents
/// keep: the screen offers no Delete for it.
pub(crate) fn is_memory_index(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == MEMORY_INDEX)
}

/// The question before deleting the Memory file `name`: its title and what
/// it takes with it.
pub(crate) fn deleting_memory(name: &str) -> (String, String) {
    (
        tr_with("projects-memory-delete-question", &[("name", name.into())]),
        tr("projects-memory-delete-note").to_owned(),
    )
}

/// What the Memory section calls the file at `path`: the index by that
/// name, the rest by their name without `.md`, `_` and `-` as spaces, and
/// a capital first letter.
pub(crate) fn memory_name(path: &Path) -> String {
    let file = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if file == MEMORY_INDEX {
        return tr("projects-memory-index").to_owned();
    }
    let words = file
        .strip_suffix(".md")
        .unwrap_or(&file)
        .replace(['_', '-'], " ");
    capitalised(&words)
}

/// What the question before detaching a Folder from a Project says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Detaching {
    /// The question.
    pub(crate) title: String,
    /// What happens to the Project's Tasks and to the files.
    pub(crate) description: String,
}

/// Whether detaching `folder` from `project` takes anything from `task`, by
/// the rule the daemon stops a turn on ([`detach_takes_away`]), judged where
/// this Machine has the Folders now ([`reachable`]). A Folder it doesn't have
/// here takes nothing and holds nothing.
fn loses(task: &TaskInfo, project: &ProjectInfo, folder: &Path) -> bool {
    let places = [project.places.as_slice(), &task.places].concat();
    let here = |held: &PathBuf| reachable(slice::from_ref(held), &places).pop();
    let Some(taken) = here(&folder.to_path_buf()) else {
        return false;
    };
    let mode = |held: &Path| {
        let mut marks = task.read_only.iter().chain(&project.read_only);
        FolderMode::read_only_if(marks.any(|mark| mark.as_path() == held))
    };
    let shared = project.folders.iter().filter(|held| *held != folder);
    let left = task
        .folders
        .iter()
        .chain(shared)
        .filter_map(|held| Some((here(held)?, mode(held))))
        .collect::<Vec<_>>();
    let left = left.iter().map(|(here, mode)| (here.as_path(), *mode));
    detach_takes_away(&taken, mode(folder), task.access, left)
}

/// The question before detaching `folder` from `project`, whose Tasks are
/// `in_project`: how many of them lose the Folder, and how many of those are
/// on a turn, which stops at once.
pub(crate) fn detaching(
    project: &ProjectInfo,
    folder: &Path,
    in_project: &[&TaskInfo],
) -> Detaching {
    let shown = folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let lost: Vec<_> = in_project
        .iter()
        .filter(|task| loses(task, project, folder))
        .collect();
    let busy = lost.iter().filter(|task| task.status.is_busy()).count();
    let losing = match (in_project.len(), lost.len()) {
        (0, _) => tr("projects-detach-losing-none").to_owned(),
        (_, 0) => tr("projects-detach-losing-nobody").to_owned(),
        (1, _) => tr("projects-detach-losing-one").to_owned(),
        (all, count) if count == all => {
            tr_with("projects-detach-losing-many", &[("count", count.into())])
        }
        (_, 1) => tr("projects-detach-losing-some-one").to_owned(),
        (_, count) => tr_with(
            "projects-detach-losing-some-many",
            &[("count", count.into())],
        ),
    };
    let stopping = match (lost.len(), busy) {
        (_, 0) => None,
        (1, _) => Some(tr("projects-detach-busy-only").to_owned()),
        (_, 1) => Some(tr("projects-detach-busy-one").to_owned()),
        (_, busy) => Some(tr_with(
            "projects-detach-busy-many",
            &[("busy", busy.into())],
        )),
    };
    let description = [
        Some(losing),
        stopping,
        Some(tr("projects-detach-nothing-deleted").to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>();
    let description =
        ensemblr_lang::join_sentences(&description.iter().map(String::as_str).collect::<Vec<_>>());
    Detaching {
        title: tr_with(
            "projects-detach-question",
            &[
                ("folder", shown.as_str().into()),
                ("project", project.name.as_str().into()),
            ],
        ),
        description,
    }
}

#[cfg(test)]
mod tests;
