//! Timeline words for the Ensemblr Control layer.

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
            CallState::Running | CallState::AwaitingApproval => self.pending.to_owned(),
            CallState::Stopped | CallState::Refused => interrupted(self.attempt, state),
        }
    }
}

/// Formats an interrupted or refused action using its attempt wording.
pub(crate) fn interrupted(attempt: &str, state: &CallState) -> String {
    if *state == CallState::Stopped {
        format!("Stopped trying to {attempt}")
    } else {
        format!("Didn't {attempt}")
    }
}

use ControlIcon as Icon;

/// Declares each presenter's operation, exact tool name and wording in one row.
macro_rules! presenters {
    ($(($op:ident, $tool:literal, $icon:expr, $pending:literal, $done:literal, $attempt:literal $(,)?)),+ $(,)?) => {
        /// A Control tool with a timeline presenter.
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub(crate) enum Op { $($op),+ }

        impl Op {
            /// Finds the presenter operation for an exact native `tool` name.
            pub(crate) fn from_tool(tool: &str) -> Option<Self> {
                match tool {
                    $($tool => Some(Self::$op),)+
                    _ => None,
                }
            }

            /// Returns the icon and wording for this operation.
            pub(crate) const fn action(self) -> Action {
                match self {
                    $(Self::$op => Action {
                        icon: $icon, pending: $pending, done: $done, attempt: $attempt
                    },)+
                }
            }

            /// The names this presenter recognizes, for checking the Control catalogue.
            #[cfg(test)]
            pub(crate) const TOOLS: &[&str] = &[$($tool),+];
        }
    };
}

presenters! {
    (
        SpawnChatTab,
        "ensemblr_spawn_chat_tab",
        Icon::Tab,
        "Opening Chat tab",
        "Opened Chat tab",
        "open Chat tab",
    ),
    (
        StartConversation,
        "ensemblr_start_conversation",
        Icon::Agent,
        "Starting sub-agent",
        "Started sub-agent",
        "start sub-agent",
    ),
    (
        SendFollowUp,
        "ensemblr_send_follow_up",
        Icon::FollowUp,
        "Sending follow-up",
        "Followed up",
        "send follow-up",
    ),
    (
        WaitForAgents,
        "ensemblr_wait_for_agents",
        Icon::Wait,
        "Waiting for sub-agents",
        "Waited for sub-agents",
        "wait for sub-agents",
    ),
    (
        NotifyOrchestrator,
        "ensemblr_notify_orchestrator",
        Icon::FollowUp,
        "Notifying Orchestrator",
        "Notified Orchestrator",
        "notify Orchestrator",
    ),
    (
        MessageConcierge,
        "ensemblr_message_concierge",
        Icon::Concierge,
        "Messaging Concierge",
        "Messaged Concierge",
        "message Concierge",
    ),
    (
        ListModels,
        "ensemblr_list_models",
        Icon::Model,
        "Listing models",
        "Listed models",
        "list models",
    ),
    (
        CloseTab,
        "ensemblr_close_tab",
        Icon::Tab,
        "Closing tab",
        "Closed tab",
        "close tab",
    ),
    (
        StartTerminal,
        "ensemblr_start_terminal",
        Icon::Terminal,
        "Starting terminal",
        "Started terminal",
        "start terminal",
    ),
    (
        ListRunScripts,
        "ensemblr_list_run_scripts",
        Icon::Terminal,
        "Listing Run scripts",
        "Listed Run scripts",
        "list Run scripts",
    ),
    (
        StopTerminal,
        "ensemblr_stop_terminal",
        Icon::Terminal,
        "Stopping terminal",
        "Stopped terminal",
        "stop terminal",
    ),
    (
        WriteTerminal,
        "ensemblr_write_terminal",
        Icon::Terminal,
        "Writing to terminal",
        "Wrote to terminal",
        "write to terminal",
    ),
    (
        ReadTerminalOutput,
        "ensemblr_read_terminal_output",
        Icon::Terminal,
        "Reading terminal output",
        "Read terminal output",
        "read terminal output",
    ),
    (
        RunQueued,
        "ensemblr_run_queued",
        Icon::Queue,
        "Submitting job",
        "Submitted job",
        "submit job",
    ),
    (
        WaitForJob,
        "ensemblr_wait_for_job",
        Icon::Queue,
        "Waiting for job",
        "Waited for job",
        "wait for job",
    ),
    (
        CancelJob,
        "ensemblr_cancel_job",
        Icon::Queue,
        "Cancelling job",
        "Cancelled job",
        "cancel job",
    ),
    (
        OpenTab,
        "ensemblr_open_tab",
        Icon::Tab,
        "Opening preview",
        "Opened preview",
        "open preview",
    ),
    (
        FocusTab,
        "ensemblr_focus_tab",
        Icon::Tab,
        "Focusing Chat tab",
        "Focused Chat tab",
        "focus Chat tab",
    ),
    (
        FocusDockTab,
        "ensemblr_focus_dock_tab",
        Icon::Terminal,
        "Focusing Dock tab",
        "Focused Dock tab",
        "focus Dock tab",
    ),
    (
        FocusPanel,
        "ensemblr_focus_panel",
        Icon::Tab,
        "Focusing panel",
        "Focused panel",
        "focus panel",
    ),
    (
        FocusWorkspace,
        "ensemblr_focus_workspace",
        Icon::Workspace,
        "Focusing Workspace",
        "Focused Workspace",
        "focus Workspace",
    ),
    (
        CreateWorkspace,
        "ensemblr_create_workspace",
        Icon::Workspace,
        "Creating Workspace",
        "Created Workspace",
        "create Workspace",
    ),
    (
        SetWorkspaceStatus,
        "ensemblr_set_workspace_status",
        Icon::Workspace,
        "Moving Workspace on Board",
        "Moved Workspace on Board",
        "move Workspace on Board",
    ),
    (
        MergePullRequest,
        "ensemblr_merge_pull_request",
        Icon::PullRequest,
        "Merging pull request",
        "Merged pull request",
        "merge pull request",
    ),
    (
        GetWorkspaceStatus,
        "ensemblr_get_workspace_status",
        Icon::Workspace,
        "Reading Workspace status",
        "Read Workspace status",
        "read Workspace status",
    ),
    (
        ListProjects,
        "ensemblr_list_projects",
        Icon::Workspace,
        "Listing Projects",
        "Listed Projects",
        "list Projects",
    ),
    (
        ListWorkspaces,
        "ensemblr_list_workspaces",
        Icon::Workspace,
        "Listing Workspaces",
        "Listed Workspaces",
        "list Workspaces",
    ),
    (
        ListWorktrees,
        "ensemblr_list_worktrees",
        Icon::Worktree,
        "Listing Child worktrees",
        "Listed Child worktrees",
        "list Child worktrees",
    ),
    (
        MergeWorktree,
        "ensemblr_merge_worktree",
        Icon::Worktree,
        "Merging worktree",
        "Merged worktree",
        "merge worktree",
    ),
    (
        DiscardWorktree,
        "ensemblr_discard_worktree",
        Icon::Worktree,
        "Discarding worktree",
        "Discarded worktree",
        "discard worktree",
    ),
    (
        ListTabs,
        "ensemblr_list_tabs",
        Icon::Tab,
        "Listing Chat tabs",
        "Listed Chat tabs",
        "list Chat tabs",
    ),
    (
        ListTerminals,
        "ensemblr_list_terminals",
        Icon::Terminal,
        "Listing terminals",
        "Listed terminals",
        "list terminals",
    ),
    (
        SetName,
        "ensemblr_set_name",
        Icon::Naming,
        "Renaming tab",
        "Renamed tab",
        "rename tab",
    ),
    (
        SetBranchName,
        "ensemblr_set_branch_name",
        Icon::Naming,
        "Renaming branch",
        "Renamed branch",
        "rename branch",
    ),
    (
        SetSummary,
        "ensemblr_set_summary",
        Icon::Naming,
        "Saving Session summary",
        "Saved Session summary",
        "save Session summary",
    ),
    (
        GetConversationStatus,
        "ensemblr_get_conversation_status",
        Icon::Agent,
        "Checking Session status",
        "Checked Session status",
        "check Session status",
    ),
    (
        GetLastMessage,
        "ensemblr_get_last_message",
        Icon::Report,
        "Reading report",
        "Read report",
        "read report",
    ),
    (
        ReadConversation,
        "ensemblr_read_conversation",
        Icon::Report,
        "Reading Session history",
        "Read Session history",
        "read Session history",
    ),
    (
        GetWorkspaceDiff,
        "ensemblr_get_workspace_diff",
        Icon::Diff,
        "Reading Workspace diff",
        "Read Workspace diff",
        "read Workspace diff",
    ),
    (
        GetDiffComments,
        "ensemblr_get_diff_comments",
        Icon::Review,
        "Reading Review comments",
        "Read Review comments",
        "read Review comments",
    ),
    (
        AddDiffComments,
        "ensemblr_add_diff_comments",
        Icon::Review,
        "Adding Review comments",
        "Added Review comments",
        "add Review comments",
    ),
    (
        ResolveDiffComments,
        "ensemblr_resolve_diff_comments",
        Icon::Review,
        "Resolving Review comments",
        "Resolved Review comments",
        "resolve Review comments",
    ),
    (
        StartReview,
        "ensemblr_start_review",
        Icon::Review,
        "Starting review",
        "Started review",
        "start review",
    ),
    (
        LinearListIssues,
        "ensemblr_linear_list_issues",
        Icon::Linear,
        "Listing Linear issues",
        "Listed Linear issues",
        "list Linear issues",
    ),
    (
        LinearGetIssue,
        "ensemblr_linear_get_issue",
        Icon::Linear,
        "Reading Linear issue",
        "Read Linear issue",
        "read Linear issue",
    ),
    (
        LinearGetMetadata,
        "ensemblr_linear_get_metadata",
        Icon::Linear,
        "Reading Linear settings",
        "Read Linear settings",
        "read Linear settings",
    ),
    (
        LinearCreateComment,
        "ensemblr_linear_create_comment",
        Icon::Linear,
        "Commenting on Linear issue",
        "Commented on Linear issue",
        "comment on Linear issue",
    ),
    (
        LinearCreateIssue,
        "ensemblr_linear_create_issue",
        Icon::Linear,
        "Creating Linear issue",
        "Created Linear issue",
        "create Linear issue",
    ),
    (
        LinearUpdateIssue,
        "ensemblr_linear_update_issue",
        Icon::Linear,
        "Updating Linear issue",
        "Updated Linear issue",
        "update Linear issue",
    ),
    (
        RecallMemory,
        "ensemblr_recall_memory",
        Icon::Memory,
        "Searching memory",
        "Searched memory",
        "search memory",
    ),
    (
        GetAppSettings,
        "ensemblr_get_app_settings",
        Icon::Settings,
        "Reading app settings",
        "Read app settings",
        "read app settings",
    ),
    (
        UpdateAppSettings,
        "ensemblr_update_app_settings",
        Icon::Settings,
        "Updating app settings",
        "Updated app settings",
        "update app settings",
    ),
    (
        AskUserQuestion,
        "ensemblr_ask_user_question",
        Icon::Question,
        "Asking you",
        "Asked you",
        "ask you",
    ),
    (
        ExitPlanMode,
        "ensemblr_exit_plan_mode",
        Icon::Plan,
        "Submitting plan",
        "Submitted plan",
        "submit plan",
    ),
}

/// The launch of a peer Orchestrator.
pub(crate) const PEER: Action = Action {
    icon: ControlIcon::Agent,
    pending: "Starting peer Orchestrator",
    done: "Started peer Orchestrator",
    attempt: "start peer Orchestrator",
};

pub(crate) const CUT_ATTEMPT: &str = "cut";
pub(crate) const MERGE_ATTEMPT: &str = "merge";
pub(crate) const DISCARD_ATTEMPT: &str = "discard";

/// The launch of a Session in a Child worktree which failed before it could be cut.
pub(crate) const CUT_FAILED: &str = "Couldn't cut worktree";

/// A discard that could not finish.
pub(crate) const DISCARD_FAILED: &str = "Couldn't discard worktree";

/// The title or branch was kept because the call could not change it.
pub(crate) const TITLE_KEPT: &str = "Kept tab title";
pub(crate) const BRANCH_KEPT: &str = "Kept branch name";
pub(crate) const FOCUS_UNAVAILABLE: &str = "Couldn't show target";
pub(crate) const FOLLOW_UP_DEFERRED: &str = "Follow-up waiting";
pub(crate) const TERMINAL_RESTARTED: &str = "Restarted terminal";
pub(crate) const TERMINAL_CLOSING: &str = "Closing terminal";
pub(crate) const TERMINAL_CLOSED: &str = "Closed terminal";
pub(crate) const REVIEW_REUSED: &str = "Reused review Session";
pub(crate) const QUESTIONS_UNANSWERED: &str = "Questions unanswered";
pub(crate) const JOB_ALREADY_FINISHED: &str = "Already finished";
pub(crate) const CANCELLATION_STATUS_UNKNOWN: &str = "Cancellation status unknown";
pub(crate) const CANCELLATION_REQUESTED: &str = "Requested job cancellation";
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
    match (
        settled.filter(|count| *count > 0),
        pending.filter(|count| *count > 0),
    ) {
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
        CallState::Refused | CallState::Stopped => {
            interrupted(&format!("wait for {agents}"), state)
        }
        CallState::Running | CallState::AwaitingApproval => format!("Waiting for {agents}"),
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
