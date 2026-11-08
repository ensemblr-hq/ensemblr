//! Choosing a Task's Access level and its Grants, and what new Tasks start
//! with.

use std::path::PathBuf;

use concierge_core::{AccessLevel, ApprovalMode, Grant, Harness, ProjectId, TaskId};
use concierge_protocol::{
    GrantStatus, HarnessModels, ModelOption, NewTask, NewTaskDefaults, Request, Response, TaskInfo,
};

use super::Client;
use crate::error::ClientError;

/// What new Tasks start with, and the models Settings can offer for them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultsWithModels {
    /// The defaults.
    pub defaults: NewTaskDefaults,
    /// The models the latest `claude` offered, as the composer lists them.
    /// Empty until a `claude` has started.
    pub models: Vec<ModelOption>,
    /// The Harnesses installed on this Machine, so a picker can disable the
    /// others (ADR 0087).
    pub installed_harnesses: Vec<Harness>,
    /// The starred models, `<harness word>/<model>`, in the order starred
    /// (ADR 0144).
    pub starred_models: Vec<String>,
    /// Each installed Harness's models, as it last offered them.
    pub harness_models: Vec<HarnessModels>,
}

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
    /// ADR 0040). With nothing set, the Task starts at Full access and Ask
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
        self.create_task_on(None, access, approval_mode, project, folders, grants)
            .await
    }

    /// Starts a new Task like [`Client::create_task_holding`], on
    /// `harness`. `None` is the Harness the user last picked for a new
    /// Task, or Claude Code (ADR 0087).
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_holding`].
    pub async fn create_task_on(
        &self,
        harness: Option<Harness>,
        access: Option<AccessLevel>,
        approval_mode: Option<ApprovalMode>,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
        grants: Option<Vec<Grant>>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_from(NewTask {
            access,
            approval_mode,
            project,
            folders,
            grants,
            harness,
            ..NewTask::default()
        })
        .await
    }

    /// Makes a Task like [`Client::create_task_on`], with `read_only` naming
    /// the Folders it only reads: its own, or its Project's (ADR 0093).
    ///
    /// # Errors
    ///
    /// The same as [`Client::create_task_holding`].
    #[expect(
        clippy::too_many_arguments,
        reason = "the same arguments as `create_task_on`, plus the read-only Folders"
    )]
    pub async fn create_task_reading(
        &self,
        harness: Option<Harness>,
        access: Option<AccessLevel>,
        approval_mode: Option<ApprovalMode>,
        project: Option<ProjectId>,
        folders: Vec<PathBuf>,
        read_only: Vec<PathBuf>,
        grants: Option<Vec<Grant>>,
    ) -> Result<TaskInfo, ClientError> {
        self.create_task_from(NewTask {
            access,
            approval_mode,
            project,
            folders,
            read_only,
            grants,
            harness,
            account: None,
        })
        .await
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

    /// What a new Task starts with when its request leaves it out, and the
    /// models the latest `claude` offered.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn new_task_defaults(&self) -> Result<DefaultsWithModels, ClientError> {
        match self.request(Request::NewTaskDefaults).await? {
            Response::NewTaskDefaults {
                defaults,
                models,
                installed_harnesses,
                starred_models,
                harness_models,
            } => Ok(DefaultsWithModels {
                defaults,
                models,
                installed_harnesses,
                starred_models,
                harness_models,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Sets what a new Task starts with when its request leaves it out, and
    /// returns what the daemon stored with the models the latest `claude`
    /// offered (ADR 0040).
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// Grant `defaults.access` doesn't permit fails with
    /// [`FailureKind::GrantNeedsHigherAccess`](concierge_protocol::FailureKind::GrantNeedsHigherAccess),
    /// a level that needs a sandbox this machine can't run with
    /// [`FailureKind::SandboxUnavailable`](concierge_protocol::FailureKind::SandboxUnavailable),
    /// and a name that can't be a model with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn set_new_task_defaults(
        &self,
        defaults: NewTaskDefaults,
    ) -> Result<DefaultsWithModels, ClientError> {
        match self
            .request(Request::SetNewTaskDefaults { defaults })
            .await?
        {
            Response::NewTaskDefaults {
                defaults,
                models,
                installed_harnesses,
                starred_models,
                harness_models,
            } => Ok(DefaultsWithModels {
                defaults,
                models,
                installed_harnesses,
                starred_models,
                harness_models,
            }),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Stars `model` in the model picker, `<harness word>/<model>`, or
    /// takes its star off (ADR 0144); answers with the defaults and the
    /// stars as stored.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a
    /// model that isn't a Harness's fails with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn star_model(
        &self,
        model: String,
        starred: bool,
    ) -> Result<DefaultsWithModels, ClientError> {
        match self
            .request(Request::StarModel(concierge_protocol::StarModel {
                model,
                starred,
            }))
            .await?
        {
            Response::NewTaskDefaults {
                defaults,
                models,
                installed_harnesses,
                starred_models,
                harness_models,
            } => Ok(DefaultsWithModels {
                defaults,
                models,
                installed_harnesses,
                starred_models,
                harness_models,
            }),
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
