//! Every kind of event has a fixture, and the envelope keeps a Task as its
//! Subject.

use std::collections::BTreeSet;

use concierge_core::{MachineId, TaskId};
use uuid::Uuid;

use crate::event::{
    AutomationEvent, Event, FilesEvent, ProjectEvent, Replicated, SkillEvent, TaskActivity,
    TaskEvent,
};
use crate::{EventId, Hlc};

/// Every kind of event, as `group/kind`.
const KINDS: [&str; 55] = [
    "project/created",
    "project/renamed",
    "project/folder_attached",
    "project/folder_mode_changed",
    "project/folder_detached",
    "project/placed",
    "project/deleted",
    "project/connectors_changed",
    "project/folder_mapped",
    "project/ensemblr_projects_set",
    "task/created",
    "task/renamed",
    "task/pinned",
    "task/unpinned",
    "task/placed",
    "task/moved",
    "task/folder_attached",
    "task/folder_mode_changed",
    "task/folder_detached",
    "task/folder_mapped",
    "task/access_changed",
    "task/approval_mode_changed",
    "task/model_changed",
    "task/thinking_level_changed",
    "task/harness_changed",
    "task/account_picked",
    "task/session_started",
    "task/connectors_changed",
    "task/ensemblr_projects_set",
    "task/archived",
    "task/unarchived",
    "task/deleted",
    "task/collaborator_invited",
    "task/collaborator_removed",
    "activity/message",
    "activity/tool_called",
    "activity/tool_finished",
    "activity/output_recorded",
    "activity/notice",
    "activity/command_output",
    "activity/agent_started",
    "activity/questions_answered",
    "activity/permission_asked",
    "automation/saved",
    "automation/deleted",
    "automation/placed",
    "automation/connectors_changed",
    "automation/run_started",
    "automation/run_ended",
    "skill/saved",
    "skill/enabled",
    "skill/deleted",
    "files/scratch_stored",
    "files/session_stored",
    "files/project_file_stored",
];

/// The kind of `event`. With no wildcard arm, a new kind doesn't compile
/// until it is named here and in [`KINDS`], and
/// `every_kind_of_event_has_a_fixture` fails until
/// `tests/support/every_variant.rs` has one of it.
fn kind(event: &Event) -> &'static str {
    match event {
        Event::Project(event) => project_kind(event),
        Event::Task(event) => task_kind(event),
        Event::Activity(activity) => activity_kind(activity),
        Event::Automation(event) => match event {
            AutomationEvent::Saved(_) => "automation/saved",
            AutomationEvent::Deleted { .. } => "automation/deleted",
            AutomationEvent::Placed { .. } => "automation/placed",
            AutomationEvent::ConnectorsChanged { .. } => "automation/connectors_changed",
            AutomationEvent::RunStarted(_) => "automation/run_started",
            AutomationEvent::RunEnded { .. } => "automation/run_ended",
        },
        Event::Skill(event) => match event {
            SkillEvent::Saved(_) => "skill/saved",
            SkillEvent::Enabled { .. } => "skill/enabled",
            SkillEvent::Deleted { .. } => "skill/deleted",
        },
        Event::Files(event) => match event {
            FilesEvent::ScratchStored { .. } => "files/scratch_stored",
            FilesEvent::SessionStored { .. } => "files/session_stored",
            FilesEvent::ProjectFileStored { .. } => "files/project_file_stored",
        },
    }
}

const fn project_kind(event: &ProjectEvent) -> &'static str {
    match event {
        ProjectEvent::Created(_) => "project/created",
        ProjectEvent::Renamed { .. } => "project/renamed",
        ProjectEvent::FolderAttached { .. } => "project/folder_attached",
        ProjectEvent::FolderModeChanged { .. } => "project/folder_mode_changed",
        ProjectEvent::FolderDetached { .. } => "project/folder_detached",
        ProjectEvent::Placed { .. } => "project/placed",
        ProjectEvent::Deleted { .. } => "project/deleted",
        ProjectEvent::ConnectorsChanged { .. } => "project/connectors_changed",
        ProjectEvent::FolderMapped { .. } => "project/folder_mapped",
        ProjectEvent::EnsemblrProjectsSet { .. } => "project/ensemblr_projects_set",
    }
}

const fn task_kind(event: &TaskEvent) -> &'static str {
    match event {
        TaskEvent::Created(_) => "task/created",
        TaskEvent::Renamed { .. } => "task/renamed",
        TaskEvent::Pinned { .. } => "task/pinned",
        TaskEvent::Unpinned { .. } => "task/unpinned",
        TaskEvent::Placed { .. } => "task/placed",
        TaskEvent::Moved { .. } => "task/moved",
        TaskEvent::FolderAttached { .. } => "task/folder_attached",
        TaskEvent::FolderModeChanged { .. } => "task/folder_mode_changed",
        TaskEvent::FolderDetached { .. } => "task/folder_detached",
        TaskEvent::FolderMapped { .. } => "task/folder_mapped",
        TaskEvent::AccessChanged { .. } => "task/access_changed",
        TaskEvent::ApprovalModeChanged { .. } => "task/approval_mode_changed",
        TaskEvent::ModelChanged { .. } => "task/model_changed",
        TaskEvent::ThinkingLevelChanged { .. } => "task/thinking_level_changed",
        TaskEvent::HarnessChanged { .. } => "task/harness_changed",
        TaskEvent::AccountPicked { .. } => "task/account_picked",
        TaskEvent::SessionStarted { .. } => "task/session_started",
        TaskEvent::ConnectorsChanged { .. } => "task/connectors_changed",
        TaskEvent::EnsemblrProjectsSet { .. } => "task/ensemblr_projects_set",
        TaskEvent::Archived { .. } => "task/archived",
        TaskEvent::Unarchived { .. } => "task/unarchived",
        TaskEvent::Deleted { .. } => "task/deleted",
        TaskEvent::CollaboratorInvited { .. } => "task/collaborator_invited",
        TaskEvent::CollaboratorRemoved { .. } => "task/collaborator_removed",
    }
}

const fn activity_kind(activity: &TaskActivity) -> &'static str {
    match activity {
        TaskActivity::Message { .. } => "activity/message",
        TaskActivity::ToolCalled { .. } => "activity/tool_called",
        TaskActivity::ToolFinished { .. } => "activity/tool_finished",
        TaskActivity::OutputRecorded { .. } => "activity/output_recorded",
        TaskActivity::Notice { .. } => "activity/notice",
        TaskActivity::CommandOutput { .. } => "activity/command_output",
        TaskActivity::AgentStarted { .. } => "activity/agent_started",
        TaskActivity::QuestionsAnswered { .. } => "activity/questions_answered",
        TaskActivity::PermissionAsked { .. } => "activity/permission_asked",
    }
}

#[test]
fn concierges_envelope_keeps_only_a_task_as_its_subject() {
    let id = EventId {
        machine: MachineId::from_uuid(Uuid::from_u128(1)),
        sequence: 2,
    };
    let task = TaskId::from_uuid(Uuid::from_u128(3));
    let replicated = Replicated {
        id,
        at: Hlc::new(4, 0),
        task: Some(task),
        payload: "{}".to_owned(),
    };
    let shared = ensemblr_event::Recorded::from(replicated.clone());
    let elsewhere = ensemblr_event::Recorded {
        subject: Some(ensemblr_event::Subject {
            kind: ensemblr_event::SubjectKind::new("concierge/project"),
            id: Uuid::from_u128(5),
        }),
        ..shared.clone()
    };

    assert_eq!(shared.subject, Some(crate::subject::task(task)));
    assert_eq!(Replicated::try_from(shared), Ok(replicated));
    assert!(Replicated::try_from(elsewhere).is_err());
}

#[test]
fn every_kind_of_event_has_a_fixture() {
    let fixtures: BTreeSet<&str> = crate::every_variant::every_variant()
        .iter()
        .map(|(_, event)| kind(event))
        .collect();

    assert_eq!(fixtures, KINDS.into_iter().collect());
}
