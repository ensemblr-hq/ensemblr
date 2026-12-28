//! How the daemon describes Sessions: the summary every client follows,
//! the changes a Session's own subscribers get, coalesced per frame, and
//! what one starts from or catches up with (ADR 0108).

use ensemblr_core::catalogue::ModelEntry;
use std::path::PathBuf;

use ensemblr_core::connector::{
    ConnectorKind, ConnectorLock, ConnectorSetting, ConnectorSource, ConnectorStatus,
};
use ensemblr_core::failure::{ContinueBy, FailureDetail, StartCause};
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::{AskReason, PermissionMode};
use ensemblr_core::plan::PlanRecord;
use ensemblr_core::timeline::{QuestionItem, TimelineEntry, TimelineSeq, TurnFailure};
use ensemblr_core::{
    AutomationRef, BranchOrigin, HarnessId, SessionId, ThinkingLevel, WorkspaceId, WorktreeId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::activity::{ActivityBrief, SessionActivity};

use crate::failure::ResumeProblem;

/// The longest [`SessionSummary::last_line`], in characters.
pub const LAST_LINE_MAX: usize = 120;

/// A Session as every client sees it, on screen or not: its state, unread
/// count and last line (ADR 0108).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionSummary {
    /// Its id.
    pub id: SessionId,
    /// Its Workspace.
    pub workspace: WorkspaceId,
    /// Its Harness.
    pub harness: HarnessId,
    /// The model id it runs on now; `None` for its Harness's default.
    pub model: Option<String>,
    /// Its thinking level now; `None` for its model's default.
    pub thinking: Option<ThinkingLevel>,
    /// Its chat tab's name, once it has one.
    pub name: Option<String>,
    /// What it is doing.
    pub state: SessionState,
    /// How many entries arrived since the user last read it
    /// (`Request::MarkRead`); those from before the daemon last started
    /// count as one.
    pub unread: u32,
    /// The last line of what it said, at most [`LAST_LINE_MAX`]
    /// characters.
    pub last_line: String,
    /// How many messages wait in its queue (spec 8).
    pub queued: u32,
    /// How full its context window is, where its Harness says (spec 9).
    /// A summary an older daemon sent may also carry `cost_micros` and
    /// `plan`, which nothing reads any more: serde skips them.
    pub context: Option<ContextUsage>,
    /// Its chat tab's place among its Workspace's: tabs sort by `(rank,
    /// id)` (phase 8, `ensemblr_core::SessionRecord::rank`).
    pub rank: String,
    /// Plan Mode and AFK (phase 11): the tab's tint and the composer's
    /// toggles.
    pub modes: SessionModes,
    /// When it was closed, in milliseconds since the Unix epoch, for the
    /// Closed tabs list; `None` while open, or closed before the daemon
    /// recorded the time.
    pub closed_at: Option<i64>,
    /// Where it sits in its delegation tree: 0 for an Orchestrator or a
    /// chat the user opened, 1 for a Manager, 2 for a Leaf. A sub-agent's
    /// tab has no composer until the user promotes it
    /// (`Request::PromoteSession`).
    pub depth: u8,
    /// The Session that started it, for a sub-agent (depth 1 or 2); `None`
    /// for a root, a promoted sub-agent included. Its chat tab sits in its
    /// parent's group, and the Agents panel nests it under its parent.
    #[serde(default)]
    pub parent: Option<SessionId>,
    /// The Child worktree it runs in; `None` is the root worktree.
    pub worktree: Option<WorktreeId>,
    /// Marks for the Session's goal and background work.
    pub activity: ActivityBrief,
    /// Why its Harness did not start or resume. Live state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<SessionProblem>,
    /// The Continue at reset armed for this Session. Live state.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continue_at: Option<ContinueAt>,
    /// When the Harness last spoke, in Unix milliseconds, while the turn
    /// is Not responding. Absent outside that live status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unresponsive_since: Option<i64>,
    /// The automation run that started it, for a root Session an automation
    /// opened (ADR 0251); `None` for one the user opened and for a
    /// sub-agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_by_automation: Option<AutomationRef>,
}

/// A Continue at reset armed on a Session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContinueAt {
    /// When it sends, in milliseconds since the Unix epoch.
    pub at: i64,
    /// Who armed it.
    pub by: ContinueBy,
}

/// Why a Session's Harness did not start or resume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionProblem {
    /// Which operation failed and why.
    pub kind: ProblemKind,
    /// The Harness’s detail about the failure, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<FailureDetail>,
}

/// The code for a Session's start or resume problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum ProblemKind {
    /// The Harness did not start.
    StartFailed {
        /// Why it did not start.
        cause: StartCause,
    },
    /// The Harness did not resume.
    ResumeFailed {
        /// Why it did not resume.
        reason: ResumeProblem,
    },
}

impl SessionSummary {
    /// A Session of `workspace` on `harness` that has said nothing yet.
    #[must_use]
    pub const fn new(
        id: SessionId,
        workspace: WorkspaceId,
        harness: HarnessId,
        model: Option<String>,
        state: SessionState,
    ) -> Self {
        Self {
            id,
            workspace,
            harness,
            model,
            thinking: None,
            name: None,
            state,
            unread: 0,
            last_line: String::new(),
            queued: 0,
            context: None,
            rank: String::new(),
            modes: SessionModes::OFF,
            closed_at: None,
            depth: 0,
            parent: None,
            worktree: None,
            activity: ActivityBrief::EMPTY,
            problem: None,
            continue_at: None,
            unresponsive_since: None,
            started_by_automation: None,
        }
    }

    /// Whether its unread entries ask for the user's attention: the dot
    /// and the heavier name on its tab, its Workspace's row and card (ADR
    /// 0158). Only a Session the user talks to (depth 0) asks, and only
    /// once its turn finished, asked something or failed: never while a
    /// turn runs, and never a sub-agent, which reports to its parent.
    #[must_use]
    pub const fn shows_unread(&self) -> bool {
        self.depth == 0
            && self.unread > 0
            && !matches!(
                self.state,
                SessionState::Starting | SessionState::Running | SessionState::Closed
            )
    }
}

/// How full a Session's context window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextUsage {
    /// Tokens in it.
    pub used: u64,
    /// Tokens it holds.
    pub window: u64,
}

/// What a Session is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SessionState {
    /// Its Harness is starting.
    Starting,
    /// A turn runs.
    Running,
    /// A turn waits for the user to answer a permission request.
    AwaitingApproval,
    /// A turn waits for the user to answer Questions.
    AwaitingAnswer,
    /// Its plan waits for the user's review: no turn runs, and it takes no
    /// message until the plan is decided (phase 11).
    AwaitingPlanReview,
    /// No turn runs; it takes a message.
    Idle,
    /// Its last turn failed, or its Harness exited. It takes a message
    /// again: a Harness that exited starts again, resumed.
    Failed {
        /// Why.
        failure: TurnFailure,
    },
    /// It was closed, and takes no message.
    Closed,
}

impl SessionState {
    /// Whether a turn is under way: the Harness is starting, a turn runs, or
    /// one waits for the user to answer. A plan under review is not one.
    /// Returns the answer for this state.
    #[must_use]
    pub const fn in_turn(&self) -> bool {
        matches!(
            self,
            Self::Starting | Self::Running | Self::AwaitingApproval | Self::AwaitingAnswer
        )
    }

    /// Returns the word for this state that the CLI prints and a control
    /// tool's wait or status answers with.
    #[must_use]
    pub const fn word(&self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Running => "running",
            Self::AwaitingApproval => "awaiting-approval",
            Self::AwaitingAnswer => "awaiting-answer",
            Self::AwaitingPlanReview => "awaiting-plan-review",
            Self::Idle => "idle",
            Self::Failed { .. } => "failed",
            Self::Closed => "closed",
        }
    }
}

/// One change to a Session, for its subscribers. A frame carries a list
/// of them, in order; consecutive appends to one block arrive merged.
#[expect(
    clippy::large_enum_variant,
    reason = "the summary variant is the rare one and boxing it would change every constructor"
)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionChange {
    /// A live block starts: text the Harness is still writing.
    Begin {
        /// Its number, unique in the Session.
        block: u32,
        /// What it holds.
        kind: LiveKind,
    },
    /// More of a live block.
    Append {
        /// The block.
        block: u32,
        /// What it adds.
        text: String,
    },
    /// An entry was added to the timeline.
    Entry {
        /// The entry.
        entry: TimelineEntry,
        /// The live block it replaces, which ends with it.
        completes: Option<u32>,
    },
    /// The Session's summary changed.
    Summary {
        /// The summary as it is now.
        summary: SessionSummary,
    },
    /// The Session's live background work, goal or activity capabilities changed.
    Activity(SessionActivity),
    /// What the Session waits on or offers changed: its latest value.
    Detail {
        /// The detail as it is now.
        detail: Box<SessionDetail>,
    },
}

/// What a live block holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LiveKind {
    /// Answer text.
    Text,
    /// Thinking.
    Thinking,
    /// A tool call's input, as JSON being written.
    ToolInput {
        /// The call's id.
        call: String,
        /// The tool.
        tool: String,
    },
}

/// A live block as it stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveBlock {
    /// Its number.
    pub block: u32,
    /// What it holds.
    pub kind: LiveKind,
    /// Its text so far.
    pub text: String,
}

/// A Session as a subscriber starts from, or catches up with after it
/// fell behind (`session_resync`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionView {
    /// Its summary.
    pub summary: SessionSummary,
    /// What it waits on and offers.
    pub detail: SessionDetail,
    /// The latest entries the daemon holds in memory, oldest first.
    pub entries: Vec<TimelineEntry>,
    /// The blocks still being written, oldest first.
    pub live: Vec<LiveBlock>,
    /// Whether older entries exist than `entries` holds; phase 8 pages
    /// them from the store.
    pub earlier: bool,
}

/// What a Session waits on and offers, for the client that shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionDetail {
    /// The permission requests waiting for the user, oldest first.
    pub approvals: Vec<PendingApproval>,
    /// The Questions waiting for the user, oldest first.
    pub questions: Vec<PendingQuestion>,
    /// The messages waiting to be sent, in the order they go.
    pub queue: Vec<QueuedMessage>,
    /// The models its Harness offers, which it may move to.
    pub models: Vec<ModelEntry>,
    /// The slash commands it offers, where its Harness says.
    pub commands: Vec<SlashCommandInfo>,
    /// The tools it loaded; `None` where its Harness doesn't say (spec 3).
    pub tools: Option<Vec<String>>,
    /// The MCP servers it loaded; `None` where its Harness doesn't say.
    pub mcp_servers: Option<Vec<McpServerInfo>>,
    /// Its Workspace's Permission mode now.
    pub mode: PermissionMode,
    /// The Session it was branched from.
    pub branch_of: Option<BranchOrigin>,
    /// Its Harness can branch it.
    pub can_branch: bool,
    /// Its plan, once it submitted one (phase 11): the review bar shows it
    /// while it is pending; `ReadPlan` has the Markdown.
    pub plan: Option<PlanRecord>,
    /// Its linked directories, in order (phase 11).
    pub linked: Vec<PathBuf>,
    /// They changed while a turn ran: they apply on the next send.
    pub links_pending: bool,
    /// The Session's live background work, goal and capabilities.
    pub activity: SessionActivity,
}

/// A permission request waiting for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingApproval {
    /// Its id, which `Request::AnswerApproval` names.
    pub request: String,
    /// The tool.
    pub tool: String,
    /// Its input.
    pub input: Value,
    /// Why the user is asked.
    pub reason: AskReason,
    /// The Subagent call it comes from, for a Subagent's request.
    pub parent_call: Option<String>,
}

/// Questions waiting for the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingQuestion {
    /// Its id, which `Request::AnswerQuestion` names.
    pub request: String,
    /// The Questions, in order.
    pub questions: Vec<QuestionItem>,
    /// The Subagent call it comes from.
    pub parent_call: Option<String>,
}

/// Who has a queued message a client asked to edit (`Request::TakeQueued`),
/// from the daemon's own records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum Taken {
    /// This take, now or from an earlier ask whose answer was lost.
    You {
        /// The whole message, attachments and links included.
        message: Message,
    },
    /// The Session: the message was sent.
    Session,
    /// Another take, another window's say.
    Another,
    /// Nobody the daemon knows of: it restarted since a take, the message was
    /// removed from the queue, or this take got it too long ago for the daemon
    /// to still have it.
    Unknown,
}

/// A message waiting in a Session's queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedMessage {
    /// The message, with its attachments (phase 8).
    pub message: Message,
    /// The id the client that sent it picked, which its `UserPrompt`
    /// carries once it is sent (r12); for a message sent without one, the
    /// id the daemon picked as it queued it, so `Request::SendQueued` and
    /// `EditQueue`'s `base` can name it. Only a row from before that has
    /// none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_id: Option<PromptId>,
    /// The queue is held: a stop, a failed send or a restart parked it,
    /// and `Request::ResumeQueue` lets it go again.
    pub parked: bool,
}

/// A slash command a Session offers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlashCommandInfo {
    /// Its name, without the slash.
    pub name: String,
    /// What it does, as the Harness says.
    pub description: String,
}

/// An MCP server a Session loads: one of its Connectors (ADR 0145).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct McpServerInfo {
    /// Its name.
    pub name: String,
    /// Its Harness's word for its state: `connected`, `failed`,
    /// `needs-auth`, `pending`; `unknown` before the Session started.
    pub status: String,
    /// That state, as Ensemblr reads it.
    pub state: ConnectorStatus,
    /// Why it didn't connect, in its Harness's words.
    pub error: Option<String>,
    /// How many tools it offered, where its Harness says.
    pub tools: Option<u32>,
    /// Where its definition comes from.
    pub source: ConnectorSource,
    /// What reaches it.
    pub kind: ConnectorKind,
    /// Its setting for this Session.
    #[serde(with = "ensemblr_core::connector::setting_word")]
    pub setting: ConnectorSetting,
    /// Why the setting can't change, when it can't.
    pub lock: Option<ConnectorLock>,
}

impl McpServerInfo {
    /// A server known only by its name and its Harness's word for its
    /// state: Allowed, nothing else said.
    #[must_use]
    pub fn named(name: impl Into<String>, status: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            status: status.into(),
            state: ConnectorStatus::Unknown,
            error: None,
            tools: None,
            source: ConnectorSource::Other,
            kind: ConnectorKind::ProgramOnThisComputer,
            setting: ConnectorSetting::Allowed,
            lock: None,
        }
    }
}

/// What a Session is opened with (`Request::StartSession`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewSession {
    /// Its Workspace, which must be live.
    pub workspace: WorkspaceId,
    /// The id it takes, which no Session has; `None` lets the daemon pick.
    /// The app names it, so its draft tab knows the Session's summary when
    /// it lands before the answer.
    pub id: Option<SessionId>,
    /// The model id; its Harness follows from it (ADR 0110). `None` takes
    /// config.json's `app.models.defaultModel`, else the first Ready
    /// Harness's default.
    pub model: Option<String>,
    /// The thinking level; `None` takes config.json's, else the model's.
    pub thinking: Option<ThinkingLevel>,
    /// The first message, sent once it is open, with its attachments
    /// (phase 8).
    pub prompt: Option<Message>,
    /// The id the client picked for `prompt`, which its recorded
    /// `UserPrompt` carries back (r12).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_id: Option<PromptId>,
    /// Its modes from the start, as the draft tab set them (phase 11):
    /// both on is Plan Mode.
    pub modes: Option<SessionModes>,
    /// Its linked directories from the start (phase 11).
    pub linked: Vec<PathBuf>,
    /// The Child worktree it runs in for its whole life; `None` is the
    /// root worktree. It must be live and the Workspace's own (ADR 0205).
    pub worktree: Option<WorktreeId>,
}

/// One page of a Session's timeline (`Request::ReadTimeline`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelinePage {
    /// The entries, oldest first: every entry in the range, a Subagent's
    /// own among them (`parent_call`).
    pub entries: Vec<TimelineEntry>,
    /// Older entries exist than the page holds.
    pub more: bool,
    /// Newer entries exist than the page holds (phase 8): never for the
    /// latest page.
    pub more_after: bool,
}

/// One of the user's prompts in a Session's timeline, a Steer among them,
/// as far as a list of every one needs it: where it is and how it starts
/// (`Request::ReadPrompts`). A Subagent's prompt is never one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelinePrompt {
    /// Its entry.
    pub seq: TimelineSeq,
    /// The start of what it says: its text from the first that isn't
    /// blank, at most 300 characters.
    pub text: String,
    /// The start of the agent's answer to it: its first top-level text
    /// before the next prompt, Markdown, at most 600 characters. Empty
    /// while there is none.
    pub reply: String,
}

/// The user's answer to Questions (`Request::AnswerQuestion`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QuestionAnswer {
    /// One reply per Question, in order.
    Replies {
        /// The replies.
        replies: Vec<QuestionReply>,
    },
    /// The user declined to answer.
    Decline,
}

/// The reply to one Question.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionReply {
    /// The labels of the options picked.
    pub picked: Vec<String>,
    /// An answer in the user's own words.
    pub other: Option<String>,
    /// Notes on the choice.
    pub notes: Option<String>,
}

/// What the daemon has done since it started: counters a client reads
/// twice and subtracts (the bench, ADR 0108).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonMetrics {
    /// Events read from Harnesses.
    pub events_in: u64,
    /// Of those, text, thinking and tool-input deltas.
    pub deltas_in: u64,
    /// Timeline entries written to the store.
    pub entries_stored: u64,
    /// Store transactions that wrote them.
    pub store_commits: u64,
    /// Store transactions that failed.
    pub store_failures: u64,
    /// Update frames written to clients.
    pub frames_out: u64,
    /// Bytes of those frames.
    pub bytes_out: u64,
    /// Session subscribers that fell behind and got a resync.
    pub resyncs: u64,
    /// Sessions with a Harness running now.
    pub sessions: u64,
}

#[cfg(test)]
mod tests {
    use ensemblr_core::HarnessId;
    use ensemblr_core::timeline::TurnFailure;

    use super::{SessionState, SessionSummary};

    fn summary(state: SessionState, unread: u32, depth: u8) -> SessionSummary {
        SessionSummary {
            unread,
            depth,
            ..SessionSummary::new(
                "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d70".parse().unwrap(),
                "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap(),
                HarnessId::ClaudeCode,
                None,
                state,
            )
        }
    }

    #[test]
    fn a_chat_shows_unread_once_its_turn_finished_asked_or_failed() {
        let failed = SessionState::Failed {
            failure: TurnFailure::Billing,
        };
        for state in [
            SessionState::Idle,
            SessionState::AwaitingApproval,
            SessionState::AwaitingAnswer,
            SessionState::AwaitingPlanReview,
            failed,
        ] {
            assert!(summary(state, 2, 0).shows_unread(), "{state:?}");
            assert!(!summary(state, 0, 0).shows_unread(), "{state:?} read");
        }
    }

    #[test]
    fn a_working_closed_or_sub_agent_session_never_shows_unread() {
        for state in [
            SessionState::Starting,
            SessionState::Running,
            SessionState::Closed,
        ] {
            assert!(!summary(state, 5, 0).shows_unread(), "{state:?}");
        }
        for depth in [1, 2] {
            assert!(!summary(SessionState::Idle, 5, depth).shows_unread());
            assert!(!summary(SessionState::AwaitingApproval, 5, depth).shows_unread());
        }
    }
}
