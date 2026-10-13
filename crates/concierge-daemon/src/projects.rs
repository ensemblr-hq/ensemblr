//! Projects: making them, renaming them, attaching and detaching their
//! Folders, finding their Instructions (ADR 0006) and a Task's directories,
//! and deleting them (ADR 0030).
//!
//! A Project's directory is named by its id and made when the Project is.
//! Renaming the Project never moves it, which is what keeps Claude Code's
//! Memory for it attached. Its Instructions are the `CLAUDE.md` inside;
//! the daemon makes the file when a client wants to open it and never
//! writes to it.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use concierge_core::{Instructions, Name, Project, ProjectId, TaskId};
use concierge_event::{Event, ProjectEvent};
use concierge_protocol::{
    Failure, FailureKind, InstructionsPreview, ProjectInfo, ProjectMemory, TaskDirectories,
};
use concierge_sandbox::claude_projects_entry;
use concierge_store::Reader;
use uuid::Uuid;

use crate::folder;
use crate::memory;
use crate::registry::{Registry, internal, unknown_task};
use crate::task::record::folder_paths;

impl Registry {
    /// Every Project, in the user's order: those the user placed, then the
    /// rest by name.
    pub(crate) async fn projects(&self) -> Result<Vec<ProjectInfo>, Failure> {
        let projects = self
            .shared
            .store
            .read(Reader::projects)
            .await
            .map_err(|error| internal(&error))?;
        Ok(projects.iter().map(info).collect())
    }

    /// The Project `project`.
    pub(crate) async fn project(&self, project: ProjectId) -> Result<Project, Failure> {
        self.shared
            .store
            .read(move |reader| reader.project(project))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_project(project))
    }

    /// Makes a Project called `name` with `folders` attached, and its
    /// directory.
    pub(crate) async fn create_project(
        &self,
        name: String,
        folders: Vec<PathBuf>,
    ) -> Result<ProjectInfo, Failure> {
        let name = project_name(name)?;
        let mut project = Project::new(ProjectId::from_uuid(Uuid::now_v7()), name);
        for path in folders {
            project = project.with_folder(folder::resolve(&path).await?);
        }
        // Made before the Project is saved: a directory left over from a
        // failed save is empty and harmless, a saved Project without one
        // would only get it on its first Task.
        self.shared
            .layout
            .prepare_project(&project)
            .await
            .map_err(|error| {
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't make the Project's directory: {error}"),
                )
            })?;
        self.save(ProjectEvent::Created(project.clone())).await?;
        tracing::info!(project = %project.id(), "created a project");
        Ok(info(&project))
    }

    /// Renames `project`. Its directory stays where it is; its Tasks'
    /// `claude` starts again with the new name in its prompt (ADR 0036).
    pub(crate) async fn rename_project(
        &self,
        project: ProjectId,
        name: String,
    ) -> Result<ProjectInfo, Failure> {
        let name = project_name(name)?;
        let _changing = self.projects.lock().await;
        let current = self.project(project).await?;
        if current.name() == &name {
            return Ok(info(&current));
        }
        self.save(ProjectEvent::Renamed {
            project,
            name: name.clone(),
        })
        .await?;
        self.project_changed(project).await;
        Ok(info(&current.renamed(name)))
    }

    /// Attaches the Folder at `path` to `project`.
    pub(crate) async fn attach_project_folder(
        &self,
        project: ProjectId,
        path: &Path,
    ) -> Result<ProjectInfo, Failure> {
        let folder = folder::resolve(path).await?;
        let _changing = self.projects.lock().await;
        let current = self.project(project).await?;
        if current.folders().contains(&folder) {
            return Ok(info(&current));
        }
        self.save(ProjectEvent::FolderAttached {
            project,
            folder: folder.clone(),
        })
        .await?;
        self.project_changed(project).await;
        Ok(info(&current.with_folder(folder)))
    }

    /// Detaches the Folder at `path` from `project`.
    pub(crate) async fn detach_project_folder(
        &self,
        project: ProjectId,
        path: &Path,
    ) -> Result<ProjectInfo, Failure> {
        let candidates = folder::candidates(path).await;
        let _changing = self.projects.lock().await;
        let current = self.project(project).await?;
        let folder = folder::find(current.folders(), &candidates)
            .cloned()
            .ok_or_else(|| {
                Failure::new(
                    FailureKind::InvalidRequest,
                    format!("{} isn't one of the Project's Folders.", path.display()),
                )
            })?;
        self.save(ProjectEvent::FolderDetached {
            project,
            folder: folder.clone(),
        })
        .await?;
        self.project_changed(project).await;
        Ok(info(&current.without_folder(&folder)))
    }

    /// Makes `project`'s Instructions file if it isn't there, and returns
    /// where it is.
    pub(crate) async fn open_instructions(&self, project: ProjectId) -> Result<PathBuf, Failure> {
        let project = self.project(project).await?;
        self.shared
            .layout
            .prepare_instructions(&project)
            .await
            .map_err(|error| {
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't make the Project's Instructions file: {error}"),
                )
            })
    }

    /// The start of `project`'s Instructions, as the user would read it.
    /// The file isn't made: a Project that has none has an empty preview.
    pub(crate) async fn preview_instructions(
        &self,
        project: ProjectId,
    ) -> Result<InstructionsPreview, Failure> {
        let project = self.project(project).await?;
        let file = self
            .shared
            .layout
            .project_directory(&project)
            .join(Instructions::FILE_NAME);
        tokio::task::spawn_blocking(move || read_preview(&file))
            .await
            .map_err(|error| Failure::new(FailureKind::Internal, error.to_string()))?
            .map_err(|error| {
                Failure::new(
                    FailureKind::Internal,
                    format!("Couldn't read the Project's Instructions file: {error}"),
                )
            })
    }

    /// `project`'s Memory: what Claude Code has saved for its directory.
    pub(crate) async fn project_memory(
        &self,
        project: ProjectId,
    ) -> Result<ProjectMemory, Failure> {
        let project = self.project(project).await?;
        let entry = claude_projects_entry(
            self.shared.layout.home(),
            &self.shared.layout.project_directory(&project),
        );
        tokio::task::spawn_blocking(move || memory::read(&entry.join(memory::DIRECTORY_NAME)))
            .await
            .map_err(|error| Failure::new(FailureKind::Internal, error.to_string()))
    }

    /// Makes `task`'s Scratch, and its Project's directory when it is in a
    /// Project, if they aren't there, and returns where they are, for the
    /// user to open in the file manager.
    pub(crate) async fn task_directories(&self, task: TaskId) -> Result<TaskDirectories, Failure> {
        let project = self
            .shared
            .store
            .read(move |reader| reader.task(task))
            .await
            .map_err(|error| internal(&error))?
            .ok_or_else(|| unknown_task(task))?
            .task
            .project();
        let layout = &self.shared.layout;
        let scratch = layout
            .prepare_scratch(task)
            .await
            .map_err(|error| unmade("the Task's Scratch", &error))?;
        let project = match project {
            Some(project) => Some(
                layout
                    .prepare_project(&self.project(project).await?)
                    .await
                    .map_err(|error| unmade("the Project's directory", &error))?,
            ),
            None => None,
        };
        Ok(TaskDirectories { scratch, project })
    }

    /// Deletes `project`. Its Tasks, archived ones too, leave it first and
    /// stay; then its directory goes, and its Instructions with it. Refused
    /// while an Automation runs in it, whose Runs would have nowhere to go.
    ///
    /// The store keeps the Project, marked deleted, because a Task that
    /// left it may have its transcript in its directory's entry under
    /// `~/.claude/projects`, which its sandbox still shows it.
    pub(crate) async fn delete_project(&self, project: ProjectId) -> Result<(), Failure> {
        let current = self.project(project).await?;
        self.refuse_if_automated(project).await?;
        // Most Tasks leave before it goes, each winding down its turn,
        // without holding up the other Projects.
        self.empty_project(project).await?;
        {
            let _changing = self.projects.lock().await;
            let _deleting = self.shared.project_deletions.write().await;
            self.project(project).await?;
            self.refuse_if_automated(project).await?;
            self.save(ProjectEvent::Deleted { project }).await?;
        }
        // A Task that went in meanwhile leaves it too; nothing goes in now.
        self.empty_project(project).await?;
        let directory = self.shared.layout.project_directory(&current);
        match tokio::fs::remove_dir_all(&directory).await {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(project = %project, directory = %directory.display(), %error, "couldn't remove a deleted Project's directory");
            }
        }
        tracing::info!(project = %project, "deleted a project");
        Ok(())
    }

    /// Refuses to delete `project` while an Automation runs in it.
    async fn refuse_if_automated(&self, project: ProjectId) -> Result<(), Failure> {
        let automations = self
            .shared
            .store
            .read(Reader::automations)
            .await
            .map_err(|error| internal(&error))?;
        match automations
            .iter()
            .find(|automation| automation.definition().project() == Some(project))
        {
            Some(automation) => Err(Failure::new(
                FailureKind::InvalidRequest,
                format!(
                    "The Automation “{}” runs in this Project. Change it to run \
                     elsewhere, or delete it, then delete the Project.",
                    automation.name()
                ),
            )),
            None => Ok(()),
        }
    }

    /// Moves every Task in `project` out of it. One deleted meanwhile is
    /// gone already.
    async fn empty_project(&self, project: ProjectId) -> Result<(), Failure> {
        let inside: Vec<TaskId> = self
            .shared
            .store
            .read(Reader::tasks)
            .await
            .map_err(|error| internal(&error))?
            .iter()
            .filter(|summary| summary.task.project() == Some(project))
            .map(|summary| summary.task.id())
            .collect();
        for task in inside {
            let moved = match self.task(task).await {
                Ok(handle) => handle.move_to(None).reply().await,
                Err(failure) => Err(failure),
            };
            match moved {
                Err(failure) if failure.kind != FailureKind::UnknownTask => return Err(failure),
                Ok(()) | Err(_) => {}
            }
        }
        Ok(())
    }

    async fn save(&self, event: ProjectEvent) -> Result<(), Failure> {
        self.shared
            .store
            .append(vec![Event::Project(event)])
            .await
            .map_err(|error| internal(&error))?;
        Ok(())
    }
}

/// A Project as clients see it.
fn info(project: &Project) -> ProjectInfo {
    ProjectInfo {
        id: project.id(),
        name: project.name().to_string(),
        folders: folder_paths(project.folders()),
    }
}

fn project_name(name: String) -> Result<Name, Failure> {
    Name::new(name)
        .map_err(|_| Failure::new(FailureKind::InvalidRequest, "A Project needs a name."))
}

/// How much of the Instructions file a preview carries.
const PREVIEW_LIMIT: usize = 16 * 1024;

/// The start of the file at `path`: at most [`PREVIEW_LIMIT`] bytes, cut
/// back to a character boundary, with a file that isn't there as empty.
fn read_preview(path: &Path) -> io::Result<InstructionsPreview> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(InstructionsPreview {
                text: String::new(),
                truncated: false,
            });
        }
        Err(error) => return Err(error),
    };
    let mut bytes = Vec::new();
    // One byte past the limit says whether the file goes on.
    file.take(PREVIEW_LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    let truncated = bytes.len() > PREVIEW_LIMIT;
    bytes.truncate(PREVIEW_LIMIT);
    let text = match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            // The cut may have split a character: drop that stub, but keep
            // replacing bytes that were never UTF-8.
            let utf8 = error.utf8_error();
            let bytes = error.into_bytes();
            if truncated && utf8.error_len().is_none() {
                String::from_utf8_lossy(&bytes[..utf8.valid_up_to()]).into_owned()
            } else {
                String::from_utf8_lossy(&bytes).into_owned()
            }
        }
    };
    Ok(InstructionsPreview { text, truncated })
}

pub(crate) fn unknown_project(project: ProjectId) -> Failure {
    Failure::new(
        FailureKind::UnknownProject,
        format!("There's no Project {project}."),
    )
}

/// Why a directory the daemon keeps couldn't be made, for the client.
fn unmade(what: &str, error: &io::Error) -> Failure {
    Failure::new(
        FailureKind::Internal,
        format!("Couldn't make {what}: {error}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn preview_of(bytes: &[u8]) -> InstructionsPreview {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("CLAUDE.md");
        std::fs::write(&file, bytes).unwrap();
        read_preview(&file).unwrap()
    }

    #[test]
    fn a_preview_of_a_missing_file_is_empty() {
        let directory = tempfile::tempdir().unwrap();

        let preview = read_preview(&directory.path().join("CLAUDE.md")).unwrap();

        assert_eq!(preview.text, "");
        assert!(!preview.truncated);
        assert!(!directory.path().join("CLAUDE.md").exists());
    }

    #[test]
    fn a_short_file_is_previewed_whole() {
        let preview = preview_of("Answer in German.\n".as_bytes());

        assert_eq!(preview.text, "Answer in German.\n");
        assert!(!preview.truncated);
    }

    #[test]
    fn a_file_of_exactly_the_limit_is_not_truncated() {
        let preview = preview_of("a".repeat(PREVIEW_LIMIT).as_bytes());

        assert_eq!(preview.text.len(), PREVIEW_LIMIT);
        assert!(!preview.truncated);
    }

    #[test]
    fn a_long_file_is_cut_on_a_character_boundary() {
        // Two-byte characters put the limit in the middle of one.
        let text = format!("a{}", "é".repeat(PREVIEW_LIMIT));

        let preview = preview_of(text.as_bytes());

        assert!(preview.truncated);
        assert!(preview.text.len() < PREVIEW_LIMIT);
        assert!(preview.text.starts_with("aé"));
        assert!(!preview.text.contains('\u{fffd}'));
    }

    #[test]
    fn bytes_that_are_not_utf8_are_replaced() {
        let preview = preview_of(b"a\xffb");

        assert_eq!(preview.text, "a\u{fffd}b");
    }
}
