//! Every operation of the control layer (phase 12's §2.2 and §2.3): the 54
//! MCP tools, in the order Ensemblr 0.2's reference lists them, then the
//! ten served only over `/invoke`, the last five the Concierge Bridge's
//! (ADR 0124, amended by ADR 0126). An op is named in camelCase, as `/invoke`
//! takes it; its tool is `ensemblr_<op in snake_case>` ([`Op::tool`]).

use serde::{Deserialize, Serialize};

use crate::table::{TOOLS, ToolDef};

/// One control-layer operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Op {
    /// `ensemblr_spawn_chat_tab`.
    SpawnChatTab,
    /// `ensemblr_start_conversation`.
    StartConversation,
    /// `ensemblr_send_follow_up`.
    SendFollowUp,
    /// `ensemblr_wait_for_agents`.
    WaitForAgents,
    /// `ensemblr_notify_orchestrator`.
    NotifyOrchestrator,
    /// `ensemblr_message_concierge`.
    MessageConcierge,
    /// `ensemblr_list_models`.
    ListModels,
    /// `ensemblr_close_tab`.
    CloseTab,
    /// `ensemblr_start_terminal`.
    StartTerminal,
    /// `ensemblr_list_run_scripts`.
    ListRunScripts,
    /// `ensemblr_stop_terminal`.
    StopTerminal,
    /// `ensemblr_write_terminal`.
    WriteTerminal,
    /// `ensemblr_read_terminal_output`.
    ReadTerminalOutput,
    /// `ensemblr_run_queued`.
    RunQueued,
    /// `ensemblr_wait_for_job`.
    WaitForJob,
    /// `ensemblr_cancel_job`.
    CancelJob,
    /// `ensemblr_open_tab`.
    OpenTab,
    /// `ensemblr_focus_tab`.
    FocusTab,
    /// `ensemblr_focus_dock_tab`.
    FocusDockTab,
    /// `ensemblr_focus_panel`.
    FocusPanel,
    /// `ensemblr_focus_workspace`.
    FocusWorkspace,
    /// `ensemblr_create_workspace`.
    CreateWorkspace,
    /// `ensemblr_set_workspace_status`.
    SetWorkspaceStatus,
    /// `ensemblr_merge_pull_request`.
    MergePullRequest,
    /// `ensemblr_get_workspace_status`.
    GetWorkspaceStatus,
    /// `ensemblr_list_projects`.
    ListProjects,
    /// `ensemblr_list_workspaces`.
    ListWorkspaces,
    /// `ensemblr_list_worktrees`.
    ListWorktrees,
    /// `ensemblr_merge_worktree`.
    MergeWorktree,
    /// `ensemblr_discard_worktree`.
    DiscardWorktree,
    /// `ensemblr_list_tabs`.
    ListTabs,
    /// `ensemblr_list_terminals`.
    ListTerminals,
    /// `ensemblr_set_name`.
    SetName,
    /// `ensemblr_set_branch_name`.
    SetBranchName,
    /// `ensemblr_set_summary`.
    SetSummary,
    /// `ensemblr_get_conversation_status`.
    GetConversationStatus,
    /// `ensemblr_get_last_message`.
    GetLastMessage,
    /// `ensemblr_read_conversation`.
    ReadConversation,
    /// `ensemblr_get_workspace_diff`.
    GetWorkspaceDiff,
    /// `ensemblr_get_diff_comments`.
    GetDiffComments,
    /// `ensemblr_add_diff_comments`.
    AddDiffComments,
    /// `ensemblr_resolve_diff_comments`.
    ResolveDiffComments,
    /// `ensemblr_start_review`.
    StartReview,
    /// `ensemblr_linear_list_issues`.
    LinearListIssues,
    /// `ensemblr_linear_get_issue`.
    LinearGetIssue,
    /// `ensemblr_linear_get_metadata`.
    LinearGetMetadata,
    /// `ensemblr_linear_create_comment`.
    LinearCreateComment,
    /// `ensemblr_linear_create_issue`.
    LinearCreateIssue,
    /// `ensemblr_linear_update_issue`.
    LinearUpdateIssue,
    /// `ensemblr_kaneo_list_issues`.
    KaneoListIssues,
    /// `ensemblr_kaneo_get_issue`.
    KaneoGetIssue,
    /// `ensemblr_kaneo_get_metadata`.
    KaneoGetMetadata,
    /// `ensemblr_kaneo_create_comment`.
    KaneoCreateComment,
    /// `ensemblr_kaneo_create_issue`.
    KaneoCreateIssue,
    /// `ensemblr_kaneo_update_issue`.
    KaneoUpdateIssue,
    /// `ensemblr_save_memory`.
    SaveMemory,
    /// `ensemblr_recall_memory`.
    RecallMemory,
    /// `ensemblr_delete_memory`.
    DeleteMemory,
    /// `ensemblr_get_app_settings`.
    GetAppSettings,
    /// `ensemblr_update_app_settings`.
    UpdateAppSettings,
    /// `ensemblr_ask_user_question`.
    AskUserQuestion,
    /// `ensemblr_exit_plan_mode`.
    ExitPlanMode,
    /// `/invoke` only: the per-turn blocks.
    GetSessionBrief,
    /// `/invoke` only: a tool call's verdict.
    CheckPlanModeTool,
    /// `/invoke` only: the tools a Session holds.
    ReportToolInventory,
    /// `/invoke` only: text with the secrets and tokens taken out.
    RedactText,
    /// `/invoke` only: the Workspace's Linear issue.
    GetLinkedIssue,
    /// `/invoke` only, the Bridge token's: a Concierge Task token.
    MintConciergeToken,
    /// `/invoke` only, the Bridge token's: a Concierge Task token goes.
    ReleaseConciergeToken,
    /// `/invoke` only, the Bridge token's: the long poll for agents'
    /// messages.
    TakeConciergeMessages,
    /// `/invoke` only, the Bridge token's: approve one exact settings patch.
    ApproveConciergeSettings,
    /// `/invoke` only, the Bridge token's: renew a Concierge Task token.
    RenewConciergeToken,
    /// Exchange app-update readiness with the Concierge daemon.
    ExchangeUpdates,
    /// `/invoke` only, the Bridge token's: every Ensemblr Project, for
    /// Concierge's picker.
    ListConciergeProjects,
    /// `/invoke` only, the Bridge token's: the all-repositories memories,
    /// for a Concierge Task's prompt.
    ListSharedMemories,
}

impl Op {
    /// Every op, in table order.
    pub const ALL: [Self; 75] = [
        Self::SpawnChatTab,
        Self::StartConversation,
        Self::SendFollowUp,
        Self::WaitForAgents,
        Self::NotifyOrchestrator,
        Self::MessageConcierge,
        Self::ListModels,
        Self::CloseTab,
        Self::StartTerminal,
        Self::ListRunScripts,
        Self::StopTerminal,
        Self::WriteTerminal,
        Self::ReadTerminalOutput,
        Self::RunQueued,
        Self::WaitForJob,
        Self::CancelJob,
        Self::OpenTab,
        Self::FocusTab,
        Self::FocusDockTab,
        Self::FocusPanel,
        Self::FocusWorkspace,
        Self::CreateWorkspace,
        Self::SetWorkspaceStatus,
        Self::MergePullRequest,
        Self::GetWorkspaceStatus,
        Self::ListProjects,
        Self::ListWorkspaces,
        Self::ListWorktrees,
        Self::MergeWorktree,
        Self::DiscardWorktree,
        Self::ListTabs,
        Self::ListTerminals,
        Self::SetName,
        Self::SetBranchName,
        Self::SetSummary,
        Self::GetConversationStatus,
        Self::GetLastMessage,
        Self::ReadConversation,
        Self::GetWorkspaceDiff,
        Self::GetDiffComments,
        Self::AddDiffComments,
        Self::ResolveDiffComments,
        Self::StartReview,
        Self::LinearListIssues,
        Self::LinearGetIssue,
        Self::LinearGetMetadata,
        Self::LinearCreateComment,
        Self::LinearCreateIssue,
        Self::LinearUpdateIssue,
        Self::KaneoListIssues,
        Self::KaneoGetIssue,
        Self::KaneoGetMetadata,
        Self::KaneoCreateComment,
        Self::KaneoCreateIssue,
        Self::KaneoUpdateIssue,
        Self::SaveMemory,
        Self::RecallMemory,
        Self::DeleteMemory,
        Self::GetAppSettings,
        Self::UpdateAppSettings,
        Self::AskUserQuestion,
        Self::ExitPlanMode,
        Self::GetSessionBrief,
        Self::CheckPlanModeTool,
        Self::ReportToolInventory,
        Self::RedactText,
        Self::GetLinkedIssue,
        Self::MintConciergeToken,
        Self::ReleaseConciergeToken,
        Self::TakeConciergeMessages,
        Self::ApproveConciergeSettings,
        Self::RenewConciergeToken,
        Self::ExchangeUpdates,
        Self::ListConciergeProjects,
        Self::ListSharedMemories,
    ];

    /// Its row of the table.
    #[must_use]
    pub fn def(self) -> &'static ToolDef {
        // The table has a row per op in `ALL`'s order (its test checks), so
        // `get` always finds it; the fallback only keeps this total.
        let [.., last] = &TOOLS;
        TOOLS.get(self as usize).unwrap_or(last)
    }

    /// Its name as `/invoke` takes it: `sendFollowUp`.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.def().name
    }

    /// Its MCP tool, `ensemblr_send_follow_up`; `None` for the twelve ops
    /// served only over `/invoke`.
    #[must_use]
    pub fn tool(self) -> Option<&'static str> {
        self.def().tool
    }

    /// The op `/invoke` names `name` (camelCase).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        TOOLS.iter().find(|def| def.name == name).map(|def| def.op)
    }

    /// The op of the MCP tool `tool` (`ensemblr_send_follow_up`); never one
    /// of the `/invoke`-only eleven.
    #[must_use]
    pub fn from_tool(tool: &str) -> Option<Self> {
        TOOLS
            .iter()
            .find(|def| def.tool == Some(tool))
            .map(|def| def.op)
    }
}
