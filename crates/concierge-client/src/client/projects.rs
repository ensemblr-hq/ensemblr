//! Folders, Outputs, a Task's directories and Projects.

use std::path::PathBuf;

use concierge_core::{AccountChoice, FolderMode, ProjectId, TaskId};
use concierge_protocol::{
    FolderTarget, InstructionsPreview, ProjectInfo, ProjectMemory, ProjectOutput, Request,
    Response, TaskDirectories,
};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// Attaches the Folder at `path` to `task`. Its `claude` gets it from
    /// the next message on.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because `path` isn't a directory.
    pub async fn attach_folder(
        &self,
        task: TaskId,
        path: impl Into<PathBuf>,
    ) -> Result<(), ClientError> {
        self.attach_folder_as(task, path, FolderMode::ReadAndWrite)
            .await
    }

    /// Attaches the Folder at `path` to `task` in `mode`: read and write,
    /// or read only (ADR 0093).
    ///
    /// # Errors
    ///
    /// The same as [`Client::attach_folder`].
    pub async fn attach_folder_as(
        &self,
        task: TaskId,
        path: impl Into<PathBuf>,
        mode: FolderMode,
    ) -> Result<(), ClientError> {
        self.done(Request::AttachFolder {
            task,
            path: path.into(),
            read_only: mode.is_read_only(),
        })
        .await
    }

    /// Sets `folder`, as it was attached, to `mode` for `target` (ADR 0093):
    /// for a Project, one of its Folders for all its Tasks; for a Task, one
    /// of its own or its Project's for that Task alone. Read only stops a
    /// turn in progress; read and write waits for it to end.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Folder isn't the target's, or because a Task
    /// asked to write a Folder its Project keeps read only.
    pub async fn set_folder_mode(
        &self,
        target: FolderTarget,
        folder: impl Into<PathBuf>,
        mode: FolderMode,
    ) -> Result<(), ClientError> {
        self.done(Request::SetFolderMode {
            target,
            folder: folder.into(),
            read_only: mode.is_read_only(),
        })
        .await
    }

    /// Detaches the Folder at `path` from `task`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Folder isn't attached to the Task itself.
    pub async fn detach_folder(
        &self,
        task: TaskId,
        path: impl Into<PathBuf>,
    ) -> Result<(), ClientError> {
        self.done(Request::DetachFolder {
            task,
            path: path.into(),
        })
        .await
    }

    /// Says where one of `target`'s Folders, as it was attached, is on this
    /// Machine: the directory `path`, or nowhere with `None`, which forgets
    /// the mapping (ADR 0076).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because `path` isn't a directory or `folder` isn't one of
    /// `target`'s.
    pub async fn map_folder(
        &self,
        target: FolderTarget,
        folder: impl Into<PathBuf>,
        path: Option<PathBuf>,
    ) -> Result<(), ClientError> {
        self.done(Request::MapFolder {
            target,
            folder: folder.into(),
            path,
        })
        .await
    }

    /// Every Project, by name.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn list_projects(&self) -> Result<Vec<ProjectInfo>, ClientError> {
        match self.request(Request::ListProjects).await? {
            Response::Projects { projects } => Ok(projects),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Makes a Project called `name` with `folders` attached.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the name is blank.
    pub async fn create_project(
        &self,
        name: impl Into<String>,
        folders: Vec<PathBuf>,
    ) -> Result<ProjectInfo, ClientError> {
        self.create_project_reading(name, folders, Vec::new()).await
    }

    /// Makes a Project like [`Client::create_project`], with `read_only`,
    /// some of `folders`, read only for its Tasks (ADR 0093).
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_project`].
    pub async fn create_project_reading(
        &self,
        name: impl Into<String>,
        folders: Vec<PathBuf>,
        read_only: Vec<PathBuf>,
    ) -> Result<ProjectInfo, ClientError> {
        self.create_project_in(name, folders, read_only, None).await
    }

    /// Makes a Project like [`Client::create_project_reading`], in
    /// `account`: This Machine only or one of the Machine's Accounts, or
    /// the Default Account with `None` (ADR 0097).
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_project`], and an Account the Machine
    /// isn't signed in to.
    pub async fn create_project_in(
        &self,
        name: impl Into<String>,
        folders: Vec<PathBuf>,
        read_only: Vec<PathBuf>,
        account: Option<AccountChoice>,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::CreateProject {
            name: name.into(),
            folders,
            read_only,
            account,
        })
        .await
    }

    /// Renames `project`. Its Memory stays with it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn rename_project(
        &self,
        project: ProjectId,
        name: impl Into<String>,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::RenameProject {
            project,
            name: name.into(),
        })
        .await
    }

    /// Puts `project` just above `before` in the list of Projects, or below
    /// all of them with `None`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn place_project(
        &self,
        project: ProjectId,
        before: Option<ProjectId>,
    ) -> Result<(), ClientError> {
        self.done(Request::PlaceProject { project, before }).await
    }

    /// Deletes `project`. Its Tasks leave it and stay; its directory and
    /// Instructions go.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because an Automation runs in the Project.
    pub async fn delete_project(&self, project: ProjectId) -> Result<(), ClientError> {
        self.done(Request::DeleteProject { project }).await
    }

    /// Attaches the Folder at `path` to `project`, for every Task in it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn attach_project_folder(
        &self,
        project: ProjectId,
        path: impl Into<PathBuf>,
    ) -> Result<ProjectInfo, ClientError> {
        self.attach_project_folder_as(project, path, FolderMode::ReadAndWrite)
            .await
    }

    /// Attaches the Folder at `path` to `project` in `mode`: read and
    /// write, or read only for every Task in it (ADR 0093).
    ///
    /// # Errors
    ///
    /// The same as [`Client::attach_project_folder`].
    pub async fn attach_project_folder_as(
        &self,
        project: ProjectId,
        path: impl Into<PathBuf>,
        mode: FolderMode,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::AttachProjectFolder {
            project,
            path: path.into(),
            read_only: mode.is_read_only(),
        })
        .await
    }

    /// Detaches the Folder at `path` from `project`.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn detach_project_folder(
        &self,
        project: ProjectId,
        path: impl Into<PathBuf>,
    ) -> Result<ProjectInfo, ClientError> {
        self.project(Request::DetachProjectFolder {
            project,
            path: path.into(),
        })
        .await
    }

    /// Where `project`'s Instructions file is, made empty if it wasn't
    /// there, for the user to open in their editor.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn open_instructions(&self, project: ProjectId) -> Result<PathBuf, ClientError> {
        match self.request(Request::OpenInstructions { project }).await? {
            Response::Instructions { path } => Ok(path),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The start of `project`'s Instructions, for a preview. Makes no file:
    /// a Project without Instructions has an empty preview.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Project is gone.
    pub async fn preview_instructions(
        &self,
        project: ProjectId,
    ) -> Result<InstructionsPreview, ClientError> {
        match self
            .request(Request::PreviewInstructions { project })
            .await?
        {
            Response::InstructionsPreview { preview } => Ok(preview),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The files in `project`'s Memory.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Project is gone.
    pub async fn project_memory(&self, project: ProjectId) -> Result<ProjectMemory, ClientError> {
        match self.request(Request::ProjectMemory { project }).await? {
            Response::Memory { memory } => Ok(memory),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// The Outputs of every Task in `project`, each with its Task, the most
    /// recently changed first. Work files aren't among them.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Project is gone.
    pub async fn project_outputs(
        &self,
        project: ProjectId,
    ) -> Result<Vec<ProjectOutput>, ClientError> {
        match self.request(Request::ProjectOutputs { project }).await? {
            Response::ProjectOutputs { outputs } => Ok(outputs),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Where `task`'s Scratch and its Project's directory are, made if they
    /// weren't there, for the user to open in the file manager.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because the Task is gone.
    pub async fn task_directories(&self, task: TaskId) -> Result<TaskDirectories, ClientError> {
        match self.request(Request::TaskDirectories { task }).await? {
            Response::TaskDirectories { directories } => Ok(directories),
            _ => Err(ClientError::Unexpected),
        }
    }

    async fn project(&self, request: Request) -> Result<ProjectInfo, ClientError> {
        match self.request(request).await? {
            Response::Project { project } => Ok(project),
            _ => Err(ClientError::Unexpected),
        }
    }
}
