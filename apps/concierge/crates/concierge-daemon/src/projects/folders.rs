//! Attaching and detaching a Project's Folders, their modes (ADR 0093)
//! and where this Machine has them (ADR 0076).

use std::path::Path;

use concierge_core::{Folder, FolderMode, Project, ProjectId};
use concierge_event::ProjectEvent;
use concierge_protocol::{Failure, FolderTarget, ProjectInfo};

use crate::folder;
use crate::registry::Registry;

impl Registry {
    /// Attaches the Folder at `path` to `project`, `mode`. A Folder it has
    /// already becomes `mode`.
    pub(crate) async fn attach_project_folder(
        &self,
        project: ProjectId,
        path: &Path,
        mode: FolderMode,
    ) -> Result<ProjectInfo, Failure> {
        let folder = folder::resolve(path).await?;
        let _changing = self.projects.lock().await;
        let current = self.project(project).await?;
        if current.folders().contains(&folder) {
            return self.change_project_folder_mode(current, folder, mode).await;
        }
        self.save(ProjectEvent::FolderAttached {
            project,
            folder: folder.clone(),
            mode,
        })
        .await?;
        self.project_changed(project).await;
        let attached = current.with_folder(folder.clone());
        Ok(self.info(&attached.with_folder_mode(folder, mode)).await)
    }

    /// Makes the Folder attached as `folder` `mode` (ADR 0093): for a
    /// Project, for all its Tasks, and for a Task, for itself.
    pub(crate) async fn set_folder_mode(
        &self,
        target: FolderTarget,
        folder: &Path,
        mode: FolderMode,
    ) -> Result<(), Failure> {
        match target {
            FolderTarget::Project { id } => {
                let _changing = self.projects.lock().await;
                let current = self.project(id).await?;
                let attached = folder::named(current.folders(), folder, "the Project's").await?;
                self.change_project_folder_mode(current, attached, mode)
                    .await?;
                Ok(())
            }
            FolderTarget::Task { id } => {
                let candidates = folder::candidates(folder).await;
                self.task(id)
                    .await?
                    .set_folder_mode(candidates, mode)
                    .reply()
                    .await
            }
        }
    }

    /// Makes `current`'s `folder` `mode`, unless it is already, and tells
    /// its Tasks and clients. A Task for which that narrows what it can do
    /// stops Claude at once; one for which it widens waits for the turn
    /// (ADR 0083). Called with the Projects locked.
    async fn change_project_folder_mode(
        &self,
        current: Project,
        folder: Folder,
        mode: FolderMode,
    ) -> Result<ProjectInfo, Failure> {
        if current.folder_mode(&folder) == mode {
            return Ok(self.info(&current).await);
        }
        let project = current.id();
        self.save(ProjectEvent::FolderModeChanged {
            project,
            folder: folder.clone(),
            mode,
        })
        .await?;
        self.project_folder_mode_changed(
            project,
            &folder,
            current.folder_mode(&folder),
            Some(mode),
        )
        .await;
        self.shared.publish_projects();
        Ok(self.info(&current.with_folder_mode(folder, mode)).await)
    }

    /// Detaches the Folder at `path` from `project`. Returns the Project as
    /// it then is. A Task in it that has the Folder no other way stops Claude
    /// at once (ADR 0297).
    ///
    /// # Errors
    ///
    /// A [`Failure`] when `path` names none of its Folders, or the store
    /// fails.
    pub(crate) async fn detach_project_folder(
        &self,
        project: ProjectId,
        path: &Path,
    ) -> Result<ProjectInfo, Failure> {
        let candidates = folder::candidates(path).await;
        let _changing = self.projects.lock().await;
        let current = self.project(project).await?;
        let folder = folder::one_of(current.folders(), &candidates, path, "the Project's")?;
        self.save(ProjectEvent::FolderDetached {
            project,
            folder: folder.clone(),
        })
        .await?;
        self.project_changed(project).await;
        self.project_folder_mode_changed(project, &folder, current.folder_mode(&folder), None)
            .await;
        Ok(self.info(&current.without_folder(&folder)).await)
    }

    /// Says where this Machine has the Folder attached as `folder`, a
    /// Folder of a Project or one a Task attached itself, or with `None`
    /// for `path` that it has it nowhere (ADR 0076). The Project's or the
    /// Task's clients are told. `target` is the Project or Task, and `folder`
    /// the Folder as a client wrote it.
    ///
    /// # Errors
    ///
    /// A [`Failure`] when `path` isn't a folder, `folder` isn't one of the
    /// target's, or the store fails.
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
                let attached =
                    folder::one_of(current.folders(), &candidates, folder, "the Project's")?;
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
}
