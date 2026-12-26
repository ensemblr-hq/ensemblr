//! What tells a Task's Work files from its Outputs, and where an Output
//! another Machine recorded is on this one (ADR 0057, 0076).

use std::path::{Path, PathBuf};

use concierge_core::{Folder, Project, Task, is_work_file};

use crate::layout::Layout;
use crate::sync::files::{FolderMap, Located, Locator};

/// The places a Task's files are judged from, to tell its Work files from
/// its Outputs: its Scratch, its Folders and its Project's, and its
/// Project's directory. Folders are resolved when they are attached and
/// the Scratch and the Project's directory under the resolved data
/// directory, so none of them goes through a link.
///
/// It also says where an Output another Machine recorded is on this one
/// (ADR 0076).
#[derive(Debug, Clone, Default)]
pub(crate) struct Roots {
    roots: Vec<PathBuf>,
    locator: Option<Locator>,
}

impl Roots {
    /// The roots of `task`, which is in `project`. Each Folder is taken to
    /// be where it was attached, as it is on the Machine that attached it.
    pub(crate) fn of(layout: &Layout, task: &Task, project: Option<&Project>) -> Self {
        let mut roots = vec![layout.scratch(task.id())];
        roots.extend(
            task.own_folders()
                .iter()
                .map(|folder| folder.path().to_owned()),
        );
        if let Some(project) = project {
            roots.push(layout.project_directory(project));
            roots.extend(
                project
                    .folders()
                    .iter()
                    .map(|folder| folder.path().to_owned()),
            );
        }
        Self {
            roots,
            locator: Some(Locator::new(layout, task, project)),
        }
    }

    /// [`Roots::of`] with each Folder where this Machine has it, as
    /// `folders` says. A Folder it hasn't mapped is no root.
    pub(crate) fn mapped(
        layout: &Layout,
        task: &Task,
        project: Option<&Project>,
        folders: &FolderMap,
    ) -> Self {
        let here = |folder: &Folder| folders.here(folder).map(Path::to_owned);
        let mut roots = vec![layout.scratch(task.id())];
        roots.extend(task.own_folders().iter().filter_map(here));
        if let Some(project) = project {
            roots.push(layout.project_directory(project));
            roots.extend(project.folders().iter().filter_map(here));
        }
        Self {
            roots,
            locator: Some(Locator::new(layout, task, project).with_folders(folders)),
        }
    }

    /// The roots at `paths`, for a test that has no Task to take them from.
    #[cfg(test)]
    pub(crate) const fn of_paths(paths: Vec<PathBuf>) -> Self {
        Self {
            roots: paths,
            locator: None,
        }
    }

    /// The directories files are judged from.
    pub(crate) fn paths(&self) -> &[PathBuf] {
        &self.roots
    }

    /// Whether the file at `path` is a Work file rather than an Output.
    pub(crate) fn is_work_file(&self, path: &Path) -> bool {
        is_work_file(path, &self.roots)
    }

    /// Where `path`, which any Machine recorded, is on this one. Without a
    /// Task to judge by, it is where it was recorded.
    pub(crate) fn locate(&self, path: &Path) -> Located {
        self.locator.as_ref().map_or_else(
            || Located::Here(path.to_owned()),
            |locator| locator.locate(path),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::{
        Access, AccessLevel, ApprovalMode, Folder, MachineId, Name, Project, ProjectId, SessionId,
        Task, TaskId,
    };
    use uuid::Uuid;

    use super::Roots;
    use crate::layout::Layout;
    use crate::sync::files::{FolderMap, Located, Placed};

    #[test]
    fn a_tasks_roots_are_its_scratch_its_folders_and_its_projects() {
        let project = Project::new(
            ProjectId::from_uuid(Uuid::from_u128(2)),
            Name::new("Taxes").unwrap(),
        )
        .with_folder(Folder::new("/home/ada/Receipts").unwrap());
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            SessionId::from_uuid(Uuid::from_u128(3)),
            Access::new(AccessLevel::FolderAccess),
            ApprovalMode::Ask,
        )
        .in_project(project.id())
        .with_folder(Folder::new("/home/ada/Notes").unwrap());
        let layout = Layout::new("/data".into(), "/home/ada".into());

        let roots = Roots::of(&layout, &task, Some(&project));

        let scratch = layout.scratch(task.id());
        let directory = layout.project_directory(&project);
        for place in [
            scratch.as_path(),
            Path::new("/home/ada/Notes"),
            Path::new("/home/ada/Receipts"),
            directory.as_path(),
        ] {
            assert!(
                roots.is_work_file(&place.join(".cache/index")),
                "{}",
                place.display()
            );
            assert!(
                !roots.is_work_file(&place.join("report.md")),
                "{}",
                place.display()
            );
        }
        // Without its Project, the Project's Folder judges nothing.
        let alone = Roots::of(&layout, &task, None);
        assert!(!alone.is_work_file(Path::new("/home/ada/Receipts/.cache/index")));
    }

    #[test]
    fn roots_judge_work_files_from_the_scratch_and_the_folders() {
        let roots = Roots::of_paths(vec![
            PathBuf::from("/data/scratch/1"),
            PathBuf::from("/home/ada/.notes"),
        ]);

        assert!(roots.is_work_file(Path::new("/data/scratch/1/.work/a.png")));
        assert!(roots.is_work_file(Path::new("/home/ada/.notes/.cache/b")));
        assert!(!roots.is_work_file(Path::new("/home/ada/.notes/today.md")));
        assert!(!roots.is_work_file(Path::new("/home/ada/.config/c.toml")));
    }

    #[test]
    fn roots_with_a_mapped_folder_are_where_this_machine_has_it_and_an_unmapped_one_is_none() {
        let layout = Layout::new("/data".into(), "/home/ada".into());
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(1)),
            SessionId::from_uuid(Uuid::from_u128(3)),
            Access::new(AccessLevel::FolderAccess),
            ApprovalMode::Ask,
        )
        .with_folder(Folder::new("/Users/bob/.notes").unwrap())
        .with_folder(Folder::new("/Users/bob/Bank").unwrap());
        let bob = MachineId::from_uuid(Uuid::from_u128(8));
        let folders = FolderMap::from_placed(vec![
            Placed {
                attached: Folder::new("/Users/bob/.notes").unwrap(),
                attached_on: bob,
                here: Some(Folder::new("/home/ada/.notes").unwrap()),
            },
            Placed {
                attached: Folder::new("/Users/bob/Bank").unwrap(),
                attached_on: bob,
                here: None,
            },
        ]);

        let roots = Roots::mapped(&layout, &task, None, &folders);

        assert!(roots.is_work_file(Path::new("/home/ada/.notes/.cache/b")));
        assert!(!roots.is_work_file(Path::new("/Users/bob/.notes/.cache/b")));
        assert_eq!(
            roots.locate(Path::new("/Users/bob/.notes/today.md")),
            Located::Here(PathBuf::from("/home/ada/.notes/today.md"))
        );
        assert_eq!(
            roots.locate(Path::new("/Users/bob/Bank/statement.pdf")),
            Located::Elsewhere
        );
    }

    #[test]
    fn roots_with_no_task_say_a_path_is_where_it_was_recorded() {
        assert_eq!(
            Roots::default().locate(Path::new("/x/y")),
            Located::Here(PathBuf::from("/x/y"))
        );
    }
}
