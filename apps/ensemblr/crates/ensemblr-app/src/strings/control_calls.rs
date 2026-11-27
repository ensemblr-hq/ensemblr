//! Timeline words for the Ensemblr Control layer.

use ensemblr_control::Op;
use ensemblr_ui::timeline::{CallState, ControlIcon};

/// The icon and three tenses of the action.
#[derive(Clone, Copy)]
pub(crate) struct Action {
    pub(crate) icon: ControlIcon,
    pub(crate) pending: &'static str,
    pub(crate) done: &'static str,
    pub(crate) attempt: &'static str,
}

impl Action {
    /// Returns the action's words in the tense of its current state.
    pub(crate) fn verb(&self, state: &CallState) -> String {
        match state {
            CallState::Done => self.done.to_owned(),
            CallState::Failed { .. } => format!("Couldn't {}", self.attempt),
            CallState::Running
            | CallState::AwaitingApproval
            | CallState::Stopped
            | CallState::Refused => self.pending.to_owned(),
        }
    }
}

/// Returns the icon and wording for `op`, or no wording for an invocation-only operation.
pub(crate) fn action(op: Op) -> Option<Action> {
    ACTIONS
        .iter()
        .find(|(tool, ..)| *tool == op)
        .map(|&(_, icon, pending, done, attempt)| Action {
            icon,
            pending,
            done,
            attempt,
        })
}

use ControlIcon as Icon;
use Op as O;

/// The timeline labels of every MCP operation, in the Control layer table's order.
const ACTIONS: &[(Op, ControlIcon, &str, &str, &str)] = &[
    (
        O::SpawnChatTab,
        Icon::Tab,
        "Opening Chat tab",
        "Opened Chat tab",
        "open Chat tab",
    ),
    (
        O::StartConversation,
        Icon::Agent,
        "Starting sub-agent",
        "Started sub-agent",
        "start sub-agent",
    ),
    (
        O::SendFollowUp,
        Icon::FollowUp,
        "Sending follow-up",
        "Followed up",
        "send follow-up",
    ),
    (
        O::WaitForAgents,
        Icon::Wait,
        "Waiting for sub-agents",
        "Waited for sub-agents",
        "wait for sub-agents",
    ),
    (
        O::NotifyOrchestrator,
        Icon::FollowUp,
        "Notifying Orchestrator",
        "Notified Orchestrator",
        "notify Orchestrator",
    ),
    (
        O::MessageConcierge,
        Icon::Concierge,
        "Messaging Concierge",
        "Messaged Concierge",
        "message Concierge",
    ),
    (
        O::ListModels,
        Icon::Model,
        "Listing models",
        "Listed models",
        "list models",
    ),
    (
        O::CloseTab,
        Icon::Tab,
        "Closing tab",
        "Closed tab",
        "close tab",
    ),
    (
        O::StartTerminal,
        Icon::Terminal,
        "Starting terminal",
        "Started terminal",
        "start terminal",
    ),
    (
        O::ListRunScripts,
        Icon::Terminal,
        "Listing Run scripts",
        "Listed Run scripts",
        "list Run scripts",
    ),
    (
        O::StopTerminal,
        Icon::Terminal,
        "Stopping terminal",
        "Stopped terminal",
        "stop terminal",
    ),
    (
        O::WriteTerminal,
        Icon::Terminal,
        "Writing to terminal",
        "Wrote to terminal",
        "write to terminal",
    ),
    (
        O::ReadTerminalOutput,
        Icon::Terminal,
        "Reading terminal output",
        "Read terminal output",
        "read terminal output",
    ),
    (
        O::RunQueued,
        Icon::Queue,
        "Submitting job",
        "Submitted job",
        "submit job",
    ),
    (
        O::WaitForJob,
        Icon::Queue,
        "Waiting for job",
        "Waited for job",
        "wait for job",
    ),
    (
        O::CancelJob,
        Icon::Queue,
        "Cancelling job",
        "Cancelled job",
        "cancel job",
    ),
    (
        O::OpenTab,
        Icon::Tab,
        "Opening preview",
        "Opened preview",
        "open preview",
    ),
    (
        O::FocusTab,
        Icon::Tab,
        "Focusing Chat tab",
        "Focused Chat tab",
        "focus Chat tab",
    ),
    (
        O::FocusDockTab,
        Icon::Terminal,
        "Focusing Dock tab",
        "Focused Dock tab",
        "focus Dock tab",
    ),
    (
        O::FocusPanel,
        Icon::Tab,
        "Focusing panel",
        "Focused panel",
        "focus panel",
    ),
    (
        O::FocusWorkspace,
        Icon::Workspace,
        "Focusing Workspace",
        "Focused Workspace",
        "focus Workspace",
    ),
    (
        O::CreateWorkspace,
        Icon::Workspace,
        "Creating Workspace",
        "Created Workspace",
        "create Workspace",
    ),
    (
        O::SetWorkspaceStatus,
        Icon::Workspace,
        "Moving Workspace on Board",
        "Moved Workspace on Board",
        "move Workspace on Board",
    ),
    (
        O::MergePullRequest,
        Icon::PullRequest,
        "Merging pull request",
        "Merged pull request",
        "merge pull request",
    ),
    (
        O::GetWorkspaceStatus,
        Icon::Workspace,
        "Reading Workspace status",
        "Read Workspace status",
        "read Workspace status",
    ),
    (
        O::ListProjects,
        Icon::Workspace,
        "Listing Projects",
        "Listed Projects",
        "list Projects",
    ),
    (
        O::ListWorkspaces,
        Icon::Workspace,
        "Listing Workspaces",
        "Listed Workspaces",
        "list Workspaces",
    ),
    (
        O::ListWorktrees,
        Icon::Worktree,
        "Listing Child worktrees",
        "Listed Child worktrees",
        "list Child worktrees",
    ),
    (
        O::MergeWorktree,
        Icon::Worktree,
        "Merging worktree",
        "Merged worktree",
        "merge worktree",
    ),
    (
        O::DiscardWorktree,
        Icon::Worktree,
        "Discarding worktree",
        "Discarded worktree",
        "discard worktree",
    ),
    (
        O::ListTabs,
        Icon::Tab,
        "Listing Chat tabs",
        "Listed Chat tabs",
        "list Chat tabs",
    ),
    (
        O::ListTerminals,
        Icon::Terminal,
        "Listing terminals",
        "Listed terminals",
        "list terminals",
    ),
    (
        O::SetName,
        Icon::Naming,
        "Renaming tab",
        "Renamed tab",
        "rename tab",
    ),
    (
        O::SetBranchName,
        Icon::Naming,
        "Renaming branch",
        "Renamed branch",
        "rename branch",
    ),
    (
        O::SetSummary,
        Icon::Naming,
        "Saving Session summary",
        "Saved Session summary",
        "save Session summary",
    ),
    (
        O::GetConversationStatus,
        Icon::Agent,
        "Checking Session status",
        "Checked Session status",
        "check Session status",
    ),
    (
        O::GetLastMessage,
        Icon::Report,
        "Reading report",
        "Read report",
        "read report",
    ),
    (
        O::ReadConversation,
        Icon::Report,
        "Reading Session history",
        "Read Session history",
        "read Session history",
    ),
    (
        O::GetWorkspaceDiff,
        Icon::Diff,
        "Reading Workspace diff",
        "Read Workspace diff",
        "read Workspace diff",
    ),
    (
        O::GetDiffComments,
        Icon::Review,
        "Reading Review comments",
        "Read Review comments",
        "read Review comments",
    ),
    (
        O::AddDiffComments,
        Icon::Review,
        "Adding Review comments",
        "Added Review comments",
        "add Review comments",
    ),
    (
        O::ResolveDiffComments,
        Icon::Review,
        "Resolving Review comments",
        "Resolved Review comments",
        "resolve Review comments",
    ),
    (
        O::StartReview,
        Icon::Review,
        "Starting review",
        "Started review",
        "start review",
    ),
    (
        O::LinearListIssues,
        Icon::Linear,
        "Listing Linear issues",
        "Listed Linear issues",
        "list Linear issues",
    ),
    (
        O::LinearGetIssue,
        Icon::Linear,
        "Reading Linear issue",
        "Read Linear issue",
        "read Linear issue",
    ),
    (
        O::LinearGetMetadata,
        Icon::Linear,
        "Reading Linear settings",
        "Read Linear settings",
        "read Linear settings",
    ),
    (
        O::LinearCreateComment,
        Icon::Linear,
        "Commenting on Linear issue",
        "Commented on Linear issue",
        "comment on Linear issue",
    ),
    (
        O::LinearCreateIssue,
        Icon::Linear,
        "Creating Linear issue",
        "Created Linear issue",
        "create Linear issue",
    ),
    (
        O::LinearUpdateIssue,
        Icon::Linear,
        "Updating Linear issue",
        "Updated Linear issue",
        "update Linear issue",
    ),
    (
        O::RecallMemory,
        Icon::Memory,
        "Searching memory",
        "Searched memory",
        "search memory",
    ),
    (
        O::GetAppSettings,
        Icon::Settings,
        "Reading app settings",
        "Read app settings",
        "read app settings",
    ),
    (
        O::UpdateAppSettings,
        Icon::Settings,
        "Updating app settings",
        "Updated app settings",
        "update app settings",
    ),
    (
        O::AskUserQuestion,
        Icon::Question,
        "Asking you",
        "Asked you",
        "ask you",
    ),
    (
        O::ExitPlanMode,
        Icon::Plan,
        "Submitting plan",
        "Submitted plan",
        "submit plan",
    ),
];

/// The launch of a peer Orchestrator.
pub(crate) const PEER: Action = Action {
    icon: ControlIcon::Agent,
    pending: "Starting peer Orchestrator",
    done: "Started peer Orchestrator",
    attempt: "start peer Orchestrator",
};

/// The launch of a Session in a Child worktree which failed before it could be cut.
pub(crate) const CUT_FAILED: &str = "Couldn't cut worktree";

/// A discard that could not finish.
pub(crate) const DISCARD_FAILED: &str = "Couldn't discard worktree";

/// The title or branch was kept because the call could not change it.
pub(crate) const TITLE_KEPT: &str = "Kept tab title";
pub(crate) const BRANCH_KEPT: &str = "Kept branch name";
pub(crate) const FOCUS_UNAVAILABLE: &str = "Couldn't show target";
pub(crate) const FOLLOW_UP_DEFERRED: &str = "Follow-up waiting";
pub(crate) const TERMINAL_RESTART: &str = "Restarting terminal";
pub(crate) const TERMINAL_RESTARTED: &str = "Restarted terminal";
pub(crate) const TERMINAL_CLOSING: &str = "Closing terminal";
pub(crate) const TERMINAL_CLOSED: &str = "Closed terminal";
pub(crate) const MERGE_QUEUED: &str = "Queued pull request merge";
pub(crate) const JOB_FAILED: &str = "Job failed";
pub(crate) const JOB_FINISHED: &str = "Job finished";
pub(crate) const JOB_QUEUED: &str = "Queued job";
pub(crate) const JOB_RUNNING: &str = "Started job";

/// Formats a count using the appropriate singular or plural label.
pub(crate) fn count(total: usize, one: &str, many: &str) -> String {
    format!("{total} {}", if total == 1 { one } else { many })
}

/// Formats a completed wait with the counts `settled` and `pending` as provided.
pub(crate) fn settled(settled: Option<usize>, pending: Option<usize>) -> Option<String> {
    match (settled, pending) {
        (Some(settled), Some(pending)) => {
            Some(format!("{settled} settled · {pending} still working"))
        }
        (Some(settled), None) => Some(format!("{settled} settled")),
        (None, Some(pending)) => Some(format!("{pending} still working")),
        (None, None) => None,
    }
}

/// Formats a wait for `total` known targets, in the tense of `state`.
pub(crate) fn waiting(total: usize, state: &CallState) -> String {
    let agents = count(total, "sub-agent", "sub-agents");
    match state {
        CallState::Done => format!("Waited for {agents}"),
        CallState::Failed { .. } => format!("Couldn't wait for {agents}"),
        _ => format!("Waiting for {agents}"),
    }
}

/// Identifies the pull request by `number`.
pub(crate) fn pull_request(number: u64) -> String {
    format!("#{number}")
}

/// Describes a failed job with its process exit code.
pub(crate) fn exit_code(code: i64) -> String {
    format!("Exit code {code}")
}

pub(crate) const MODELS: (&str, &str) = ("model", "models");
pub(crate) const SCRIPTS: (&str, &str) = ("script", "scripts");
pub(crate) const TERMINALS: (&str, &str) = ("terminal", "terminals");
pub(crate) const PROJECTS: (&str, &str) = ("Project", "Projects");
pub(crate) const WORKSPACES: (&str, &str) = ("Workspace", "Workspaces");
pub(crate) const WORKTREES: (&str, &str) = ("Child worktree", "Child worktrees");
pub(crate) const TABS: (&str, &str) = ("tab", "tabs");
pub(crate) const FILES: (&str, &str) = ("file", "files");
pub(crate) const COMMENTS: (&str, &str) = ("comment", "comments");
pub(crate) const QUESTIONS: (&str, &str) = ("question", "questions");
pub(crate) const ISSUES: (&str, &str) = ("issue", "issues");
pub(crate) const TEAMS: (&str, &str) = ("team", "teams");
pub(crate) const ENTRIES: (&str, &str) = ("entry", "entries");
pub(crate) const JOBS: (&str, &str) = ("job", "jobs");

pub(crate) const SETUP_SCRIPT: &str = "Setup script";
pub(crate) const RUN_SCRIPT: &str = "Run script";
pub(crate) const SHELL: &str = "Shell";

/// The visible labels of the settings groups accepted by the Control layer.
pub(crate) const SETTINGS_GROUPS: &[(&str, &str)] = &[
    ("general", "General"),
    ("models", "Models"),
    ("providers", "Providers"),
    ("git", "Git"),
    ("appearance", "Appearance"),
    ("concierge", "Concierge"),
    ("experimental", "Experimental"),
];
