//! The arguments of the conversation ops (Builder C): delegation, waits,
//! reports, naming, the record of a conversation, reviews, questions and
//! plans. Field names and required flags are frozen by the conformance
//! test; the doc comments are what the model reads, and [`Args::check`]'s
//! rules are C's.

use schemars::JsonSchema;
use serde::Deserialize;

use super::invalid;
use crate::envelope::Envelope;

/// `ensemblr_spawn_chat_tab`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SpawnChatTab {
    /// The new chat tab's title.
    pub title: Option<String>,
}

/// `ensemblr_start_conversation`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StartConversation {
    /// What the new conversation is asked to do.
    pub prompt: String,
    /// Start it with AFK on (the Concierge only).
    pub afk_mode: Option<bool>,
    /// An empty chat tab from `spawn_chat_tab` to start it in.
    pub chat_tab_id: Option<String>,
    /// The model id, from `list_models`; inherited when left out.
    pub model: Option<String>,
    /// Start a peer orchestrator rather than a sub-agent; needs `title`.
    pub peer: Option<bool>,
    /// Start it in Plan Mode (the Concierge only).
    pub plan_mode: Option<bool>,
    /// A thinking level on the model's own ladder.
    pub thinking_level: Option<String>,
    /// The chat tab's title.
    pub title: Option<String>,
    /// Wait for its first report before answering.
    pub wait: Option<bool>,
    /// The Workspace to start it in (the Concierge only).
    pub workspace_id: Option<String>,
}

/// `ensemblr_send_follow_up`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SendFollowUp {
    /// The conversation to send it to.
    pub agent_session_id: String,
    /// The message.
    pub prompt: String,
    /// Wait for its report before answering.
    pub wait: Option<bool>,
}

/// When a wait ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WaitMode {
    /// When the first target settles.
    First,
    /// When every target has settled.
    All,
}

/// How much of each report a wait carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reports {
    /// The whole last message.
    Full,
    /// Its start.
    Brief,
}

/// `ensemblr_wait_for_agents`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct WaitForAgents {
    /// The conversations to wait on; your own live sub-agents when left
    /// out.
    pub targets: Option<Vec<String>>,
    /// `first` (the default) or `all`.
    pub mode: Option<WaitMode>,
    /// `full` (the default) or `brief`.
    pub reports: Option<Reports>,
    /// How long to wait, at most 300000.
    pub timeout_ms: Option<u64>,
}

/// Why a sub-agent tells its orchestrator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NotifyReason {
    /// It needs a decision to go on.
    NeedDecision,
    /// It can't go on.
    Blocked,
    /// Where it stands.
    Progress,
    /// It finished.
    Done,
}

/// `ensemblr_notify_orchestrator`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct NotifyOrchestrator {
    /// Why.
    pub reason: NotifyReason,
    /// What the orchestrator should read.
    pub message: String,
}

/// Why a Workspace agent writes to the Concierge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConciergeReason {
    /// It needs a decision to go on.
    NeedDecision,
    /// It can't go on.
    Blocked,
    /// The brief it was given is wrong.
    BriefWrong,
    /// Where it stands.
    Progress,
    /// It finished.
    Done,
}

/// `ensemblr_message_concierge`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MessageConcierge {
    /// Why.
    pub reason: ConciergeReason,
    /// The message, at most 4000 characters.
    pub message: String,
}

/// `ensemblr_list_models`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ListModels {}

/// `ensemblr_close_tab`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CloseTab {
    /// The chat tab to close.
    pub chat_tab_id: String,
}

/// `ensemblr_list_tabs`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ListTabs {
    /// Another Workspace's tabs; your own when left out.
    pub workspace_id: Option<String>,
}

/// `ensemblr_set_name`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetName {
    /// Your chat tab's title.
    pub title: String,
}

/// `ensemblr_set_branch_name`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetBranchName {
    /// The Workspace's name and branch, at most 120 characters.
    pub name: String,
    /// The user asked for this name, so it replaces one already set.
    pub user_requested: Option<bool>,
}

/// `ensemblr_set_summary`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SetSummary {
    /// A short title, at most 80 characters.
    pub title: String,
    /// What was done, at most 4000 characters.
    pub summary: String,
}

/// `ensemblr_get_conversation_status`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GetConversationStatus {
    /// The conversation; your own when left out.
    pub agent_session_id: Option<String>,
}

/// `ensemblr_get_last_message`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GetLastMessage {
    /// The conversation.
    pub agent_session_id: String,
}

/// `ensemblr_read_conversation`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReadConversation {
    /// The conversation.
    pub agent_session_id: String,
    /// Only how many entries it has; read this first.
    pub stat: Option<bool>,
    /// A page starting at this entry.
    pub from_ordinal: Option<u64>,
    /// This one entry, whole.
    pub ordinal: Option<u64>,
}

/// `ensemblr_start_review`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct StartReview {
    /// The review tab's title.
    pub title: Option<String>,
}

/// One option of a question.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct QuestionOption {
    /// What the user picks, distinct within the question.
    pub label: String,
    /// What picking it means.
    pub description: Option<String>,
}

/// One question.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Question {
    /// The question.
    pub question: String,
    /// A short header, at most 64 characters.
    pub header: Option<String>,
    /// Two to six options.
    pub options: Vec<QuestionOption>,
    /// The user may pick more than one.
    pub multi_select: Option<bool>,
}

/// `ensemblr_ask_user_question`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AskUserQuestion {
    /// One to four questions.
    pub questions: Vec<Question>,
}

/// `ensemblr_exit_plan_mode`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExitPlanMode {
    /// The plan's title, at most 80 characters.
    pub title: String,
    /// The whole plan, as Markdown, at most 60000 characters.
    pub plan: String,
}

/// `getSessionBrief` (`/invoke` only).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetSessionBrief {}

/// `reportToolInventory` (`/invoke` only).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReportToolInventory {
    /// Every tool the Session holds, by name.
    pub tools: Vec<String>,
}

/// The conversation ops' arguments, a variant per op, each its op's struct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    SpawnChatTab(SpawnChatTab),
    StartConversation(StartConversation),
    SendFollowUp(SendFollowUp),
    WaitForAgents(WaitForAgents),
    NotifyOrchestrator(NotifyOrchestrator),
    MessageConcierge(MessageConcierge),
    ListModels(ListModels),
    CloseTab(CloseTab),
    ListTabs(ListTabs),
    SetName(SetName),
    SetBranchName(SetBranchName),
    SetSummary(SetSummary),
    GetConversationStatus(GetConversationStatus),
    GetLastMessage(GetLastMessage),
    ReadConversation(ReadConversation),
    StartReview(StartReview),
    AskUserQuestion(AskUserQuestion),
    ExitPlanMode(ExitPlanMode),
    GetSessionBrief(GetSessionBrief),
    ReportToolInventory(ReportToolInventory),
}

impl Args {
    /// The rules the schema can't say (C completes them: a peer refuses
    /// `wait`, `afkMode` refuses `wait`, `planMode` and `afkMode` never
    /// both, the questionnaire's counts, distinct and reserved labels).
    ///
    /// # Errors
    ///
    /// `invalid-args` naming the rule.
    pub fn check(&self) -> Result<(), Envelope> {
        match self {
            Self::StartConversation(args) if args.peer == Some(true) && args.title.is_none() => {
                Err(invalid("A peer conversation needs a `title`."))
            }
            _ => Ok(()),
        }
    }
}
