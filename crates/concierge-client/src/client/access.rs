//! Choosing a Task's Access level and its Grants, and what new Tasks start
//! with.

use std::path::PathBuf;

use concierge_core::{AccessLevel, ApprovalMode, Grant, ProjectId, TaskId};
use concierge_protocol::{GrantStatus, NewTaskDefaults, Request, Response, TaskInfo};

use super::Client;
use crate::error::ClientError;

// Choosing a Task's Access level.
impl Client {
    /// Starts a new Task at `access`, in `project` if one is given, with
    /// `folders` attached and no Grants. Its `claude` starts with the first
    /// message.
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
            Some(Vec::new()),
        )
        .await
    }

    /// Starts a new Task with the defaults for new Tasks, in `project` if
    /// one is given, with `folders` attached: the Access level, Approval
    /// mode and Grants set in Settings, or the level and mode the user last
    /// switched a Task to while the defaults follow that (ADR 0032,
    /// ADR 0036). With nothing set, the Task starts at Full access and Ask
    /// with no Grants.
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_at`].
    pub async fn create_task_with_defaults(
        &self,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_holding(None, None, project, folders, None)
            .await
    }

    /// Starts a new Task like [`Client::create_task_at`], with `grants`
    /// switched on from the start. Anything left `None` is the default for
    /// new Tasks, as with [`Client::create_task_with_defaults`]; default
    /// Grants the Task's Access level doesn't permit are left off.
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
        grants: Option<Vec<Grant>>,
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

    /// What a new Task starts with when its request leaves it out.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn new_task_defaults(&self) -> Result<NewTaskDefaults, ClientError> {
        match self.request(Request::NewTaskDefaults).await? {
            Response::NewTaskDefaults { defaults } => Ok(defaults),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sets what a new Task starts with when its request leaves it out, and
    /// returns what the daemon stored (ADR 0036).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// Grant `defaults.access` doesn't permit fails with
    /// [`FailureKind::GrantNeedsHigherAccess`](concierge_protocol::FailureKind::GrantNeedsHigherAccess),
    /// a level that needs a sandbox this machine can't run with
    /// [`FailureKind::SandboxUnavailable`](concierge_protocol::FailureKind::SandboxUnavailable),
    /// and a request from a Task's own process with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn set_new_task_defaults(
        &self,
        defaults: NewTaskDefaults,
    ) -> Result<NewTaskDefaults, ClientError> {
        match self
            .request(Request::SetNewTaskDefaults { defaults })
            .await?
        {
            Response::NewTaskDefaults { defaults } => Ok(defaults),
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
