//! Projects: making them, renaming them, attaching and detaching their
//! Folders, finding their Instructions (ADR 0006) and a Task's directories,
//! and deleting them (ADR 0030).
//!
//! A Project's directory is named by its id and made when the Project is.
//! Renaming the Project never moves it, which is what keeps Claude Code's
//! Memory for it attached. Its Instructions are the `CLAUDE.md` inside;
//! the daemon makes the file when a client wants to open it and never
//! writes to it.

use std::io;
use std::path::{Path, PathBuf};

use concierge_core::{Name, Project, ProjectId, TaskId};
use concierge_event::{Event, ProjectEvent};
use concierge_protocol::{Failure, FailureKind, FolderTarget, ProjectInfo, TaskDirectories};
use concierge_store::Reader;
use uuid::Uuid;

use crate::folder;
use crate::registry::{Registry, internal, unknown_task};
use crate::sync::files;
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
        let mut infos = Vec::with_capacity(projects.len());
        for project in &projects {
            infos.push(self.info(project).await);
        }
        Ok(infos)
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
        Ok(self.info(&project).await)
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
            return Ok(self.info(&current).await);
        }
        self.save(ProjectEvent::Renamed {
            project,
            name: name.clone(),
        })
        .await?;
        self.project_changed(project).await;
        Ok(self.info(&current.renamed(name)).await)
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
            return Ok(self.info(&current).await);
        }
        self.save(ProjectEvent::FolderAttached {
            project,
            folder: folder.clone(),
        })
        .await?;
        self.project_changed(project).await;
        Ok(self.info(&current.with_folder(folder)).await)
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
        Ok(self.info(&current.without_folder(&folder)).await)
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
        // A pass over its files finishes first, and none that starts after
        // reads it as still there, so none makes the directory again.
        let _files = self.shared.files.lock_project(project).await;
        let directory = self.shared.layout.project_directory(&current);
        match tokio::fs::remove_dir_all(&directory).await {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => {
                tracing::warn!(project = %project, directory = %directory.display(), %error, "couldn't remove a deleted Project's directory");
            }
        }
        files::forget_project(&self.shared, &current).await;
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

    /// A Project as clients see it: where this Machine has its Folders, and
    /// the Conflict copies in its Instructions and Memory, by absolute path
    /// (ADR 0075, 0076).
    pub(crate) async fn info(&self, project: &Project) -> ProjectInfo {
        let places = match files::project_places(&self.shared, project.id()).await {
            Ok(places) => places,
            Err(error) => {
                tracing::warn!(project = %project.id(), %error, "couldn't read where the Project's Folders are");
                Vec::new()
            }
        };
        ProjectInfo {
            id: project.id(),
            name: project.name().to_string(),
            folders: folder_paths(project.folders()),
            places,
            conflicts: files::conflicts(&self.shared, project).await,
        }
    }

    /// Says where this Machine has the Folder attached as `folder`, a
    /// Folder of a Project or one a Task attached itself, or with `None`
    /// for `path` that it has it nowhere (ADR 0076). The Project's or the
    /// Task's clients are told.
    pub(crate) async fn map_folder(
        &self,
        target: FolderTarget,
        folder: &Path,
        path: Option<&Path>,
    ) -> Result<(), Failure> {
        let here = match path {
            Some(path) => Some(folder::resolve(path).await?),
            None => None,
        };
        let candidates = folder::candidates(folder).await;
        match target {
            FolderTarget::Project { id } => {
                let _changing = self.projects.lock().await;
                let current = self.project(id).await?;
                let attached = folder::find(current.folders(), &candidates)
                    .cloned()
                    .ok_or_else(|| {
                        Failure::new(
                            FailureKind::InvalidRequest,
                            format!("{} isn't one of the Project's Folders.", folder.display()),
                        )
                    })?;
                self.save(ProjectEvent::FolderMapped {
                    project: id,
                    folder: attached,
                    path: here,
                })
                .await?;
                self.project_changed(id).await;
                self.shared.publish_projects();
                Ok(())
            }
            FolderTarget::Task { id } => {
                self.task(id)
                    .await?
                    .map_folder(candidates, here)
                    .reply()
                    .await
            }
        }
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

fn project_name(name: String) -> Result<Name, Failure> {
    Name::new(name)
        .map_err(|_| Failure::new(FailureKind::InvalidRequest, "A Project needs a name."))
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
