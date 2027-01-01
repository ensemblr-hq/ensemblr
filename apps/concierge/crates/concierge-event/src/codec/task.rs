//! A Task's events, its activity and its authors: how they are written down
//! and read back.

use super::{
    Corrupt, StoredAccess, StoredActivity, StoredAnsweredQuestion, StoredApprovalMode,
    StoredAskReason, StoredAuthor, StoredConnectorChoices, StoredEnsemblrProject,
    StoredFailureCause, StoredFolderMode, StoredNoticeRemedy, StoredOutputChange,
    StoredPermissionOutcome, StoredTask, StoredTaskEvent, corrupt, to_folder, to_harness,
    to_mapped_path, to_model, to_name, to_thinking_level,
};
use crate::event::{AnsweredQuestion, Author, NoticeRemedy, TaskActivity, TaskEvent};
use concierge_core::{
    AccountChoice, AccountId, EmailAddress, FailureCause, Output, ProjectId, SessionId, TaskId,
};
use uuid::Uuid;

impl StoredTaskEvent {
    pub(super) fn from_event(event: &TaskEvent) -> Self {
        let id = event.task().uuid();
        match event {
            TaskEvent::Created(task) => Self::Created {
                task: StoredTask::from_task(task),
            },
            TaskEvent::Renamed { title, .. } => Self::Renamed {
                task: id,
                title: title.as_str().to_owned(),
            },
            TaskEvent::Pinned { rank, .. } => Self::Pinned {
                task: id,
                rank: *rank,
            },
            TaskEvent::Unpinned { .. } => Self::Unpinned { task: id },
            TaskEvent::Placed { place, .. } => Self::Placed {
                task: id,
                place: *place,
            },
            TaskEvent::Moved { project, .. } => Self::Moved {
                task: id,
                project: project.map(ProjectId::uuid),
            },
            TaskEvent::FolderAttached { .. }
            | TaskEvent::FolderModeChanged { .. }
            | TaskEvent::FolderDetached { .. }
            | TaskEvent::FolderMapped { .. } => Self::from_folder_event(event, id),
            TaskEvent::AccessChanged { access, .. } => Self::AccessChanged {
                task: id,
                access: StoredAccess::from_access(*access),
            },
            TaskEvent::ApprovalModeChanged { approval_mode, .. } => Self::ApprovalModeChanged {
                task: id,
                approval_mode: StoredApprovalMode::from_mode(*approval_mode),
            },
            TaskEvent::ModelChanged { model, .. } => Self::ModelChanged {
                task: id,
                model: model.as_ref().map(|model| model.as_str().to_owned()),
            },
            TaskEvent::ThinkingLevelChanged { level, .. } => Self::ThinkingLevelChanged {
                task: id,
                level: level.map(|level| level.word().to_owned()),
            },
            TaskEvent::HarnessChanged {
                harness,
                model,
                level,
                ..
            } => Self::HarnessChanged {
                task: id,
                harness: harness.word().to_owned(),
                model: model.as_ref().map(|model| model.as_str().to_owned()),
                level: level.map(|level| level.word().to_owned()),
            },
            TaskEvent::AccountPicked { account, .. } => Self::AccountPicked {
                task: id,
                account: account.account().map(AccountId::uuid),
            },
            TaskEvent::SessionStarted { session, .. } => Self::SessionStarted {
                task: id,
                session: session.uuid(),
            },
            TaskEvent::ConnectorsChanged { choices, .. } => Self::ConnectorsChanged {
                task: id,
                choices: StoredConnectorChoices::from_choices(choices),
            },
            TaskEvent::EnsemblrProjectsSet { projects, .. } => Self::EnsemblrProjectsSet {
                task: id,
                projects: StoredEnsemblrProject::from_list(projects),
            },
            TaskEvent::Archived { .. }
            | TaskEvent::Unarchived { .. }
            | TaskEvent::Deleted { .. } => Self::from_lifecycle_event(event, id),
            TaskEvent::CollaboratorInvited { account, email, .. }
            | TaskEvent::CollaboratorRemoved { account, email, .. } => {
                Self::from_sharing_event(event, id, *account, email)
            }
        }
    }

    /// A change to the Folders of the Task `task`, as `event` says.
    fn from_folder_event(event: &TaskEvent, task: Uuid) -> Self {
        match event {
            TaskEvent::FolderAttached { folder, mode, .. } => Self::FolderAttached {
                task,
                folder: folder.path().to_owned(),
                mode: StoredFolderMode::from_mode(*mode),
            },
            TaskEvent::FolderModeChanged { folder, mode, .. } => Self::FolderModeChanged {
                task,
                folder: folder.path().to_owned(),
                mode: StoredFolderMode::from_mode(*mode),
            },
            TaskEvent::FolderMapped { folder, path, .. } => Self::FolderMapped {
                task,
                folder: folder.path().to_owned(),
                path: path.as_ref().map(|path| path.path().to_owned()),
            },
            TaskEvent::FolderDetached { folder, .. } => Self::FolderDetached {
                task,
                folder: folder.path().to_owned(),
            },
            // Only the Folder events above come here.
            _ => Self::Unknown,
        }
    }

    /// Archiving, unarchiving or deleting the Task `task`, as `event` says.
    fn from_lifecycle_event(event: &TaskEvent, task: Uuid) -> Self {
        match event {
            TaskEvent::Archived { .. } => Self::Archived { task },
            TaskEvent::Unarchived { .. } => Self::Unarchived { task },
            _ => Self::Deleted { task },
        }
    }

    /// An invitation or a removal (ADR 0086), as `event` says, of `account`
    /// known by `email`, in the Task `task`.
    fn from_sharing_event(
        event: &TaskEvent,
        task: Uuid,
        account: AccountId,
        email: &EmailAddress,
    ) -> Self {
        let (account, email) = (account.uuid(), email.as_str().to_owned());
        match event {
            TaskEvent::CollaboratorInvited { public_key, .. } => Self::CollaboratorInvited {
                task,
                account,
                email,
                public_key: public_key.clone(),
            },
            TaskEvent::CollaboratorRemoved { epoch, .. } => Self::CollaboratorRemoved {
                task,
                account,
                email,
                epoch: *epoch,
            },
            // Only the two events above come here.
            _ => Self::Unknown,
        }
    }

    pub(super) fn to_event(&self) -> Result<Option<TaskEvent>, Corrupt> {
        self.to_filing_event()
            .or_else(|| self.to_setting_event())
            .or_else(|| self.to_harness_event())
            .or_else(|| self.to_sharing_event())
            .transpose()
    }

    /// A change of the Task's Harness before its first message (ADR 0088).
    /// One naming a Harness this version doesn't know is corrupt, so it
    /// changes nothing.
    fn to_harness_event(&self) -> Option<Result<TaskEvent, Corrupt>> {
        let Self::HarnessChanged {
            task,
            harness,
            model,
            level,
        } = self
        else {
            return None;
        };
        Some(to_harness(Some(harness)).and_then(|harness| {
            Ok(TaskEvent::HarnessChanged {
                task: TaskId::from_uuid(*task),
                harness,
                model: to_model(model.as_deref())?,
                level: to_thinking_level(level.as_deref())?,
            })
        }))
    }

    /// The events about who shares the Task (ADR 0086).
    fn to_sharing_event(&self) -> Option<Result<TaskEvent, Corrupt>> {
        let task = |id: &Uuid| TaskId::from_uuid(*id);
        let email = |email: &str| EmailAddress::parse(email).map_err(corrupt);
        Some(match self {
            Self::CollaboratorInvited {
                task: id,
                account,
                email: address,
                public_key,
            } => email(address).map(|email| TaskEvent::CollaboratorInvited {
                task: task(id),
                account: AccountId::from_uuid(*account),
                email,
                public_key: public_key.clone(),
            }),
            Self::CollaboratorRemoved {
                task: id,
                account,
                email: address,
                epoch,
            } => email(address).map(|email| TaskEvent::CollaboratorRemoved {
                task: task(id),
                account: AccountId::from_uuid(*account),
                email,
                epoch: *epoch,
            }),
            _ => return None,
        })
    }

    /// The events about where a Task is filed and whether it is kept.
    fn to_filing_event(&self) -> Option<Result<TaskEvent, Corrupt>> {
        let task = |id: &Uuid| TaskId::from_uuid(*id);
        Some(match self {
            Self::Created { task } => task.to_task().map(TaskEvent::Created),
            Self::Renamed { task: id, title } => to_name(title).map(|title| TaskEvent::Renamed {
                task: task(id),
                title,
            }),
            Self::Pinned { task: id, rank } => Ok(TaskEvent::Pinned {
                task: task(id),
                rank: *rank,
            }),
            Self::Unpinned { task: id } => Ok(TaskEvent::Unpinned { task: task(id) }),
            Self::Placed { task: id, place } => Ok(TaskEvent::Placed {
                task: task(id),
                place: *place,
            }),
            Self::Moved { task: id, project } => Ok(TaskEvent::Moved {
                task: task(id),
                project: project.map(ProjectId::from_uuid),
            }),
            Self::AccountPicked { task: id, account } => Ok(TaskEvent::AccountPicked {
                task: task(id),
                account: AccountChoice::from(account.map(AccountId::from_uuid)),
            }),
            Self::Archived { task: id } => Ok(TaskEvent::Archived { task: task(id) }),
            Self::Unarchived { task: id } => Ok(TaskEvent::Unarchived { task: task(id) }),
            Self::Deleted { task: id } => Ok(TaskEvent::Deleted { task: task(id) }),
            _ => return None,
        })
    }

    /// The events about a Task's Folders, Access, model and Connectors.
    fn to_setting_event(&self) -> Option<Result<TaskEvent, Corrupt>> {
        let task = |id: &Uuid| TaskId::from_uuid(*id);
        Some(match self {
            Self::FolderAttached {
                task: id,
                folder,
                mode,
            } => to_folder(folder).map(|folder| TaskEvent::FolderAttached {
                task: task(id),
                folder,
                mode: mode.to_mode(),
            }),
            Self::FolderModeChanged {
                task: id,
                folder,
                mode,
            } => to_folder(folder).map(|folder| TaskEvent::FolderModeChanged {
                task: task(id),
                folder,
                mode: mode.to_mode(),
            }),
            Self::FolderDetached { task: id, folder } => {
                to_folder(folder).map(|folder| TaskEvent::FolderDetached {
                    task: task(id),
                    folder,
                })
            }
            Self::FolderMapped {
                task: id,
                folder,
                path,
            } => to_folder(folder).and_then(|folder| {
                Ok(TaskEvent::FolderMapped {
                    task: task(id),
                    folder,
                    path: to_mapped_path(path.as_deref())?,
                })
            }),
            Self::AccessChanged { task: id, access } => {
                access.to_access().map(|access| TaskEvent::AccessChanged {
                    task: task(id),
                    access,
                })
            }
            Self::ApprovalModeChanged {
                task: id,
                approval_mode,
            } => Ok(TaskEvent::ApprovalModeChanged {
                task: task(id),
                approval_mode: approval_mode.to_mode(),
            }),
            Self::ModelChanged { task: id, model } => {
                to_model(model.as_deref()).map(|model| TaskEvent::ModelChanged {
                    task: task(id),
                    model,
                })
            }
            Self::ThinkingLevelChanged { task: id, level } => to_thinking_level(level.as_deref())
                .map(|level| TaskEvent::ThinkingLevelChanged {
                    task: task(id),
                    level,
                }),
            Self::SessionStarted { task: id, session } => Ok(TaskEvent::SessionStarted {
                task: task(id),
                session: SessionId::from_uuid(*session),
            }),
            Self::ConnectorsChanged { task: id, choices } => Ok(TaskEvent::ConnectorsChanged {
                task: task(id),
                choices: choices.to_choices(),
            }),
            Self::EnsemblrProjectsSet { task: id, projects } => {
                StoredEnsemblrProject::to_list(projects).map(|projects| {
                    TaskEvent::EnsemblrProjectsSet {
                        task: task(id),
                        projects,
                    }
                })
            }
            Self::Created { .. }
            | Self::Renamed { .. }
            | Self::Pinned { .. }
            | Self::Unpinned { .. }
            | Self::Placed { .. }
            | Self::Moved { .. }
            | Self::AccountPicked { .. }
            | Self::HarnessChanged { .. }
            | Self::Archived { .. }
            | Self::Unarchived { .. }
            | Self::Deleted { .. }
            | Self::CollaboratorInvited { .. }
            | Self::CollaboratorRemoved { .. }
            | Self::Unknown => return None,
        })
    }
}

impl StoredActivity {
    /// The notice `text` in the Task `task`, with the `remedy` it offers and the
    /// `cause` of the failure it states.
    fn from_notice(
        task: Uuid,
        text: &str,
        remedy: Option<&NoticeRemedy>,
        cause: Option<&FailureCause>,
    ) -> Self {
        Self::Notice {
            task,
            text: text.to_owned(),
            remedy: remedy.map(StoredNoticeRemedy::from_remedy),
            cause: cause.map(StoredFailureCause::from_cause),
        }
    }

    /// The `questions` the call `call` asked in the Task `task`, with their
    /// answers, or `declined`.
    fn from_answered(
        task: Uuid,
        call: Option<&str>,
        questions: &[AnsweredQuestion],
        declined: bool,
    ) -> Self {
        Self::QuestionsAnswered {
            task,
            call: call.map(str::to_owned),
            questions: StoredAnsweredQuestion::from_questions(questions),
            declined,
        }
    }

    /// `activity` as the log stores it.
    pub(super) fn from_activity(activity: &TaskActivity) -> Self {
        let task = activity.task().uuid();
        match activity {
            TaskActivity::Message {
                author,
                text,
                attachments,
                mentions,
                subagent,
                ..
            } => Self::Message {
                task,
                author: StoredAuthor::from_author(*author),
                text: text.clone(),
                attachments: attachments.clone(),
                mentions: mentions.clone(),
                subagent: subagent.clone(),
            },
            TaskActivity::ToolCalled {
                call,
                tool,
                input,
                subagent,
                ..
            } => Self::ToolCalled {
                task,
                call: call.clone(),
                tool: tool.clone(),
                input: input.clone(),
                subagent: subagent.clone(),
            },
            TaskActivity::ToolFinished {
                call,
                output,
                failed,
                refused,
                subagent,
                cause,
                ..
            } => Self::ToolFinished {
                task,
                call: call.clone(),
                output: output.clone(),
                failed: *failed,
                refused: *refused,
                subagent: subagent.clone(),
                cause: cause.as_ref().map(StoredFailureCause::from_cause),
            },
            TaskActivity::OutputRecorded { output, .. } => Self::OutputRecorded {
                task,
                path: output.path().to_owned(),
                change: StoredOutputChange::from_change(output.change()),
            },
            TaskActivity::Notice {
                text,
                remedy,
                cause,
                ..
            } => Self::from_notice(task, text, remedy.as_ref(), cause.as_ref()),
            TaskActivity::CommandOutput { command, text, .. } => Self::CommandOutput {
                task,
                command: command.clone(),
                text: text.clone(),
            },
            TaskActivity::QuestionsAnswered {
                call,
                questions,
                declined,
                ..
            } => Self::from_answered(task, call.as_deref(), questions, *declined),
            TaskActivity::AgentStarted {
                call,
                harness,
                model,
                description,
                ..
            } => Self::from_agent_started(task, call, *harness, model.as_deref(), description),
            TaskActivity::PermissionAsked {
                call,
                tool,
                reason,
                trigger,
                deleter,
                outcome,
                subagent,
                ..
            } => Self::PermissionAsked {
                task,
                call: call.clone(),
                tool: tool.clone(),
                reason: StoredAskReason::from_reason(*reason),
                trigger: trigger.clone(),
                deleter: deleter.clone(),
                outcome: StoredPermissionOutcome::from_outcome(*outcome),
                subagent: subagent.clone(),
            },
        }
    }

    /// The activity this stands for, or `None` for a kind this version doesn't
    /// know.
    ///
    /// # Errors
    ///
    /// [`Corrupt`] when a value in it can't be read.
    pub(super) fn to_activity(&self) -> Result<Option<TaskActivity>, Corrupt> {
        let task = |id: &Uuid| TaskId::from_uuid(*id);
        Ok(Some(match self {
            Self::Message {
                task: id,
                author,
                text,
                attachments,
                mentions,
                subagent,
            } => TaskActivity::Message {
                task: task(id),
                author: author.to_author(),
                text: text.clone(),
                attachments: attachments.clone(),
                mentions: mentions.clone(),
                subagent: subagent.clone(),
            },
            Self::ToolCalled {
                task: id,
                call,
                tool,
                input,
                subagent,
            } => TaskActivity::ToolCalled {
                task: task(id),
                call: call.clone(),
                tool: tool.clone(),
                input: input.clone(),
                subagent: subagent.clone(),
            },
            Self::ToolFinished {
                task: id,
                call,
                output,
                failed,
                refused,
                subagent,
                cause,
            } => TaskActivity::ToolFinished {
                task: task(id),
                call: call.clone(),
                output: output.clone(),
                failed: *failed,
                refused: *refused,
                subagent: subagent.clone(),
                cause: cause.as_ref().map(StoredFailureCause::to_cause),
            },
            Self::OutputRecorded {
                task: id,
                path,
                change,
            } => TaskActivity::OutputRecorded {
                task: task(id),
                output: Output::new(path.clone(), change.to_change()).map_err(corrupt)?,
            },
            Self::Notice {
                task: id,
                text,
                remedy,
                cause,
            } => TaskActivity::Notice {
                task: task(id),
                text: text.clone(),
                remedy: remedy.as_ref().and_then(StoredNoticeRemedy::to_remedy),
                cause: cause.as_ref().map(StoredFailureCause::to_cause),
            },
            Self::CommandOutput {
                task: id,
                command,
                text,
            } => TaskActivity::CommandOutput {
                task: task(id),
                command: command.clone(),
                text: text.clone(),
            },
            Self::QuestionsAnswered {
                task: id,
                call,
                questions,
                declined,
            } => TaskActivity::QuestionsAnswered {
                task: task(id),
                call: call.clone(),
                questions: questions
                    .iter()
                    .map(StoredAnsweredQuestion::to_question)
                    .collect(),
                declined: *declined,
            },
            Self::AgentStarted { .. } => return Ok(self.to_agent_started()),
            Self::PermissionAsked { .. } => return Ok(self.to_permission_asked()),
            Self::Unknown => return Ok(None),
        }))
    }
}

impl StoredAuthor {
    pub(super) fn from_author(author: Author) -> Self {
        match author {
            Author::User => Self::User,
            Author::Claude => Self::Claude,
        }
    }

    pub(super) fn to_author(self) -> Author {
        match self {
            Self::User => Author::User,
            Self::Claude => Author::Claude,
        }
    }
}
