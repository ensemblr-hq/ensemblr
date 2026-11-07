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

/// What a phase 11 command is called in every menu.
pub(crate) const fn label(id: AgentCommand) -> &'static str {
    match id {
        AgentCommand::TogglePlanMode => "Plan Mode",
        AgentCommand::ToggleAfkMode => "AFK",
        AgentCommand::ApprovePlan => "Approve Plan",
        AgentCommand::RefinePlan => "Refine Plan",
        AgentCommand::HandOffPlan => "Hand Off Plan…",
        AgentCommand::OpenPlan => "Open Plan",
        AgentCommand::RestoreCheckpoint => "Restore Checkpoint…",
        AgentCommand::AttachFolder => "Attach Folder…",
        AgentCommand::LinkDirectory => "Link Directory…",
        AgentCommand::ShowComputeQueue => "Show Compute Queue",
    }
}

/// What a phase 11 request's failure says, in a toast: one arm per code.
pub(crate) fn failure(failure: &AgentFailure) -> String {
    match failure {
        AgentFailure::PlanReviewPending { .. } => {
            "A plan is waiting for your review. Approve, refine or hand it off first.".to_owned()
        }
        AgentFailure::NotPlanning { .. } => "This chat isn't in Plan Mode.".to_owned(),
        AgentFailure::NoPendingPlan { .. } => "No plan is waiting for review.".to_owned(),
        AgentFailure::PlanTooLong { limit } => {
            format!("The plan is too long: {limit} characters at most.")
        }
        AgentFailure::PlanWriteFailed => {
            "The plan couldn't be saved. The last version is kept.".to_owned()
        }
        AgentFailure::CheckpointNotFound { .. } => {
            "That checkpoint is gone: it was pruned or never taken.".to_owned()
        }
        AgentFailure::TurnsRunning { running } => format!(
            "{running} {} in this workspace. Wait for {} to finish, or stop {}.",
            if *running == 1 {
                "agent is working"
            } else {
                "agents are working"
            },
            if *running == 1 { "it" } else { "them" },
            if *running == 1 { "it" } else { "them" },
        ),
        AgentFailure::CheckpointFailed => "The checkpoint couldn't be read or restored.".to_owned(),
        AgentFailure::LinkedDirectoryInvalid { path, reason } => {
            format!(
                "{} can't be linked: {}",
                path.display(),
                link_problem(*reason)
            )
        }
        AgentFailure::TooManyLinkedDirectories { limit } => {
            format!("A chat can link {limit} directories at most.")
        }
        AgentFailure::UnknownJob { .. } => "That job has already left the queue.".to_owned(),
        AgentFailure::ConnectorLocked { server } => {
            format!("{server} can't be set in this Session.")
        }
    }
}

/// Why a directory can't be linked, as the end of a sentence.
const fn link_problem(problem: LinkProblem) -> &'static str {
    match problem {
        LinkProblem::NotAbsolute => "it isn't a full path.",
        LinkProblem::Missing => "nothing is there.",
        LinkProblem::NotDirectory => "it isn't a folder.",
        LinkProblem::Root => "it's the whole disk.",
        LinkProblem::InsideWorkspace => {
            "it's inside this workspace, which the agent reads already."
        }
    }
}
