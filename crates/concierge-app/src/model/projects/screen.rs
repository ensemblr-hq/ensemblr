//! What the Project screen shows, as plain data: its tabs, the Tasks and
//! Automations in the Project, its Outputs with the Task each came from,
//! the names of its Memory's files, and what the question before
//! detaching a Folder says. The view draws them.

use std::cmp::Reverse;
use std::path::Path;

use concierge_client::{AutomationInfo, ProjectOutput, TaskInfo};
use concierge_core::{ProjectId, TaskId};

use crate::model::automations::{AutomationList, relative};
use crate::model::tasks::{self, TaskList};

/// The file Claude Code keeps as the index of a Project's Memory.
const MEMORY_INDEX: &str = "MEMORY.md";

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
}

impl ProjectTab {
    /// Every tab, in the bar's order. Ctrl+1 opens the first.
    pub(crate) const ALL: [Self; 7] = [
        Self::Tasks,
        Self::Outputs,
        Self::Folders,
        Self::Automations,
        Self::Instructions,
        Self::Memory,
        Self::Connectors,
    ];

    /// What the bar calls it.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Tasks => "Tasks",
            Self::Outputs => "Outputs",
            Self::Folders => "Folders",
            Self::Automations => "Automations",
            Self::Instructions => "Instructions",
            Self::Memory => "Memory",
            Self::Connectors => "Connectors",
        }
    }

    /// Where it sits in the bar, from 0.
    pub(crate) fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|tab| *tab == self)
            .unwrap_or_default()
    }

    /// The tab at `index` in the bar.
    pub(crate) fn at(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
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
    let counts = [
        counted(folders, "Folder"),
        counted(tasks, "Task"),
        counted(automations, "Automation"),
    ];
    // "No" starts the line; after a comma it reads "no".
    let [first, rest @ ..] = counts;
    std::iter::once(first)
        .chain(rest.map(|count| count.replacen("No ", "no ", 1)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `count` of `noun`, as words: "No Folders", "1 Folder", "3 Folders".
fn counted(count: usize, noun: &str) -> String {
    match count {
        0 => format!("No {noun}s"),
        1 => format!("1 {noun}"),
        _ => format!("{count} {noun}s"),
    }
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
                task_title: task.map_or(tasks::UNTITLED, tasks::title).to_owned(),
                changed: output.modified.map(|modified| relative(modified, now)),
                elsewhere: output.elsewhere.clone(),
            }
        })
        .collect()
}

/// What the Memory section says when nothing is remembered yet.
pub(crate) const MEMORY_EMPTY: &str = "Nothing yet. Tasks in this Project save what they learn \
    here as they work, and every agent reads it.";

/// What the Memory section says under its title.
pub(crate) const MEMORY_LINE: &str = "What Tasks in this Project remember, whichever agent ran \
    them. Claude Code, Codex and Pi all read it and add to it.";

/// Whether the file at `path` is the index of the Memory, which the agents
/// keep: the screen offers no Delete for it.
pub(crate) fn is_memory_index(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == MEMORY_INDEX)
}

/// The question before deleting the Memory file `name`: its title and what
/// it takes with it.
pub(crate) fn deleting_memory(name: &str) -> (String, String) {
    (
        format!("Delete “{name}” from the Memory?"),
        "Tasks in this Project stop remembering it, whichever agent they run on, and its line \
         in the index goes with it. This can't be undone."
            .to_owned(),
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
        return "Index".to_owned();
    }
    let words = file
        .strip_suffix(".md")
        .unwrap_or(&file)
        .replace(['_', '-'], " ");
    let mut letters = words.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

/// What the question before detaching a Folder from a Project says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Detaching {
    /// The question.
    pub(crate) title: String,
    /// What happens to the Project's Tasks and to the files.
    pub(crate) description: String,
}

/// The question before detaching `folder` from the Project called `name`,
/// whose Tasks are `in_project`: how many lose the Folder, and whether any
/// of them is on a turn, which keeps it until its next message.
pub(crate) fn detaching(name: &str, folder: &Path, in_project: &[&TaskInfo]) -> Detaching {
    let shown = folder.file_name().map_or_else(
        || folder.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let busy = in_project
        .iter()
        .filter(|task| task.status.is_busy())
        .count();
    let losing = match in_project.len() {
        0 => "No Task in the Project has it yet, and new ones won't get it.".to_owned(),
        1 => "The Project's Task loses access to it.".to_owned(),
        count => format!("The Project's {count} Tasks lose access to it."),
    };
    let keeping = match (in_project.len(), busy) {
        (_, 0) => None,
        (1, _) => Some("It's working now and keeps the Folder until its next message.".to_owned()),
        (_, 1) => {
            Some("One of them is working now and keeps it until its next message.".to_owned())
        }
        (_, busy) => Some(format!(
            "{busy} of them are working now and keep it until their next message."
        )),
    };
    let description = [
        Some(losing),
        keeping,
        Some("Nothing is deleted: the folder and its files stay where they are.".to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    Detaching {
        title: format!("Detach “{shown}” from “{name}”?"),
        description,
    }
}

#[cfg(test)]
mod tests;
