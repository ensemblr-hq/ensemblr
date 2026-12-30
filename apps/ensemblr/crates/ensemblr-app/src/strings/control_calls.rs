//! Timeline words for the Ensemblr Control layer, from the catalogue's
//! `control_calls.ftl`.

use ensemblr_lang::Msg;
use ensemblr_ui::timeline::{CallState, ControlIcon};

use crate::strings::{msg, tr_with};

/// The icon and three tenses of the action.
#[derive(Clone, Copy)]
pub(crate) struct Action {
    pub(crate) icon: ControlIcon,
    pub(crate) pending: Msg,
    pub(crate) done: Msg,
    pub(crate) attempt: Msg,
}

impl Action {
    /// Returns the action's words in the tense of its current state.
    pub(crate) fn verb(&self, state: &CallState) -> String {
        match state {
            CallState::Done => self.done.to_string(),
            CallState::Failed { .. } => {
                tr_with("control-calls-failed", &[("attempt", self.attempt.into())])
            }
            CallState::Running | CallState::AwaitingApproval => self.pending.to_string(),
            CallState::Stopped | CallState::Refused => interrupted(&self.attempt, state),
        }
    }
}

/// Formats an interrupted or refused action using its attempt wording.
pub(crate) fn interrupted(attempt: &str, state: &CallState) -> String {
    if *state == CallState::Stopped {
        tr_with("control-calls-stopped", &[("attempt", attempt.into())])
    } else {
        tr_with("control-calls-refused", &[("attempt", attempt.into())])
    }
}

use ControlIcon as Icon;

/// Declares each presenter's operation, exact tool name and wording in one row.
macro_rules! presenters {
    ($(($op:ident, $tool:literal, $icon:expr, $pending:expr, $done:expr, $attempt:expr $(,)?)),+ $(,)?) => {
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
        msg("control-calls-spawn-chat-tab-pending"),
        msg("control-calls-spawn-chat-tab-done"),
        msg("control-calls-spawn-chat-tab-attempt"),
    ),
    (
        StartConversation,
        "ensemblr_start_conversation",
        Icon::Agent,
        msg("control-calls-start-conversation-pending"),
        msg("control-calls-start-conversation-done"),
        msg("control-calls-start-conversation-attempt"),
    ),
    (
        SendFollowUp,
        "ensemblr_send_follow_up",
        Icon::FollowUp,
        msg("control-calls-send-follow-up-pending"),
        msg("control-calls-send-follow-up-done"),
        msg("control-calls-send-follow-up-attempt"),
    ),
    (
        WaitForAgents,
        "ensemblr_wait_for_agents",
        Icon::Wait,
        msg("control-calls-wait-for-agents-pending"),
        msg("control-calls-wait-for-agents-done"),
        msg("control-calls-wait-for-agents-attempt"),
    ),
    (
        NotifyOrchestrator,
        "ensemblr_notify_orchestrator",
        Icon::FollowUp,
        msg("control-calls-notify-orchestrator-pending"),
        msg("control-calls-notify-orchestrator-done"),
        msg("control-calls-notify-orchestrator-attempt"),
    ),
    (
        MessageConcierge,
        "ensemblr_message_concierge",
        Icon::Concierge,
        msg("control-calls-message-concierge-pending"),
        msg("control-calls-message-concierge-done"),
        msg("control-calls-message-concierge-attempt"),
    ),
    (
        ListModels,
        "ensemblr_list_models",
        Icon::Model,
        msg("control-calls-list-models-pending"),
        msg("control-calls-list-models-done"),
        msg("control-calls-list-models-attempt"),
    ),
    (
        CloseTab,
        "ensemblr_close_tab",
        Icon::Tab,
        msg("control-calls-close-tab-pending"),
        msg("control-calls-close-tab-done"),
        msg("control-calls-close-tab-attempt"),
    ),
    (
        StartTerminal,
        "ensemblr_start_terminal",
        Icon::Terminal,
        msg("control-calls-start-terminal-pending"),
        msg("control-calls-start-terminal-done"),
        msg("control-calls-start-terminal-attempt"),
    ),
    (
        ListRunScripts,
        "ensemblr_list_run_scripts",
        Icon::Terminal,
        msg("control-calls-list-run-scripts-pending"),
        msg("control-calls-list-run-scripts-done"),
        msg("control-calls-list-run-scripts-attempt"),
    ),
    (
        StopTerminal,
        "ensemblr_stop_terminal",
        Icon::Terminal,
        msg("control-calls-stop-terminal-pending"),
        msg("control-calls-stop-terminal-done"),
        msg("control-calls-stop-terminal-attempt"),
    ),
    (
        WriteTerminal,
        "ensemblr_write_terminal",
        Icon::Terminal,
        msg("control-calls-write-terminal-pending"),
        msg("control-calls-write-terminal-done"),
        msg("control-calls-write-terminal-attempt"),
    ),
    (
        ReadTerminalOutput,
        "ensemblr_read_terminal_output",
        Icon::Terminal,
        msg("control-calls-read-terminal-output-pending"),
        msg("control-calls-read-terminal-output-done"),
        msg("control-calls-read-terminal-output-attempt"),
    ),
    (
        RunQueued,
        "ensemblr_run_queued",
        Icon::Queue,
        msg("control-calls-run-queued-pending"),
        msg("control-calls-run-queued-done"),
        msg("control-calls-run-queued-attempt"),
    ),
    (
        WaitForJob,
        "ensemblr_wait_for_job",
        Icon::Queue,
        msg("control-calls-wait-for-job-pending"),
        msg("control-calls-wait-for-job-done"),
        msg("control-calls-wait-for-job-attempt"),
    ),
    (
        CancelJob,
        "ensemblr_cancel_job",
        Icon::Queue,
        msg("control-calls-cancel-job-pending"),
        msg("control-calls-cancel-job-done"),
        msg("control-calls-cancel-job-attempt"),
    ),
    (
        OpenTab,
        "ensemblr_open_tab",
        Icon::Tab,
        msg("control-calls-open-tab-pending"),
        msg("control-calls-open-tab-done"),
        msg("control-calls-open-tab-attempt"),
    ),
    (
        FocusTab,
        "ensemblr_focus_tab",
        Icon::Tab,
        msg("control-calls-focus-tab-pending"),
        msg("control-calls-focus-tab-done"),
        msg("control-calls-focus-tab-attempt"),
    ),
    (
        FocusDockTab,
        "ensemblr_focus_dock_tab",
        Icon::Terminal,
        msg("control-calls-focus-dock-tab-pending"),
        msg("control-calls-focus-dock-tab-done"),
        msg("control-calls-focus-dock-tab-attempt"),
    ),
    (
        FocusPanel,
        "ensemblr_focus_panel",
        Icon::Tab,
        msg("control-calls-focus-panel-pending"),
        msg("control-calls-focus-panel-done"),
        msg("control-calls-focus-panel-attempt"),
    ),
    (
        FocusWorkspace,
        "ensemblr_focus_workspace",
        Icon::Workspace,
        msg("control-calls-focus-workspace-pending"),
        msg("control-calls-focus-workspace-done"),
        msg("control-calls-focus-workspace-attempt"),
    ),
    (
        CreateWorkspace,
        "ensemblr_create_workspace",
        Icon::Workspace,
        msg("control-calls-create-workspace-pending"),
        msg("control-calls-create-workspace-done"),
        msg("control-calls-create-workspace-attempt"),
    ),
    (
        SetWorkspaceStatus,
        "ensemblr_set_workspace_status",
        Icon::Workspace,
        msg("control-calls-set-workspace-status-pending"),
        msg("control-calls-set-workspace-status-done"),
        msg("control-calls-set-workspace-status-attempt"),
    ),
    (
        MergePullRequest,
        "ensemblr_merge_pull_request",
        Icon::PullRequest,
        msg("control-calls-merge-pull-request-pending"),
        msg("control-calls-merge-pull-request-done"),
        msg("control-calls-merge-pull-request-attempt"),
    ),
    (
        GetWorkspaceStatus,
        "ensemblr_get_workspace_status",
        Icon::Workspace,
        msg("control-calls-get-workspace-status-pending"),
        msg("control-calls-get-workspace-status-done"),
        msg("control-calls-get-workspace-status-attempt"),
    ),
    (
        GetLinkedIssue,
        "ensemblr_get_linked_issue",
        Icon::Workspace,
        msg("control-calls-get-linked-issue-pending"),
        msg("control-calls-get-linked-issue-done"),
        msg("control-calls-get-linked-issue-attempt"),
    ),
    (
        ListProjects,
        "ensemblr_list_projects",
        Icon::Workspace,
        msg("control-calls-list-projects-pending"),
        msg("control-calls-list-projects-done"),
        msg("control-calls-list-projects-attempt"),
    ),
    (
        ListWorkspaces,
        "ensemblr_list_workspaces",
        Icon::Workspace,
        msg("control-calls-list-workspaces-pending"),
        msg("control-calls-list-workspaces-done"),
        msg("control-calls-list-workspaces-attempt"),
    ),
    (
        ListWorktrees,
        "ensemblr_list_worktrees",
        Icon::Worktree,
        msg("control-calls-list-worktrees-pending"),
        msg("control-calls-list-worktrees-done"),
        msg("control-calls-list-worktrees-attempt"),
    ),
    (
        MergeWorktree,
        "ensemblr_merge_worktree",
        Icon::Worktree,
        msg("control-calls-merge-worktree-pending"),
        msg("control-calls-merge-worktree-done"),
        msg("control-calls-merge-worktree-attempt"),
    ),
    (
        DiscardWorktree,
        "ensemblr_discard_worktree",
        Icon::Worktree,
        msg("control-calls-discard-worktree-pending"),
        msg("control-calls-discard-worktree-done"),
        msg("control-calls-discard-worktree-attempt"),
    ),
    (
        ListTabs,
        "ensemblr_list_tabs",
        Icon::Tab,
        msg("control-calls-list-tabs-pending"),
        msg("control-calls-list-tabs-done"),
        msg("control-calls-list-tabs-attempt"),
    ),
    (
        ListTerminals,
        "ensemblr_list_terminals",
        Icon::Terminal,
        msg("control-calls-list-terminals-pending"),
        msg("control-calls-list-terminals-done"),
        msg("control-calls-list-terminals-attempt"),
    ),
    (
        SetName,
        "ensemblr_set_name",
        Icon::Naming,
        msg("control-calls-set-name-pending"),
        msg("control-calls-set-name-done"),
        msg("control-calls-set-name-attempt"),
    ),
    (
        SetBranchName,
        "ensemblr_set_branch_name",
        Icon::Naming,
        msg("control-calls-set-branch-name-pending"),
        msg("control-calls-set-branch-name-done"),
        msg("control-calls-set-branch-name-attempt"),
    ),
    (
        SetSummary,
        "ensemblr_set_summary",
        Icon::Naming,
        msg("control-calls-set-summary-pending"),
        msg("control-calls-set-summary-done"),
        msg("control-calls-set-summary-attempt"),
    ),
    (
        GetConversationStatus,
        "ensemblr_get_conversation_status",
        Icon::Agent,
        msg("control-calls-get-conversation-status-pending"),
        msg("control-calls-get-conversation-status-done"),
        msg("control-calls-get-conversation-status-attempt"),
    ),
    (
        GetLastMessage,
        "ensemblr_get_last_message",
        Icon::Report,
        msg("control-calls-get-last-message-pending"),
        msg("control-calls-get-last-message-done"),
        msg("control-calls-get-last-message-attempt"),
    ),
    (
        ReadConversation,
        "ensemblr_read_conversation",
        Icon::Report,
        msg("control-calls-read-conversation-pending"),
        msg("control-calls-read-conversation-done"),
        msg("control-calls-read-conversation-attempt"),
    ),
    (
        GetWorkspaceDiff,
        "ensemblr_get_workspace_diff",
        Icon::Diff,
        msg("control-calls-get-workspace-diff-pending"),
        msg("control-calls-get-workspace-diff-done"),
        msg("control-calls-get-workspace-diff-attempt"),
    ),
    (
        GetDiffComments,
        "ensemblr_get_diff_comments",
        Icon::Review,
        msg("control-calls-get-diff-comments-pending"),
        msg("control-calls-get-diff-comments-done"),
        msg("control-calls-get-diff-comments-attempt"),
    ),
    (
        AddDiffComments,
        "ensemblr_add_diff_comments",
        Icon::Review,
        msg("control-calls-add-diff-comments-pending"),
        msg("control-calls-add-diff-comments-done"),
        msg("control-calls-add-diff-comments-attempt"),
    ),
    (
        ResolveDiffComments,
        "ensemblr_resolve_diff_comments",
        Icon::Review,
        msg("control-calls-resolve-diff-comments-pending"),
        msg("control-calls-resolve-diff-comments-done"),
        msg("control-calls-resolve-diff-comments-attempt"),
    ),
    (
        StartReview,
        "ensemblr_start_review",
        Icon::Review,
        msg("control-calls-start-review-pending"),
        msg("control-calls-start-review-done"),
        msg("control-calls-start-review-attempt"),
    ),
    (
        LinearListIssues,
        "ensemblr_linear_list_issues",
        Icon::Linear,
        msg("control-calls-linear-list-issues-pending"),
        msg("control-calls-linear-list-issues-done"),
        msg("control-calls-linear-list-issues-attempt"),
    ),
    (
        LinearGetIssue,
        "ensemblr_linear_get_issue",
        Icon::Linear,
        msg("control-calls-linear-get-issue-pending"),
        msg("control-calls-linear-get-issue-done"),
        msg("control-calls-linear-get-issue-attempt"),
    ),
    (
        LinearGetMetadata,
        "ensemblr_linear_get_metadata",
        Icon::Linear,
        msg("control-calls-linear-get-metadata-pending"),
        msg("control-calls-linear-get-metadata-done"),
        msg("control-calls-linear-get-metadata-attempt"),
    ),
    (
        LinearCreateComment,
        "ensemblr_linear_create_comment",
        Icon::Linear,
        msg("control-calls-linear-create-comment-pending"),
        msg("control-calls-linear-create-comment-done"),
        msg("control-calls-linear-create-comment-attempt"),
    ),
    (
        LinearCreateIssue,
        "ensemblr_linear_create_issue",
        Icon::Linear,
        msg("control-calls-linear-create-issue-pending"),
        msg("control-calls-linear-create-issue-done"),
        msg("control-calls-linear-create-issue-attempt"),
    ),
    (
        LinearUpdateIssue,
        "ensemblr_linear_update_issue",
        Icon::Linear,
        msg("control-calls-linear-update-issue-pending"),
        msg("control-calls-linear-update-issue-done"),
        msg("control-calls-linear-update-issue-attempt"),
    ),
    (
        KaneoListIssues,
        "ensemblr_kaneo_list_issues",
        Icon::Review,
        msg("control-calls-kaneo-list-issues-pending"),
        msg("control-calls-kaneo-list-issues-done"),
        msg("control-calls-kaneo-list-issues-attempt"),
    ),
    (
        KaneoGetIssue,
        "ensemblr_kaneo_get_issue",
        Icon::Review,
        msg("control-calls-kaneo-get-issue-pending"),
        msg("control-calls-kaneo-get-issue-done"),
        msg("control-calls-kaneo-get-issue-attempt"),
    ),
    (
        KaneoGetMetadata,
        "ensemblr_kaneo_get_metadata",
        Icon::Review,
        msg("control-calls-kaneo-get-metadata-pending"),
        msg("control-calls-kaneo-get-metadata-done"),
        msg("control-calls-kaneo-get-metadata-attempt"),
    ),
    (
        KaneoCreateComment,
        "ensemblr_kaneo_create_comment",
        Icon::Review,
        msg("control-calls-kaneo-create-comment-pending"),
        msg("control-calls-kaneo-create-comment-done"),
        msg("control-calls-kaneo-create-comment-attempt"),
    ),
    (
        KaneoCreateIssue,
        "ensemblr_kaneo_create_issue",
        Icon::Review,
        msg("control-calls-kaneo-create-issue-pending"),
        msg("control-calls-kaneo-create-issue-done"),
        msg("control-calls-kaneo-create-issue-attempt"),
    ),
    (
        KaneoUpdateIssue,
        "ensemblr_kaneo_update_issue",
        Icon::Review,
        msg("control-calls-kaneo-update-issue-pending"),
        msg("control-calls-kaneo-update-issue-done"),
        msg("control-calls-kaneo-update-issue-attempt"),
    ),
    (
        RecallMemory,
        "ensemblr_recall_memory",
        Icon::Memory,
        msg("control-calls-recall-memory-pending"),
        msg("control-calls-recall-memory-done"),
        msg("control-calls-recall-memory-attempt"),
    ),
    (
        SaveMemory,
        "ensemblr_save_memory",
        Icon::Memory,
        msg("control-calls-save-memory-pending"),
        msg("control-calls-save-memory-done"),
        msg("control-calls-save-memory-attempt"),
    ),
    (
        DeleteMemory,
        "ensemblr_delete_memory",
        Icon::Memory,
        msg("control-calls-delete-memory-pending"),
        msg("control-calls-delete-memory-done"),
        msg("control-calls-delete-memory-attempt"),
    ),
    (
        GetAppSettings,
        "ensemblr_get_app_settings",
        Icon::Settings,
        msg("control-calls-get-app-settings-pending"),
        msg("control-calls-get-app-settings-done"),
        msg("control-calls-get-app-settings-attempt"),
    ),
    (
        UpdateAppSettings,
        "ensemblr_update_app_settings",
        Icon::Settings,
        msg("control-calls-update-app-settings-pending"),
        msg("control-calls-update-app-settings-done"),
        msg("control-calls-update-app-settings-attempt"),
    ),
    (
        AskUserQuestion,
        "ensemblr_ask_user_question",
        Icon::Question,
        msg("control-calls-ask-user-question-pending"),
        msg("control-calls-ask-user-question-done"),
        msg("control-calls-ask-user-question-attempt"),
    ),
    (
        ExitPlanMode,
        "ensemblr_exit_plan_mode",
        Icon::Plan,
        msg("control-calls-exit-plan-mode-pending"),
        msg("control-calls-exit-plan-mode-done"),
        msg("control-calls-exit-plan-mode-attempt"),
    ),
}

/// The launch of a peer Orchestrator.
pub(crate) const PEER: Action = Action {
    icon: ControlIcon::Agent,
    pending: msg("control-calls-peer-pending"),
    done: msg("control-calls-peer-done"),
    attempt: msg("control-calls-peer-attempt"),
};

/// The word of a Child worktree's cut as the end of "Couldn't …".
pub(crate) const CUT_ATTEMPT: Msg = msg("control-calls-cut-attempt");
/// The word of a Child worktree's merge as the end of "Couldn't …".
pub(crate) const MERGE_ATTEMPT: Msg = msg("control-calls-merge-attempt");
/// The word of a Child worktree's discard as the end of "Couldn't …".
pub(crate) const DISCARD_ATTEMPT: Msg = msg("control-calls-discard-attempt");

/// The launch of a Session in the Child worktree `name` which failed before it could be cut.
pub(crate) fn cut_failed(name: &str) -> String {
    tr_with("control-calls-cut-failed", &[("name", name.into())])
}

/// A discard of the worktree `name` that could not finish.
pub(crate) fn discard_failed(name: &str) -> String {
    tr_with("control-calls-discard-failed", &[("name", name.into())])
}

/// The title or branch was kept because the call could not change it.
pub(crate) const TITLE_KEPT: Msg = msg("control-calls-title-kept");
/// The branch name was kept because the call could not change it.
pub(crate) const BRANCH_KEPT: Msg = msg("control-calls-branch-kept");
/// A focus call whose target could not be shown.
pub(crate) const FOCUS_UNAVAILABLE: Msg = msg("control-calls-focus-unavailable");
/// A follow-up that waits for the chat to be ready.
pub(crate) const FOLLOW_UP_DEFERRED: Msg = msg("control-calls-follow-up-deferred");
/// A terminal start that restarted the terminal.
pub(crate) const TERMINAL_RESTARTED: Msg = msg("control-calls-terminal-restarted");
/// A terminal stop in progress.
pub(crate) const TERMINAL_CLOSING: Msg = msg("control-calls-terminal-closing");
/// A terminal stop that finished.
pub(crate) const TERMINAL_CLOSED: Msg = msg("control-calls-terminal-closed");
/// A review start that reused a review Session.
pub(crate) const REVIEW_REUSED: Msg = msg("control-calls-review-reused");
/// A question call whose questions got no answer.
pub(crate) const QUESTIONS_UNANSWERED: Msg = msg("control-calls-questions-unanswered");
/// A job cancel for a job that already ended.
pub(crate) const JOB_ALREADY_FINISHED: Msg = msg("control-calls-job-already-finished");
/// A job cancel whose outcome isn't known.
pub(crate) const CANCELLATION_STATUS_UNKNOWN: Msg =
    msg("control-calls-cancellation-status-unknown");
/// A job cancel that was requested.
pub(crate) const CANCELLATION_REQUESTED: Msg = msg("control-calls-cancellation-requested");
/// A pull request merge that was queued.
pub(crate) const MERGE_QUEUED: Msg = msg("control-calls-merge-queued");
/// A job that failed.
pub(crate) const JOB_FAILED: Msg = msg("control-calls-job-failed");
/// A job that finished.
pub(crate) const JOB_FINISHED: Msg = msg("control-calls-job-finished");
/// A job that was queued.
pub(crate) const JOB_QUEUED: Msg = msg("control-calls-job-queued");
/// A job that started.
pub(crate) const JOB_RUNNING: Msg = msg("control-calls-job-running");

/// Formats a completed wait with the counts `settled` and `pending` as provided.
pub(crate) fn settled(settled: Option<usize>, pending: Option<usize>) -> Option<String> {
    match (
        settled.filter(|count| *count > 0),
        pending.filter(|count| *count > 0),
    ) {
        (Some(settled), Some(pending)) => Some(tr_with(
            "control-calls-settled-and-working",
            &[("settled", settled.into()), ("pending", pending.into())],
        )),
        (Some(settled), None) => Some(tr_with(
            "control-calls-settled",
            &[("count", settled.into())],
        )),
        (None, Some(pending)) => Some(tr_with(
            "control-calls-still-working",
            &[("count", pending.into())],
        )),
        (None, None) => None,
    }
}

/// Formats a wait for `total` known targets, in the tense of `state`.
pub(crate) fn waiting(total: usize, state: &CallState) -> String {
    let count = &[("count", total.into())];
    match state {
        CallState::Done => tr_with("control-calls-wait-done", count),
        CallState::Failed { .. } => tr_with("control-calls-wait-failed", count),
        CallState::Refused => tr_with("control-calls-wait-refused", count),
        CallState::Stopped => tr_with("control-calls-wait-stopped", count),
        CallState::Running | CallState::AwaitingApproval => {
            tr_with("control-calls-wait-running", count)
        }
    }
}

/// Identifies the pull request by `number`.
pub(crate) fn pull_request(number: u64) -> String {
    format!("#{number}")
}

/// Describes a failed job with its process exit code.
pub(crate) fn exit_code(code: i64) -> String {
    tr_with("control-calls-exit-code", &[("code", code.into())])
}

/// A number of things, in words: "1 model", "3 models".
pub(crate) type Noun = fn(usize) -> String;

/// `count` and its noun: models.
pub(crate) fn models(count: usize) -> String {
    tr_with("control-calls-count-models", &[("count", count.into())])
}

/// `count` and its noun: run scripts, as an agent's list names them.
pub(crate) fn scripts(count: usize) -> String {
    tr_with("control-calls-count-scripts", &[("count", count.into())])
}

/// `count` and its noun: terminals.
pub(crate) fn terminals(count: usize) -> String {
    tr_with("control-calls-count-terminals", &[("count", count.into())])
}

/// `count` and its noun: projects.
pub(crate) fn projects(count: usize) -> String {
    tr_with("control-calls-count-projects", &[("count", count.into())])
}

/// `count` and its noun: workspaces.
pub(crate) fn workspaces(count: usize) -> String {
    tr_with("control-calls-count-workspaces", &[("count", count.into())])
}

/// `count` and its noun: child worktrees.
pub(crate) fn worktrees(count: usize) -> String {
    tr_with("control-calls-count-worktrees", &[("count", count.into())])
}

/// `count` and its noun: tabs.
pub(crate) fn tabs(count: usize) -> String {
    tr_with("control-calls-count-tabs", &[("count", count.into())])
}

/// `count` and its noun: files.
pub(crate) fn files(count: usize) -> String {
    tr_with("control-calls-count-files", &[("count", count.into())])
}

/// `count` and its noun: comments.
pub(crate) fn comments(count: usize) -> String {
    tr_with("control-calls-count-comments", &[("count", count.into())])
}

/// `count` and its noun: questions.
pub(crate) fn questions(count: usize) -> String {
    tr_with("control-calls-count-questions", &[("count", count.into())])
}

/// A save that replaced an older memory.
pub(crate) const MEMORY_UPDATED: Msg = msg("control-calls-memory-updated");

/// `count` and its noun: memories.
pub(crate) fn memories(count: usize) -> String {
    tr_with("control-calls-count-memories", &[("count", count.into())])
}

/// `count` and its noun: issues.
pub(crate) fn issues(count: usize) -> String {
    tr_with("control-calls-count-issues", &[("count", count.into())])
}

/// `count` and its noun: teams.
pub(crate) fn teams(count: usize) -> String {
    tr_with("control-calls-count-teams", &[("count", count.into())])
}

/// `count` and its noun: entries.
pub(crate) fn entries(count: usize) -> String {
    tr_with("control-calls-count-entries", &[("count", count.into())])
}

/// `count` and its noun: jobs.
pub(crate) fn jobs(count: usize) -> String {
    tr_with("control-calls-count-jobs", &[("count", count.into())])
}

/// The Setup script, as a terminal's kind.
pub(crate) const SETUP_SCRIPT: Msg = msg("control-calls-setup-script");
/// A Run script, as a terminal's kind.
pub(crate) const RUN_SCRIPT: Msg = msg("control-calls-run-script");
/// A shell, as a terminal's kind.
pub(crate) const SHELL: Msg = msg("control-calls-shell");

/// The visible labels of the settings groups accepted by the Control layer.
pub(crate) const SETTINGS_GROUPS: &[(&str, Msg)] = &[
    ("general", msg("control-calls-group-general")),
    ("models", msg("control-calls-group-models")),
    ("providers", msg("control-calls-group-providers")),
    ("git", msg("control-calls-group-git")),
    ("appearance", msg("control-calls-group-appearance")),
    ("concierge", msg("control-calls-group-concierge")),
    ("experimental", msg("control-calls-group-experimental")),
];
