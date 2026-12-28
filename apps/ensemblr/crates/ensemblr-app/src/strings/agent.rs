//! Phase 11's words (ADR 0115): the commands' labels and what each `agent`
//! failure code says, the lead's; Builder A's words for the toggles, the
//! review bar, the Plan card and the queue's panel are in `modes`, Builder
//! C's for chips, the linked row, the checkpoint picker and the restore
//! dialog in `files`.

pub(crate) mod connectors;
pub(crate) mod files;
pub(crate) mod modes;

use ensemblr_client::AgentFailure;
use ensemblr_core::links::LinkProblem;

use crate::command::agent::AgentCommand;
use crate::strings::chat::composer::QUEUED_GONE;
use crate::strings::{tr, tr_with};

/// What a phase 11 command is called in every menu.
pub(crate) fn label(id: AgentCommand) -> &'static str {
    match id {
        AgentCommand::TogglePlanMode => tr("agent-label-toggle-plan-mode"),
        AgentCommand::ToggleAfkMode => tr("agent-label-toggle-afk-mode"),
        AgentCommand::ApprovePlan => tr("agent-label-approve-plan"),
        AgentCommand::RefinePlan => tr("agent-label-refine-plan"),
        AgentCommand::HandOffPlan => tr("agent-label-hand-off-plan"),
        AgentCommand::OpenPlan => tr("agent-label-open-plan"),
        AgentCommand::RestoreCheckpoint => tr("agent-label-restore-checkpoint"),
        AgentCommand::AttachFolder => tr("agent-label-attach-folder"),
        AgentCommand::LinkDirectory => tr("agent-label-link-directory"),
        AgentCommand::ShowComputeQueue => tr("agent-label-show-compute-queue"),
    }
}

/// What a phase 11 request's failure says, in a toast: one arm per code.
pub(crate) fn failure(failure: &AgentFailure) -> String {
    match failure {
        AgentFailure::PlanToolDisconnected { .. } => {
            tr("agent-failure-plan-tool-disconnected").to_owned()
        }
        AgentFailure::QueuedMessageTaken { .. } => QUEUED_GONE.to_string(),
        AgentFailure::PlanReviewPending { .. } => {
            tr("agent-failure-plan-review-pending").to_owned()
        }
        AgentFailure::NotPlanning { .. } => tr("agent-failure-not-planning").to_owned(),
        AgentFailure::NoPendingPlan { .. } => tr("agent-failure-no-pending-plan").to_owned(),
        AgentFailure::PlanTooLong { limit } => {
            tr_with("agent-failure-plan-too-long", &[("limit", (*limit).into())])
        }
        AgentFailure::PlanWriteFailed => tr("agent-failure-plan-write-failed").to_owned(),
        AgentFailure::CheckpointNotFound { .. } => {
            tr("agent-failure-checkpoint-not-found").to_owned()
        }
        AgentFailure::TurnsRunning { running } => tr_with(
            "agent-failure-turns-running",
            &[("running", (*running).into())],
        ),
        AgentFailure::CheckpointFailed => tr("agent-failure-checkpoint-failed").to_owned(),
        AgentFailure::LinkedDirectoryInvalid { path, reason } => {
            linked_directory_invalid(&path.display().to_string(), *reason)
        }
        AgentFailure::TooManyLinkedDirectories { limit } => tr_with(
            "agent-failure-too-many-linked-directories",
            &[("limit", (*limit).into())],
        ),
        AgentFailure::UnknownJob { .. } => tr("agent-failure-unknown-job").to_owned(),
        AgentFailure::ConnectorLocked { server } => tr_with(
            "agent-failure-connector-locked",
            &[("server", server.into())],
        ),
    }
}

/// Why `path` can't be linked, as one sentence.
fn linked_directory_invalid(path: &str, problem: LinkProblem) -> String {
    let args = [("path", path.into())];
    match problem {
        LinkProblem::NotAbsolute => tr_with("agent-failure-linked-directory-not-absolute", &args),
        LinkProblem::Missing => tr_with("agent-failure-linked-directory-missing", &args),
        LinkProblem::NotDirectory => tr_with("agent-failure-linked-directory-not-directory", &args),
        LinkProblem::Root => tr_with("agent-failure-linked-directory-root", &args),
        LinkProblem::InsideWorkspace => {
            tr_with("agent-failure-linked-directory-inside-workspace", &args)
        }
    }
}
