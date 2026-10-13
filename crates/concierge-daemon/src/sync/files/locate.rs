//! Where an Output another Machine recorded is on this one (ADR 0076).
//!
//! An Output's path is absolute on the Machine that recorded it. Paths in
//! the Task's Scratch, the Project's directory and a Folder this Machine has
//! mapped have a place here; anything else is on the Machine that recorded
//! it alone.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

use concierge_core::{Project, Task};

use super::places::FolderMap;
use crate::layout::Layout;

/// What the directory that holds every Task's Scratch is called, and the one
/// that holds every Project's directory: the parts of a path on another
/// Machine that say which one it is in (ADR 0006).
const SCRATCH: &str = "scratch";
const PROJECTS: &str = "projects";

/// Where a path another Machine recorded is here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Located {
    /// At this path on this Machine.
    Here(PathBuf),
    /// Only on the Machine that recorded it.
    Elsewhere,
}

/// Translates the paths another Machine recorded for one Task.
#[derive(Debug, Clone)]
pub(crate) struct Locator {
    task: String,
    scratch: PathBuf,
    project: Option<(String, PathBuf)>,
    /// Each Folder as attached, with where this Machine has it.
    folders: Vec<(PathBuf, Option<PathBuf>)>,
}

impl Locator {
    /// The locator of `task`, in `project` if it is in one. A Folder is
    /// taken to be where it was attached, as it is on the Machine that
    /// attached it; [`Locator::with_folders`] says where this Machine has
    /// each.
    pub(crate) fn new(layout: &Layout, task: &Task, project: Option<&Project>) -> Self {
        let mut folders: Vec<(PathBuf, Option<PathBuf>)> = Vec::new();
        let own = task.own_folders().iter();
        let shared = project.map_or(&[][..], Project::folders).iter();
        for folder in shared.chain(own) {
            folders.push((folder.path().to_owned(), Some(folder.path().to_owned())));
        }
        Self {
            task: task.id().to_string(),
            scratch: layout.scratch(task.id()),
            project: project
                .map(|project| (project.directory_name(), layout.project_directory(project))),
            folders,
        }
    }

    /// This locator knowing where this Machine has each Folder, as `map`
    /// says.
    #[must_use]
    pub(crate) fn with_folders(self, map: &FolderMap) -> Self {
        Self {
            folders: map
                .placed()
                .iter()
                .map(|placed| {
                    (
                        placed.attached.path().to_owned(),
                        placed.here.as_ref().map(|here| here.path().to_owned()),
                    )
                })
                .collect(),
            ..self
        }
    }

    /// Where `path`, which was recorded on any Machine, is on this one.
    pub(crate) fn locate(&self, path: &Path) -> Located {
        if let Some(rest) = after_pair(path, SCRATCH, &self.task) {
            return Located::Here(self.scratch.join(rest));
        }
        if let Some((name, directory)) = &self.project
            && let Some(rest) = after_pair(path, PROJECTS, name)
        {
            return Located::Here(directory.join(rest));
        }
        let folder = self
            .folders
            .iter()
            .filter(|(attached, _)| path.starts_with(attached))
            .max_by_key(|(attached, _)| attached.components().count());
        match folder {
            Some((attached, Some(here))) => match path.strip_prefix(attached) {
                Ok(rest) if is_plain(rest) => Located::Here(here.join(rest)),
                _ => Located::Elsewhere,
            },
            _ => Located::Elsewhere,
        }
    }
}

/// Whether `rest`, the part of a path that follows a place, is made only of
/// names, so joining it to another place can't climb out of that one. A
/// path another Machine recorded is data from the log, not one this
/// Machine's `claude` made sure of.
fn is_plain(rest: &Path) -> bool {
    rest.components()
        .all(|component| matches!(component, Component::Normal(_)))
}

/// What follows the names `first` and `second` in `path`, one after the
/// other, wherever they are in it. `None` when `path` doesn't hold them, or
/// what follows isn't only names.
fn after_pair(path: &Path, first: &str, second: &str) -> Option<PathBuf> {
    let mut names = path.components().skip_while(
        |component| !matches!(component, Component::Normal(name) if *name == OsStr::new(first)),
    );
    while let Some(component) = names.next() {
        let followed = names.clone().next();
        if matches!(component, Component::Normal(name) if name == OsStr::new(first))
            && matches!(followed, Some(Component::Normal(name)) if name == OsStr::new(second))
        {
            names.next();
            let rest: PathBuf = names.collect();
            return is_plain(&rest).then_some(rest);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::{
        Access, AccessLevel, ApprovalMode, ClaudeSessionId, Folder, Name, Project, ProjectId, Task,
        TaskId,
    };
    use uuid::Uuid;

    use super::{Located, Locator};
    use crate::layout::Layout;

    fn ids() -> (TaskId, ProjectId) {
        (
            TaskId::from_uuid(Uuid::from_u128(1)),
            ProjectId::from_uuid(Uuid::from_u128(2)),
        )
    }

    fn locator(here: Option<&str>) -> Locator {
        let (task_id, project_id) = ids();
        let layout = Layout::new(PathBuf::from("/data/concierge"), PathBuf::from("/home/ada"));
        let project = Project::new(project_id, Name::new("Taxes").unwrap())
            .with_folder(Folder::new("/Users/bob/Taxes").unwrap());
        let task = Task::new(
            task_id,
            ClaudeSessionId::from_uuid(Uuid::from_u128(3)),
            Access::new(AccessLevel::FolderAccess),
            ApprovalMode::Ask,
        )
        .in_project(project_id);
        let locator = Locator::new(&layout, &task, Some(&project));
        Locator {
            folders: vec![(PathBuf::from("/Users/bob/Taxes"), here.map(PathBuf::from))],
            ..locator
        }
    }

    #[test]
    fn another_machines_scratch_is_this_machines_scratch_for_the_task() {
        let (task, _) = ids();
        let there =
            format!("/Users/bob/Library/Application Support/Concierge/scratch/{task}/out/a.md");

        assert_eq!(
            locator(None).locate(Path::new(&there)),
            Located::Here(PathBuf::from(format!(
                "/data/concierge/scratch/{task}/out/a.md"
            )))
        );
    }

    #[test]
    fn another_machines_project_directory_is_this_machines() {
        let (_, project) = ids();
        let there = format!("/home/bob/.local/share/concierge/projects/{project}/CLAUDE.md");

        assert_eq!(
            locator(None).locate(Path::new(&there)),
            Located::Here(PathBuf::from(format!(
                "/data/concierge/projects/{project}/CLAUDE.md"
            )))
        );
    }

    #[test]
    fn a_path_in_a_mapped_folder_is_under_where_this_machine_has_it() {
        assert_eq!(
            locator(Some("/home/ada/Taxes")).locate(Path::new("/Users/bob/Taxes/2025/w2.pdf")),
            Located::Here(PathBuf::from("/home/ada/Taxes/2025/w2.pdf"))
        );
    }

    #[test]
    fn a_path_in_an_unmapped_folder_is_on_the_other_machine_only() {
        assert_eq!(
            locator(None).locate(Path::new("/Users/bob/Taxes/2025/w2.pdf")),
            Located::Elsewhere
        );
    }

    #[test]
    fn a_path_nothing_syncs_is_on_the_other_machine_only() {
        assert_eq!(
            locator(Some("/home/ada/Taxes")).locate(Path::new("/Users/bob/Downloads/x.pdf")),
            Located::Elsewhere
        );
    }

    #[test]
    fn a_recorded_path_that_climbs_out_of_a_place_is_on_the_other_machine_only() {
        let (task, project) = ids();
        let climbing = [
            "/Users/bob/Taxes/../../../etc/passwd".to_owned(),
            format!("/x/scratch/{task}/../../etc/passwd"),
            format!("/x/projects/{project}/../../etc/passwd"),
        ];

        for path in climbing {
            assert_eq!(
                locator(Some("/home/ada/Taxes")).locate(Path::new(&path)),
                Located::Elsewhere,
                "{path}"
            );
        }
    }

    #[test]
    fn a_different_tasks_scratch_isnt_this_ones() {
        assert_eq!(
            locator(None).locate(Path::new("/x/scratch/someone-else/a.md")),
            Located::Elsewhere
        );
    }
}
