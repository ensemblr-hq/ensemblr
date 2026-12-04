//! What waits while a Workspace is being archived, restored, deleted or
//! made (`model::work_state`): the commands that would change it, start
//! its agents, terminals or scripts, or touch its pull request. Reading,
//! moving it on the Board and stopping what runs stay live.

use super::agent::AgentCommand;
use super::environments::EnvironmentCommand;
use super::review::ReviewCommand;
use super::terminals::TerminalCommand;
use super::{Availability, CommandId, Ctx, DisabledReason};

/// `id` disabled while a Workspace it acts on is busy; `None` when that
/// isn't the case, and the tables decide. Lock acts on archived ones, the
/// rest on the selected one.
pub(super) fn waits(id: CommandId, ctx: &Ctx) -> Option<Availability> {
    let acts_on = if id == CommandId::LockWorkspace {
        ctx.ticked.as_slice()
    } else {
        ctx.selected.as_slice()
    };
    let busy = acts_on
        .iter()
        .find_map(|workspace| ctx.busy.get(workspace))?;
    waits_while_busy(id).then_some(Availability::Disabled(DisabledReason::Busy(*busy)))
}

/// Whether `id` waits while its Workspace is busy.
const fn waits_while_busy(id: CommandId) -> bool {
    matches!(
        id,
        CommandId::RenameWorkspace
            | CommandId::ChangeBaseBranch
            | CommandId::ArchiveWorkspace
            | CommandId::RestoreWorkspace
            | CommandId::DeleteWorkspace
            | CommandId::LockWorkspace
            | CommandId::Environment(EnvironmentCommand::MoveTo)
            | CommandId::Terminal(
                TerminalCommand::NewTerminal
                    | TerminalCommand::RunOrStopDefaultScript
                    | TerminalCommand::RestartRunScript
                    | TerminalCommand::RunSetupScript,
            )
            | CommandId::Review(
                ReviewCommand::PushBranch
                    | ReviewCommand::CommitAndPush
                    | ReviewCommand::CreateOrUpdatePr
                    | ReviewCommand::CreateDraftPr
                    | ReviewCommand::CreatePrManually
                    | ReviewCommand::MarkPrReady
                    | ReviewCommand::MergePr
                    | ReviewCommand::ResolveConflicts
                    | ReviewCommand::FixErrors
                    | ReviewCommand::ReviewChanges
                    | ReviewCommand::DiscardAllUncommitted
                    | ReviewCommand::DiscardFile
                    | ReviewCommand::AddAllCommentsToChat,
            )
            | CommandId::Agent(
                AgentCommand::ApprovePlan
                    | AgentCommand::RefinePlan
                    | AgentCommand::HandOffPlan
                    | AgentCommand::RestoreCheckpoint,
            )
    )
}

#[cfg(test)]
mod tests {
    use super::super::environments::EnvironmentCommand;
    use super::super::review::ReviewCommand;
    use super::super::terminals::TerminalCommand;
    use super::super::{Availability, CommandId, Ctx, DisabledReason, availability};
    use crate::model::work_state::Busy;
    use crate::model::workspaces::testing::workspace_id;
    use crate::state::app::AppState;
    use crate::state::layout::SavedLayout;

    /// A connected context acting on Workspace 1, live and archived commands
    /// alike, with it `busy`.
    fn on(busy: Option<Busy>) -> Ctx {
        let ctx = Ctx::for_model_test(&AppState::offline(), &SavedLayout::default(), true)
            .for_archived(workspace_id(1));
        Ctx {
            connected: true,
            busy: busy
                .map(|busy| (workspace_id(1), busy))
                .into_iter()
                .collect(),
            ..ctx
        }
    }

    #[test]
    fn a_busy_workspace_s_commands_wait_and_say_why() {
        let archiving = on(Some(Busy::Archiving));
        for id in [
            CommandId::ArchiveWorkspace,
            CommandId::RenameWorkspace,
            CommandId::Terminal(TerminalCommand::NewTerminal),
            CommandId::Review(ReviewCommand::MergePr),
            CommandId::Environment(EnvironmentCommand::MoveTo),
        ] {
            assert_eq!(
                availability(id, &archiving),
                Availability::Disabled(DisabledReason::Busy(Busy::Archiving)),
                "{id:?}"
            );
        }
        // Moving it, copying its branch and stopping what runs don't wait.
        for id in [
            CommandId::CopyBranchName,
            CommandId::PinWorkspace,
            CommandId::Terminal(TerminalCommand::StopRunScript),
        ] {
            assert!(
                !matches!(
                    availability(id, &archiving),
                    Availability::Disabled(DisabledReason::Busy(_))
                ),
                "{id:?}"
            );
        }
    }

    #[test]
    fn another_workspace_or_a_settled_one_does_not_wait() {
        assert!(availability(CommandId::ArchiveWorkspace, &on(None)).is_live());
        let other = on(Some(Busy::Deleting)).for_workspace(workspace_id(2));
        assert!(availability(CommandId::ArchiveWorkspace, &other).is_live());
    }
}
