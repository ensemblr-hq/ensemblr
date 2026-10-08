//! Where the daemon keeps things on disk: the history, every Project's
//! directory and every Task's Scratch (ADR 0006).
//!
//! All of it lives under one data directory, `$XDG_DATA_HOME/concierge` on
//! Linux:
//!
//! ```text
//! concierge.db             the history (ADR 0007)
//! projects/<project-id>/   a Project's directory; its CLAUDE.md is the Instructions
//! scratch/<task-id>/       a Task's Scratch
//! ```
//!
//! Directories are named by id, so renaming a Project never moves its
//! directory and Claude Code's Memory for it stays attached. Every one is
//! private to the user.

use std::io;
use std::path::{Path, PathBuf};

use concierge_core::{Instructions, Project, TaskId};
use tokio::fs::{DirBuilder, OpenOptions};

/// The history database's file name.
const DATABASE: &str = "concierge.db";

/// The directory that holds every Project's directory.
const PROJECTS: &str = "projects";

/// The directory that holds every Task's Scratch.
const SCRATCH: &str = "scratch";

/// The paths the daemon works with.
#[derive(Debug, Clone)]
pub(crate) struct Layout {
    data: PathBuf,
    home: PathBuf,
}

impl Layout {
    /// A layout under `data`, for a user whose home directory is `home`.
    pub(crate) const fn new(data: PathBuf, home: PathBuf) -> Self {
        Self { data, home }
    }

    /// The data directory, which holds every Task's history and Scratch.
    pub(crate) fn data(&self) -> &Path {
        &self.data
    }

    /// The history database.
    pub(crate) fn database(&self) -> PathBuf {
        self.data.join(DATABASE)
    }

    /// Whether the daemon itself writes `path`: the history database and
    /// its journals, a Project's directory or a Task's Scratch.
    pub(crate) fn is_own(&self, path: &Path) -> bool {
        path.starts_with(self.data.join(PROJECTS))
            || path.starts_with(self.data.join(SCRATCH))
            || (path.parent() == Some(self.data.as_path())
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(DATABASE)))
    }

    /// The user's home directory: where a Task outside any Project runs at
    /// Home and Full access.
    pub(crate) fn home(&self) -> &Path {
        &self.home
    }

    /// The directory the daemon keeps for `project`. Every Task in the
    /// Project runs `claude` there.
    pub(crate) fn project_directory(&self, project: &Project) -> PathBuf {
        self.data.join(PROJECTS).join(project.directory_name())
    }

    /// `task`'s Scratch, whether it exists yet or not.
    pub(crate) fn scratch(&self, task: TaskId) -> PathBuf {
        self.data.join(SCRATCH).join(task.to_string())
    }

    /// Makes `project`'s directory if it isn't there, and returns it.
    pub(crate) async fn prepare_project(&self, project: &Project) -> io::Result<PathBuf> {
        let directory = self.project_directory(project);
        private_directory(&directory).await?;
        Ok(directory)
    }

    /// Makes `task`'s Scratch if it isn't there, and returns it.
    pub(crate) async fn prepare_scratch(&self, task: TaskId) -> io::Result<PathBuf> {
        let scratch = self.scratch(task);
        private_directory(&scratch).await?;
        Ok(scratch)
    }

    /// Makes `project`'s Instructions file, empty, if it isn't there, and
    /// returns it. Whatever it already says stays.
    pub(crate) async fn prepare_instructions(&self, project: &Project) -> io::Result<PathBuf> {
        let file = self
            .prepare_project(project)
            .await?
            .join(Instructions::FILE_NAME);
        OpenOptions::new()
            .append(true)
            .create(true)
            .open(&file)
            .await?;
        Ok(file)
    }
}

/// Makes `directory` and any parent it lacks, readable by the user alone.
async fn private_directory(directory: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
        .await
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use concierge_core::{Name, Project, ProjectId, TaskId};
    use uuid::Uuid;

    use super::Layout;

    fn layout(data: &std::path::Path) -> Layout {
        Layout::new(data.to_owned(), "/home/ada".into())
    }

    fn project() -> Project {
        Project::new(
            ProjectId::from_uuid(Uuid::from_u128(7)),
            Name::new("Taxes").unwrap(),
        )
    }

    #[test]
    fn everything_lives_under_the_data_directory_named_by_id() {
        let layout = layout("/data".as_ref());
        let task = TaskId::from_uuid(Uuid::from_u128(9));

        assert_eq!(
            layout.database(),
            std::path::Path::new("/data/concierge.db")
        );
        assert_eq!(
            layout.project_directory(&project()),
            std::path::Path::new("/data/projects").join(project().id().to_string())
        );
        assert_eq!(
            layout.scratch(task),
            std::path::Path::new("/data/scratch").join(task.to_string())
        );
    }

    #[test]
    fn renaming_a_project_keeps_its_directory() {
        let layout = layout("/data".as_ref());
        let renamed = project().renamed(Name::new("Taxes 2026").unwrap());

        assert_eq!(
            layout.project_directory(&renamed),
            layout.project_directory(&project())
        );
    }

    #[tokio::test]
    async fn preparing_makes_private_directories_and_keeps_the_instructions() {
        let data = tempfile::tempdir().unwrap();
        let layout = layout(data.path());
        let task = TaskId::from_uuid(Uuid::from_u128(9));

        let scratch = layout.prepare_scratch(task).await.unwrap();
        let instructions = layout.prepare_instructions(&project()).await.unwrap();
        fs::write(&instructions, "Answer in German.").unwrap();
        let again = layout.prepare_instructions(&project()).await.unwrap();

        for directory in [scratch.as_path(), instructions.parent().unwrap()] {
            let mode = fs::metadata(directory).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o700, "{}", directory.display());
        }
        assert_eq!(again, instructions);
        assert_eq!(fs::read_to_string(&again).unwrap(), "Answer in German.");
    }
}
