//! Phase 11's part of the wire: Plan Mode and AFK, plans and their review,
//! checkpoints, linked directories and the compute queue. Each shared enum
//! takes one variant that holds this phase's own, tagged by `agent`:
//! [`crate::Request::Agent`] (`{"type":"agent","agent":"answer_plan",…}`),
//! [`crate::Response::Agent`], [`crate::Update::Agent`], and
//! [`crate::Failure::Agent`] (`{"code":"agent","problem":…}`).
//!
//! [`AgentRequest::SubscribeQueue`] opens a subscription: its answer holds
//! every job, then each [`AgentUpdate::QueueChanged`] holds all of them
//! again, the latest per frame (ADR 0108).
//!
//! What else changes for this phase rides the shared types:
//! `SessionSummary.modes` (the tab's tint, the toggles),
//! `SessionState::AwaitingPlanReview` (Needs you), `SessionDetail.{plan,
//! linked, links_pending}`, `NewSession.{modes, linked}`, and
//! `AttachmentProblem::FolderOutsideWorkspace` (the "Link directory…"
//! offer).

use std::path::PathBuf;

use ensemblr_core::checkpoint::TurnId;
use ensemblr_core::connector::ConnectorSetting;
use ensemblr_core::links::LinkProblem;
use ensemblr_core::message::Message;
use ensemblr_core::modes::{ModeChange, SessionModes};
use ensemblr_core::plan::PlanRecord;
use ensemblr_core::queue::{JobId, JobOwner};
use ensemblr_core::{SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::info::FileChange;
use crate::session::{McpServerInfo, SessionSummary};

/// A phase 11 request. The comment on each names its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "agent", rename_all = "snake_case")]
pub enum AgentRequest {
    /// Turn a Session's Plan Mode or AFK on or off: turning one on turns
    /// the other off, and the change applies from the next tool call →
    /// `Agent(Modes)`. Turning Plan Mode off while a plan waits dismisses
    /// the review.
    SetSessionModes {
        /// The Session.
        session: SessionId,
        /// What to change.
        change: ModeChange,
    },
    /// Decide on the plan that waits → `Agent(PlanAnswered)`; `no_pending_plan`
    /// when none waits, or when the one that waits isn't `revision`.
    AnswerPlan {
        /// The Session.
        session: SessionId,
        /// The decision.
        answer: PlanAnswer,
        /// The revision the user decided on, as their client showed it, so
        /// a revision submitted meanwhile isn't decided unseen. `None`
        /// decides whichever waits.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<u32>,
    },
    /// A Session's plan with its Markdown → `Agent(Plan)`;
    /// `no_pending_plan` when it has none.
    ReadPlan {
        /// The Session.
        session: SessionId,
    },
    /// A Workspace's checkpoints, newest first, or one Session's →
    /// `Agent(Checkpoints)`.
    ListCheckpoints {
        /// The Workspace.
        workspace: WorkspaceId,
        /// Only this Session's turns.
        #[serde(default)]
        session: Option<SessionId>,
    },
    /// What restoring a checkpoint would change → `Agent(Preview)`.
    PreviewCheckpoint {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The checkpoint.
        turn: TurnId,
    },
    /// Put the Workspace's files back to how they were before the turn,
    /// as unstaged changes, after a backup checkpoint of how they are now;
    /// refused while any of its turns runs (`turns_running`). With
    /// `branch`, and a Harness that can branch, a Session branch at that
    /// prompt opens too → `Agent(Restored)`.
    RestoreCheckpoint {
        /// The Workspace.
        workspace: WorkspaceId,
        /// The checkpoint.
        turn: TurnId,
        /// Also branch the conversation there.
        #[serde(default)]
        branch: bool,
    },
    /// Set a Session's linked directories, all of them, in order: applied
    /// before its next send, so a running turn isn't interrupted →
    /// `Agent(Linked)`.
    SetLinkedDirectories {
        /// The Session.
        session: SessionId,
        /// The directories, absolute; empty clears them.
        dirs: Vec<PathBuf>,
    },
    /// The directories linked most recently, by any chat, newest first →
    /// `Agent(Recents)`.
    ListLinkedRecents,
    /// Set one of a Session's Connectors for the Session alone (ADR 0145)
    /// → `Agent(Connectors)`. Refused for one whose setting is locked.
    SetSessionConnector {
        /// The Session.
        session: SessionId,
        /// The Connector, as `McpServerInfo::name` has it.
        server: String,
        /// Its setting.
        #[serde(with = "ensemblr_core::connector::setting_word")]
        setting: ConnectorSetting,
    },
    /// Every job of the compute queue → `Agent(Jobs)`.
    ListJobs,
    /// Follow the compute queue → `Agent(Jobs)`, then `agent` updates.
    SubscribeQueue,
    /// Cancel a job, queued or running → `Done`.
    CancelJob {
        /// The job.
        job: JobId,
    },
    /// A job's card details → `Agent(JobDetail)`; `unknown_job` once it left the queue.
    JobDetail {
        /// The job.
        job: JobId,
    },
    /// Start a queued job now, past the slots: the user's own say →
    /// `Done`.
    StartJobNow {
        /// The job.
        job: JobId,
    },
}

impl AgentRequest {
    /// Whether it opens a subscription, and so goes through the
    /// connection's subscription lane.
    #[must_use]
    pub const fn subscribes(&self) -> bool {
        matches!(self, Self::SubscribeQueue)
    }
}

/// The user's decision on a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum PlanAnswer {
    /// Approve: Plan Mode goes off, and a turn implements the plan, with
    /// the user's draft as its text, if they wrote one.
    Approve {
        /// The draft.
        #[serde(default)]
        message: Option<Message>,
    },
    /// Refine: the composer unlocks, and the next turns ask for the whole
    /// plan again.
    Refine,
    /// Hand off: a new Session in the same Workspace, on `model` or the
    /// same one, with Plan Mode and AFK off, is sent the plan to
    /// implement. The review holds until it opens.
    HandOff {
        /// The model; `None` for this Session's.
        #[serde(default)]
        model: Option<String>,
    },
}

/// One checkpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointInfo {
    /// Its turn's id, which names its ref.
    pub turn: TurnId,
    /// The Session whose turn it started; `None` for a restore's backup.
    pub session: Option<SessionId>,
    /// The first line of that turn's prompt, at most 120 characters.
    pub prompt: String,
    /// When it was taken, in milliseconds since the Unix epoch.
    pub at: i64,
    /// How many files a restore would change, where the daemon counted.
    #[serde(default)]
    pub files: Option<u32>,
}

/// What restoring a checkpoint would change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckpointPreview {
    /// The files a restore writes back or removes, as their change from
    /// the checkpoint to now.
    pub files: Vec<FileChange>,
    /// How many commits were made since: they stay, and their changes show
    /// as unstaged.
    pub commits_since: u32,
}

/// A job of the compute queue, as the panel shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobView {
    /// Its id.
    pub id: JobId,
    /// Whose it is: a Workspace's, or a Project's automation's (ADR 0250).
    pub owner: JobOwner,
    /// The Session that queued it; `None` for the user's own and for an
    /// automation's.
    pub session: Option<SessionId>,
    /// What the panel calls it.
    pub label: String,
    /// Its command line.
    pub command: String,
    /// Where it stands.
    pub state: JobState,
    /// When it was queued, in milliseconds since the Unix epoch.
    pub queued_at: i64,
    /// Its log: relative to the worktree, `.context/compute-queue/<id>.log`,
    /// for a Workspace's job; the log's absolute path in the daemon's places
    /// for an automation's run.
    pub log: String,
}

/// Where a job stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum JobState {
    /// It waits for a slot.
    Queued {
        /// Its place, from 1.
        position: u32,
    },
    /// It runs.
    Running {
        /// Since when, in milliseconds since the Unix epoch.
        started_at: i64,
    },
    /// It ended.
    Exited {
        /// Its exit code; `None` when a signal ended it.
        code: Option<i32>,
    },
    /// It was cancelled.
    Cancelled,
}

/// Details read on demand for a compute queue job.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobDetail {
    /// The job.
    pub job: JobId,
    /// The Child worktree it runs in, by name. `None` for the Workspace's own worktree.
    pub worktree: Option<String>,
    /// The folder it runs in, relative to that worktree, with `/` separators. `None` at its root.
    pub dir: Option<String>,
    /// Earlier runs of the same command in the same Workspace and folder.
    pub history: JobHistory,
    /// Its processes' use now. `None` while queued, after it ended, or where it can't be read.
    pub usage: Option<JobUsage>,
}

/// The retained history for a command in one Workspace and folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct JobHistory {
    /// Earlier runs of the same command line in the same Workspace and folder that exited or were cancelled.
    pub runs: u32,
    /// The median duration in ms of earlier runs that exited 0. `None` when none did.
    pub typical_ms: Option<i64>,
    /// The latest of those earlier runs.
    pub last: Option<PastRun>,
}

/// A compute queue job that ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PastRun {
    /// How it ended.
    pub outcome: PastOutcome,
    /// How long it ran, in ms.
    pub duration_ms: i64,
    /// When it ended, in ms since the Unix epoch.
    pub ended_at: i64,
}

/// How a past run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum PastOutcome {
    /// The job exited.
    Exited {
        /// Its exit code, if there was one.
        code: Option<i32>,
    },
    /// The job was cancelled.
    Cancelled,
}

/// A live sample of a job's process group.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct JobUsage {
    /// CPU as a percentage of one core, summed over the job's processes. May exceed 100.
    /// `None` on the first read, when there is no baseline.
    pub cpu_percent: Option<f32>,
    /// Resident memory summed over the job's processes, in bytes.
    pub rss_bytes: u64,
    /// The number of processes in the job.
    pub processes: u32,
}

/// A phase 11 answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "agent", rename_all = "snake_case")]
pub enum AgentResponse {
    /// A Session's modes now.
    Modes {
        /// Its modes.
        modes: SessionModes,
    },
    /// A plan was decided on.
    PlanAnswered {
        /// The Session a hand-off opened.
        opened: Option<SessionSummary>,
    },
    /// A Session's plan.
    Plan {
        /// It.
        plan: PlanRecord,
        /// Its Markdown, as the file holds it, without the frontmatter.
        markdown: String,
    },
    /// Checkpoints, newest first.
    Checkpoints {
        /// They.
        checkpoints: Vec<CheckpointInfo>,
    },
    /// What a restore would change.
    Preview {
        /// It.
        preview: CheckpointPreview,
    },
    /// A checkpoint was restored.
    Restored {
        /// The backup taken first, which restores what was there.
        backup: TurnId,
        /// How many files changed.
        files: u32,
        /// The Session branch that opened, with `branch`.
        branched: Option<SessionSummary>,
    },
    /// A Session's linked directories now.
    Linked {
        /// They, in order.
        dirs: Vec<PathBuf>,
        /// A turn runs, so they apply on the next send.
        pending: bool,
    },
    /// A Session's Connectors now, as `SessionDetail::mcp_servers` has
    /// them.
    Connectors {
        /// They, in the order the panel lists them.
        servers: Vec<McpServerInfo>,
    },
    /// Recently linked directories, newest first.
    Recents {
        /// They.
        dirs: Vec<PathBuf>,
    },
    /// Every job of the compute queue: running first, then queued in
    /// order, then the ended ones the daemon still shows.
    Jobs {
        /// They.
        jobs: Vec<JobView>,
    },
    /// One compute queue job's card details.
    JobDetail(JobDetail),
}

/// A phase 11 subscription's update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "agent", rename_all = "snake_case")]
pub enum AgentUpdate {
    /// The compute queue changed: every job, as it is now.
    QueueChanged {
        /// They, as [`AgentResponse::Jobs`] orders them.
        jobs: Vec<JobView>,
    },
}

/// Why a phase 11 request failed: a code (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum AgentFailure {
    /// The Harness has not connected to Ensemblr's plan submission tool.
    #[error("Session {session} cannot plan because its Ensemblr plan tool is disconnected")]
    PlanToolDisconnected {
        /// The Session.
        session: SessionId,
        /// Whether the refused message is in the Session's queue, held;
        /// `false` leaves it with its sender.
        held: bool,
    },
    /// The message was sent again under the id of one that was taken out of
    /// the Session's queue to edit, so it isn't sent or queued.
    #[error("Session {session}'s message was taken out of its queue to edit")]
    QueuedMessageTaken {
        /// The Session.
        session: SessionId,
    },
    /// A plan waits for the user's review, so the Session takes no message
    /// until it is decided.
    #[error("Session {session} has a plan waiting for review")]
    PlanReviewPending {
        /// The Session.
        session: SessionId,
    },
    /// The Session isn't in Plan Mode.
    #[error("Session {session} isn't planning")]
    NotPlanning {
        /// The Session.
        session: SessionId,
    },
    /// No plan waits, or the Session has none.
    #[error("Session {session} has no plan waiting")]
    NoPendingPlan {
        /// The Session.
        session: SessionId,
    },
    /// The plan, or its title, is longer than the daemon takes.
    #[error("the plan is longer than {limit} characters")]
    PlanTooLong {
        /// The most characters.
        limit: u32,
    },
    /// The plan's file couldn't be written; the last revision stays.
    #[error("the plan couldn't be saved")]
    PlanWriteFailed,
    /// No such checkpoint: never taken, or pruned.
    #[error("no checkpoint {turn}")]
    CheckpointNotFound {
        /// The checkpoint.
        turn: TurnId,
    },
    /// Turns run in the Workspace, so its files can't be restored now.
    #[error("{running} turns run in the Workspace")]
    TurnsRunning {
        /// How many.
        running: u32,
    },
    /// A checkpoint couldn't be read, taken or restored; the daemon's log
    /// says why.
    #[error("the checkpoint couldn't be read or restored")]
    CheckpointFailed,
    /// A directory can't be linked.
    #[error("{} can't be linked ({reason:?})", path.display())]
    LinkedDirectoryInvalid {
        /// The directory.
        path: PathBuf,
        /// Why.
        reason: LinkProblem,
    },
    /// More directories than a chat may link.
    #[error("a chat links at most {limit} directories")]
    TooManyLinkedDirectories {
        /// The most.
        limit: u8,
    },
    /// No such job.
    #[error("no job {job}")]
    UnknownJob {
        /// The job.
        job: JobId,
    },
    /// The Session's Harness doesn't load that Connector, or its setting
    /// can't change there (ADR 0145).
    #[error("the Connector {server} can't be set in this Session")]
    ConnectorLocked {
        /// The Connector.
        server: String,
    },
}
