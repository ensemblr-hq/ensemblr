//! What a call's arguments name (ADR 0270): the Workspace, the Project and
//! the Sessions that [`crate::policy`] holds against the caller's reach.
//! Ids only a handler can resolve (a terminal's, a job's, a worktree's) and a
//! tracker's are not named.

use std::str::FromStr;

use super::{OpArgs, conversation, terminal, workspace};

/// What a call's arguments name, as text the caller wrote.
#[derive(Debug, Clone, Default)]
pub struct Names<'a> {
    /// The Workspace the call names.
    pub workspace: Option<&'a str>,
    /// An Ensemblr Project (`createWorkspace`), never a tracker's.
    pub project: Option<&'a str>,
    /// Sessions, by conversation or chat tab id.
    pub sessions: Vec<&'a str>,
    /// What the call does to `sessions`.
    pub touch: Touch,
}

/// What a call does to the Sessions it names, which decides whose they may
/// be.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Touch {
    /// Reads one or brings it forward.
    #[default]
    Look,
    /// Sends to it or closes it.
    Steer,
    /// Blocks on it.
    Wait,
}

/// The id `text` spells, trimmed; `None` when it spells none. The one reading
/// of an id the policy and the handlers share.
#[must_use]
pub fn id<T: FromStr>(text: &str) -> Option<T> {
    text.trim().parse().ok()
}

impl OpArgs {
    /// What these arguments name.
    #[must_use]
    pub fn names(&self) -> Names<'_> {
        match self {
            Self::Conversation(args) => of_conversation(args),
            Self::Workspace(args) => of_workspace(args),
            Self::Terminal(args) => of_terminal(args),
            Self::Bridge(_) => Names::default(),
        }
    }
}

/// The names of a call that names at most the Workspace `workspace`.
fn in_workspace(workspace: Option<&str>) -> Names<'_> {
    Names {
        workspace,
        ..Names::default()
    }
}

/// The names of a call that does `touch` to `sessions`.
fn to<'a>(sessions: impl IntoIterator<Item = &'a str>, touch: Touch) -> Names<'a> {
    Names {
        sessions: sessions.into_iter().collect(),
        touch,
        ..Names::default()
    }
}

/// What a conversation op's `args` name.
fn of_conversation(args: &conversation::Args) -> Names<'_> {
    use conversation::Args;
    match args {
        Args::StartConversation(args) => Names {
            workspace: args.workspace_id.as_deref(),
            ..to(args.chat_tab_id.as_deref(), Touch::Steer)
        },
        Args::SendFollowUp(args) => to([args.agent_session_id.as_str()], Touch::Steer),
        Args::CloseTab(args) => to([args.chat_tab_id.as_str()], Touch::Steer),
        Args::WaitForAgents(args) => to(
            args.targets.iter().flatten().map(String::as_str),
            Touch::Wait,
        ),
        Args::GetConversationStatus(args) => to(args.agent_session_id.as_deref(), Touch::Look),
        Args::GetLastMessage(args) => to([args.agent_session_id.as_str()], Touch::Look),
        Args::ReadConversation(args) => to([args.agent_session_id.as_str()], Touch::Look),
        Args::ListTabs(args) => in_workspace(args.workspace_id.as_deref()),
        Args::SetBranchName(args) => in_workspace(args.workspace_id.as_deref()),
        Args::StartReview(args) => in_workspace(args.workspace_id.as_deref()),
        Args::SpawnChatTab(_)
        | Args::NotifyOrchestrator(_)
        | Args::MessageConcierge(_)
        | Args::ListModels(_)
        | Args::SetName(_)
        | Args::SetSummary(_)
        | Args::AskUserQuestion(_)
        | Args::ExitPlanMode(_)
        | Args::GetSessionBrief(_)
        | Args::ReportToolInventory(_) => Names::default(),
    }
}

/// What a Workspace op's `args` name.
fn of_workspace(args: &workspace::Args) -> Names<'_> {
    use workspace::Args;
    match args {
        Args::FocusTab(args) => to([args.chat_tab_id.as_str()], Touch::Look),
        Args::CreateWorkspace(args) => Names {
            project: args.project_id.as_deref(),
            ..Names::default()
        },
        Args::FocusDockTab(args) => in_workspace(args.workspace_id.as_deref()),
        Args::FocusPanel(args) => in_workspace(args.workspace_id.as_deref()),
        Args::FocusWorkspace(args) => in_workspace(Some(&args.workspace_id)),
        Args::SetWorkspaceStatus(args) => in_workspace(args.workspace_id.as_deref()),
        Args::MergePullRequest(args) => in_workspace(args.workspace_id.as_deref()),
        Args::GetWorkspaceStatus(args) => in_workspace(args.workspace_id.as_deref()),
        Args::GetWorkspaceDiff(args) => in_workspace(args.workspace_id.as_deref()),
        Args::GetDiffComments(args) => in_workspace(args.workspace_id.as_deref()),
        Args::AddDiffComments(args) => in_workspace(args.workspace_id.as_deref()),
        Args::ResolveDiffComments(args) => in_workspace(args.workspace_id.as_deref()),
        Args::OpenTab(_)
        | Args::ListProjects(_)
        | Args::ListWorkspaces(_)
        | Args::ListWorktrees(_)
        | Args::MergeWorktree(_)
        | Args::DiscardWorktree(_)
        | Args::LinearListIssues(_)
        | Args::LinearGetIssue(_)
        | Args::LinearGetMetadata(_)
        | Args::LinearCreateComment(_)
        | Args::LinearCreateIssue(_)
        | Args::LinearUpdateIssue(_)
        | Args::KaneoListIssues(_)
        | Args::KaneoGetIssue(_)
        | Args::KaneoGetMetadata(_)
        | Args::KaneoCreateComment(_)
        | Args::KaneoCreateIssue(_)
        | Args::KaneoUpdateIssue(_)
        | Args::SaveMemory(_)
        | Args::RecallMemory(_)
        | Args::DeleteMemory(_)
        | Args::GetAppSettings(_)
        | Args::UpdateAppSettings(_)
        | Args::CheckPlanModeTool(_)
        | Args::GetLinkedIssue(_) => Names::default(),
    }
}

/// What a terminal op's `args` name.
fn of_terminal(args: &terminal::Args) -> Names<'_> {
    use terminal::Args;
    match args {
        Args::StartTerminal(args) => in_workspace(args.workspace_id.as_deref()),
        Args::ListRunScripts(args) => in_workspace(args.workspace_id.as_deref()),
        Args::StopTerminal(args) => in_workspace(args.workspace_id.as_deref()),
        Args::ListTerminals(args) => in_workspace(args.workspace_id.as_deref()),
        Args::WriteTerminal(_)
        | Args::ReadTerminalOutput(_)
        | Args::RunQueued(_)
        | Args::WaitForJob(_)
        | Args::CancelJob(_)
        | Args::RedactText(_) => Names::default(),
    }
}
