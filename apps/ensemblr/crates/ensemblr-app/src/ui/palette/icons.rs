//! The icon each palette command shows beside its name (ADR 0212). It is
//! keyed by the command's id, never by its label, so it survives the
//! label's translation.

use gpui::assets::IconName as Lucide;

use ensemblr_core::setup::SettingsPane;

use crate::command::{
    CommandId, activity, agent, chat, cutover, environments, fixes, integrations, linear_script,
    review, settings, terminals, worktrees,
};

/// The commands that take each icon: the verb a command opens with, then
/// what it acts on. A command listed nowhere takes a window's.
const COMMAND_ICONS: &[(&[CommandId], Lucide)] = &[
    (
        &[
            CommandId::OpenAtLogin,
            CommandId::ShowMainWindow,
            CommandId::OpenProject,
            CommandId::OpenWorkspace,
            CommandId::Review(review::ReviewCommand::OpenDiff),
            CommandId::Review(review::ReviewCommand::OpenFile),
            CommandId::Review(review::ReviewCommand::KeepPreviewTabOpen),
            CommandId::Review(review::ReviewCommand::OpenOnGithub),
            CommandId::Settings(settings::SettingsCommand::OpenGithubProject),
            CommandId::Settings(settings::SettingsCommand::OpenGitlabProject),
            CommandId::Settings(settings::SettingsCommand::OpenInPrimary),
            CommandId::Settings(settings::SettingsCommand::OpenConfigFile),
            CommandId::Settings(settings::SettingsCommand::OpenInMenu),
            CommandId::Agent(agent::AgentCommand::OpenPlan),
            CommandId::Integrations(integrations::IntegrationsCommand::OpenIssue),
            CommandId::Integrations(integrations::IntegrationsCommand::OpenLinkedIssue),
            CommandId::Worktree(worktrees::WorktreeCommand::OpenTerminal),
        ],
        Lucide::ExternalLink,
    ),
    (&[CommandId::HideApp, CommandId::HideOthers], Lucide::EyeOff),
    (
        &[
            CommandId::ShowAll,
            CommandId::Review(review::ReviewCommand::ToggleHiddenChars),
            CommandId::Review(review::ReviewCommand::ToggleFileMode),
            CommandId::Review(review::ReviewCommand::ToggleMarkdownSource),
            CommandId::Agent(agent::AgentCommand::ShowComputeQueue),
            CommandId::Activity(activity::ActivityCommand::Background),
        ],
        Lucide::Eye,
    ),
    (
        &[
            CommandId::StopAllAndQuit,
            CommandId::Terminal(terminals::TerminalCommand::StopRunScript),
            CommandId::ChatTab(chat::ChatTabCommand::Stop),
            CommandId::Fixes(fixes::FixCommand::StopRuns),
        ],
        Lucide::Square,
    ),
    (
        &[
            CommandId::NewWorkspace,
            CommandId::CreateWorkspaceFrom,
            CommandId::Terminal(terminals::TerminalCommand::NewTerminal),
            CommandId::Review(review::ReviewCommand::CreateOrUpdatePr),
            CommandId::Review(review::ReviewCommand::CreateDraftPr),
            CommandId::Review(review::ReviewCommand::CreatePrManually),
            CommandId::Review(review::ReviewCommand::AddAllCommentsToChat),
            CommandId::Review(review::ReviewCommand::AddComment),
            CommandId::Review(review::ReviewCommand::AddCommentToChat),
            CommandId::ChatTab(chat::ChatTabCommand::NewTab),
            CommandId::Integrations(integrations::IntegrationsCommand::AddInfisicalAccount),
            CommandId::Integrations(integrations::IntegrationsCommand::NewWorkspaceFromIssue),
            CommandId::Integrations(integrations::IntegrationsCommand::CreateWorkspaceFromIssue),
            CommandId::Environment(environments::EnvironmentCommand::Add),
            CommandId::Environment(environments::EnvironmentCommand::AddToFleet),
            CommandId::Worktree(worktrees::WorktreeCommand::NewChat),
        ],
        Lucide::Plus,
    ),
    (
        &[
            CommandId::Retry,
            CommandId::RestartToUpdate,
            CommandId::CheckForUpdates,
            CommandId::Review(review::ReviewCommand::RefreshChecks),
            CommandId::Integrations(integrations::IntegrationsCommand::RefreshIssues),
        ],
        Lucide::RefreshCw,
    ),
    (
        &[
            CommandId::CloseWindow,
            CommandId::Dismiss,
            CommandId::DeleteWorkspace,
            CommandId::Terminal(terminals::TerminalCommand::CloseTerminal),
            CommandId::Review(review::ReviewCommand::DeleteComment),
            CommandId::Settings(settings::SettingsCommand::CloseSettings),
            CommandId::ChatTab(chat::ChatTabCommand::CloseTab),
        ],
        Lucide::Close,
    ),
    (
        &[
            CommandId::ToggleSidebar,
            CommandId::ToggleRightPanel,
            CommandId::ToggleDock,
        ],
        Lucide::PanelLeft,
    ),
    (
        &[
            CommandId::NextWorkspace,
            CommandId::NextRegion,
            CommandId::Terminal(terminals::TerminalCommand::NextTerminal),
            CommandId::Review(review::ReviewCommand::NextChange),
            CommandId::Review(review::ReviewCommand::NextFile),
            CommandId::ChatTab(chat::ChatTabCommand::NextPrompt),
            CommandId::ChatTab(chat::ChatTabCommand::NextTab),
            CommandId::ChatTab(chat::ChatTabCommand::CycleThinking),
        ],
        Lucide::ArrowDown,
    ),
    (
        &[
            CommandId::PreviousWorkspace,
            CommandId::PreviousRegion,
            CommandId::Terminal(terminals::TerminalCommand::PreviousTerminal),
            CommandId::Review(review::ReviewCommand::PreviousChange),
            CommandId::Review(review::ReviewCommand::PreviousFile),
            CommandId::ChatTab(chat::ChatTabCommand::PreviousPrompt),
            CommandId::ChatTab(chat::ChatTabCommand::PreviousTab),
        ],
        Lucide::ArrowUp,
    ),
    (
        &[
            CommandId::JumpToNeedsYou,
            CommandId::ChatTab(chat::ChatTabCommand::JumpToLatest),
        ],
        Lucide::Bell,
    ),
    (
        &[
            CommandId::SearchWorkspaces,
            CommandId::Review(review::ReviewCommand::SearchFiles),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(1)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(2)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(3)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(4)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(5)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(6)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(7)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToTab(8)),
            CommandId::ChatTab(chat::ChatTabCommand::GoToLastTab),
            CommandId::Integrations(integrations::IntegrationsCommand::ShowLinear),
            CommandId::Integrations(integrations::IntegrationsCommand::FindIssues),
        ],
        Lucide::Search,
    ),
    (
        &[
            CommandId::MoveWorkspaceUp,
            CommandId::MoveWorkspaceDown,
            CommandId::MoveCardLeft,
            CommandId::MoveCardRight,
            CommandId::MoveCardUp,
            CommandId::MoveCardDown,
            CommandId::Cutover(cutover::CutoverCommand::Review),
            CommandId::Environment(environments::EnvironmentCommand::MoveTo),
        ],
        Lucide::ArrowRight,
    ),
    (
        &[
            CommandId::ShowShortcuts,
            CommandId::Settings(settings::SettingsCommand::OpenSettingsPane(
                SettingsPane::Shortcuts,
            )),
        ],
        Lucide::Keyboard,
    ),
    (&[CommandId::PinWorkspace], Lucide::Pin),
    (&[CommandId::LockWorkspace], Lucide::Lock),
    (&[CommandId::RenameWorkspace], Lucide::Pencil),
    (
        &[
            CommandId::ChangeBaseBranch,
            CommandId::Review(review::ReviewCommand::PushBranch),
        ],
        Lucide::GitBranch,
    ),
    (
        &[
            CommandId::CopyBranchName,
            CommandId::Terminal(terminals::TerminalCommand::TerminalCopy),
            CommandId::Review(review::ReviewCommand::CopyPath),
            CommandId::Settings(settings::SettingsCommand::CopyDiagnosticsBundle),
            CommandId::Settings(settings::SettingsCommand::CopyWorkspacePath),
            CommandId::Environment(environments::EnvironmentCommand::CopySettings),
            CommandId::Environment(environments::EnvironmentCommand::CopySignIn),
        ],
        Lucide::Copy,
    ),
    (&[CommandId::ArchiveWorkspace], Lucide::Inbox),
    (
        &[
            CommandId::RestoreWorkspace,
            CommandId::Agent(agent::AgentCommand::RestoreCheckpoint),
        ],
        Lucide::Undo2,
    ),
    (
        &[
            CommandId::Terminal(terminals::TerminalCommand::RunOrStopDefaultScript),
            CommandId::Terminal(terminals::TerminalCommand::RestartRunScript),
            CommandId::Terminal(terminals::TerminalCommand::RunSetupScript),
        ],
        Lucide::Play,
    ),
    (
        &[
            CommandId::Settings(settings::SettingsCommand::OpenSettings),
            CommandId::Settings(settings::SettingsCommand::OpenRepoSettings),
            CommandId::LinearScript(linear_script::LinearScriptCommand::SetUp),
        ],
        Lucide::Settings,
    ),
];

/// A command's own icon, by its id: the listed one, else a window's.
pub(super) fn command_icon(id: CommandId) -> Lucide {
    COMMAND_ICONS
        .iter()
        .find(|(ids, _)| ids.contains(&id))
        .map_or(Lucide::AppWindow, |(_, icon)| *icon)
}

#[cfg(test)]
mod tests {
    use super::{Lucide, command_icon};
    use crate::command::CommandId;

    #[test]
    fn a_command_row_shows_its_verbs_icon_not_a_chevron() {
        assert_eq!(command_icon(CommandId::NewWorkspace), Lucide::Plus);
        assert_eq!(command_icon(CommandId::CopyBranchName), Lucide::Copy);
        assert_eq!(command_icon(CommandId::ToggleSidebar), Lucide::PanelLeft);
        assert_eq!(command_icon(CommandId::Quit), Lucide::AppWindow);
    }

    #[test]
    fn every_listed_command_is_in_the_table_once() {
        let mut seen = Vec::new();
        for (ids, _) in super::COMMAND_ICONS {
            for id in *ids {
                assert!(!seen.contains(id), "{id:?} is listed twice");
                seen.push(*id);
            }
        }
    }
}
