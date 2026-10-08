//! Projects: making them, renaming them, attaching and detaching their
//! Folders, and finding their Instructions (ADR 0006).
//!
//! A Project's directory is named by its id and made when the Project is.
//! Renaming the Project never moves it, which is what keeps Claude Code's
//! Memory for it attached. Its Instructions are the `CLAUDE.md` inside;
//! the daemon makes the file when a client wants to open it and never
//! writes to it.

use std::path::{Path, PathBuf};

use concierge_core::{Name, Project, ProjectId};
use concierge_protocol::{Failure, FailureKind, ProjectInfo};
use concierge_store::{Event, ProjectEvent};
use uuid::Uuid;

use crate::folder;
use crate::registry::{Registry, internal};
use crate::task::record::folder_paths;

impl Registry {
    /// Every Project, by name.
    pub(crate) async fn projects(&self) -> Result<Vec<ProjectInfo>, Failure> {
        let projects = self
            .shared
            .store
            .read(concierge_store::Reader::projects)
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

    /// Renames `project`. Its directory stays where it is.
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

fn unknown_project(project: ProjectId) -> Failure {
    Failure::new(
        FailureKind::UnknownProject,
        format!("There's no Project {project}."),
    )
}
