//! Choosing a Task's Access level and its Grants.

use std::path::PathBuf;

use concierge_core::{AccessLevel, ApprovalMode, Grant, ProjectId, TaskId};
use concierge_protocol::{GrantStatus, Request, Response, TaskInfo};

use super::Client;
use crate::error::ClientError;

// Choosing a Task's Access level.
impl Client {
    /// Starts a new Task at `access`, in `project` if one is given, with
    /// `folders` attached. Its `claude` starts with the first message.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses, for
    /// example because there's no such Project, a Folder isn't a directory,
    /// or `access` needs a sandbox this machine can't run.
    pub async fn create_task_at(
        &self,
        access: AccessLevel,
        approval_mode: ApprovalMode,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_holding(
            Some(access),
            Some(approval_mode),
            project,
            folders,
            Vec::new(),
        )
        .await
    }

    /// Starts a new Task with the Access level and Approval mode the user
    /// last switched a Task to, in `project` if one is given, with
    /// `folders` attached. The daemon remembers them; with nothing
    /// remembered, the Task starts at Full access and Ask (ADR 0032).
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_at`].
    pub async fn create_task_with_defaults(
        &self,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_holding(None, None, project, folders, Vec::new())
            .await
    }

    /// Starts a new Task like [`Client::create_task_at`], with `grants`
    /// switched on from the start. An Access level or Approval mode left
    /// `None` is the one the user last chose, as with
    /// [`Client::create_task_with_defaults`].
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_at`], and a Grant that the Access
    /// level doesn't permit fails with
    /// [`FailureKind::GrantNeedsHigherAccess`](concierge_protocol::FailureKind::GrantNeedsHigherAccess).
    pub async fn create_task_holding(
        &self,
        access: Option<AccessLevel>,
        approval_mode: Option<ApprovalMode>,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
        grants: Vec<Grant>,
    ) -> Result<TaskInfo, ClientError> {
        match self
            .request(Request::CreateTask {
                access,
                approval_mode,
                project,
                folders,
                grants,
            })
            .await?
        {
            Response::Task { task } => Ok(task),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Switches `grant` on or off for `task`. Its `claude` stops, and the
    /// next message starts it again with the new Grants, resuming the same
    /// Claude Code session.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// Grant the Task's Access level doesn't permit fails with
    /// [`FailureKind::GrantNeedsHigherAccess`](concierge_protocol::FailureKind::GrantNeedsHigherAccess).
    pub async fn set_grant(
        &self,
        task: TaskId,
        grant: Grant,
        enabled: bool,
    ) -> Result<(), ClientError> {
        self.done(Request::SetGrant {
            task,
            grant,
            enabled,
        })
        .await
    }

    /// Whether each Grant can work on this machine.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses. A
    /// Grant that can't work here is an `Ok` answer.
    pub async fn check_grants(&self) -> Result<Vec<GrantStatus>, ClientError> {
        match self.request(Request::CheckGrants).await? {
            Response::Grants { statuses } => Ok(statuses),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Changes `task`'s Access level. Its `claude` stops, and the next
    /// message starts it again at the new level, resuming the same Claude
    /// Code session.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn set_access_level(
        &self,
        task: TaskId,
        access: AccessLevel,
    ) -> Result<(), ClientError> {
        self.done(Request::SetAccessLevel { task, access }).await
    }
}
