//! Phase 12's part of the wire: what the control layer asks the user and
//! tells the app. Each shared enum takes one variant that holds this
//! phase's own, tagged by `control`: [`crate::Request::Control`]
//! (`{"type":"control","control":"answer_confirmation",…}`),
//! [`crate::Response::Control`], [`crate::Update::Control`] and
//! [`crate::Failure::Control`] (`{"code":"control","problem":…}`).
//!
//! [`ControlRequest::Subscribe`] opens the app's one control subscription:
//! its answer holds every confirmation waiting, then each
//! [`ControlUpdate`] says one changed, or that an agent asked the app to
//! bring something forward (`open_tab` and the focus ops are broadcasts to
//! every subscribed app, phase 12 Q17). A questionnaire rides phase 6's
//! question slot on the Session's own feed, not this.

use std::path::PathBuf;

use ensemblr_core::control::ConfirmationId;
use ensemblr_core::terminal::TerminalId;
use ensemblr_core::{SessionId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::Failure;

/// A phase 12 request. The comment on each names its answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "control", rename_all = "snake_case")]
pub enum ControlRequest {
    /// Follow the confirmations and the focus requests →
    /// `Control(Subscribed)`, then [`ControlUpdate`]s.
    Subscribe,
    /// Answer a confirmation → `Done`; `unknown_confirmation` once it was
    /// answered, withdrawn or never was.
    AnswerConfirmation {
        /// The confirmation.
        confirmation: ConfirmationId,
        /// Let the call run.
        approve: bool,
    },
    /// Where the control server stands, for diagnostics and the bench →
    /// `Control(Status)`. Never a token.
    Status,
    /// Marks the persisted notification `id` as opened → `Done`; idempotent.
    ClearConciergeNotification {
        /// The notification's stable id.
        id: String,
    },
}

impl ControlRequest {
    /// Whether it goes through the connection's subscription lane.
    #[must_use]
    pub const fn subscribes(&self) -> bool {
        matches!(self, Self::Subscribe)
    }
}

/// What a confirmation asks the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConfirmationKind {
    /// An agent's control write under Approval required.
    ControlWrite {
        /// The op, camelCase (`setWorkspaceStatus`).
        op: String,
    },
    /// An agent starting a peer conversation.
    Peer {
        /// Its title.
        title: Option<String>,
    },
    /// An agent naming a frontier model for a conversation.
    Frontier {
        /// The model id.
        model: String,
    },
    /// An agent changing the app's settings.
    AppSettings {
        /// The sections the patch touches (`models`, `git`).
        sections: Vec<String>,
        /// Each setting the patch changes, in its order. Empty from a
        /// daemon that predates it.
        #[serde(default)]
        changes: Vec<SettingChange>,
    },
}

/// One setting an agent asks to change, as the confirmation shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingChange {
    /// Its key in `config.json` (`app.models.default`).
    pub key: String,
    /// The value it would take; `None` puts back the default.
    pub value: Option<serde_json::Value>,
}

/// A confirmation waiting for the user. It waits with no timeout, until
/// answered or until the agent's call goes away.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingConfirmation {
    /// Its id, which [`ControlRequest::AnswerConfirmation`] names.
    pub id: ConfirmationId,
    /// The Workspace the call acts in.
    pub workspace: WorkspaceId,
    /// The Session that asks; `None` for a Workspace's terminal.
    pub session: Option<SessionId>,
    /// What it asks.
    pub kind: ConfirmationKind,
}

/// A panel of the Workspace's window, as `focus_panel` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusPanel {
    /// The agents.
    Agents,
    /// The files.
    Files,
    /// The changes.
    Changes,
    /// The checks.
    Checks,
}

/// A view `open_tab` opens.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "variant", rename_all = "snake_case")]
pub enum OpenView {
    /// A file, read only.
    File {
        /// Relative to the worktree.
        path: PathBuf,
        /// The turn whose change to show.
        turn: Option<String>,
    },
    /// A file's diff.
    Diff {
        /// Relative to the worktree.
        path: PathBuf,
        /// A pull request's number.
        pr: Option<u64>,
    },
    /// A review comment.
    Comment {
        /// Its text.
        body: String,
        /// The file it is on.
        path: Option<PathBuf>,
    },
}

/// What an agent asked the app to bring forward.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum FocusTarget {
    /// A chat tab.
    Tab {
        /// Its Session.
        session: SessionId,
    },
    /// A terminal's dock tab.
    DockTab {
        /// The terminal.
        terminal: TerminalId,
    },
    /// A panel.
    Panel {
        /// Which.
        panel: FocusPanel,
    },
    /// The Workspace itself.
    Workspace,
    /// A view to open as a tab.
    OpenView {
        /// Which.
        view: OpenView,
    },
}

/// Where the control server stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlStatus {
    /// Its loopback port; `None` when it isn't listening.
    pub port: Option<u16>,
    /// How many tokens are live.
    pub origins: u32,
    /// How many calls it has answered since the daemon started.
    pub dispatched: u64,
    /// A guarded read's p99 from its request read to its answer written,
    /// in microseconds, over the calls answered so far (the bench's budget).
    pub dispatch_p99_us: u64,
}

/// An answer to a [`ControlRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "control", rename_all = "snake_case")]
pub enum ControlResponse {
    /// The subscription is open: every confirmation waiting.
    Subscribed {
        /// They, oldest first.
        pending: Vec<PendingConfirmation>,
        /// Every unread Concierge fallback notification, oldest first.
        #[serde(default)]
        notifications: Vec<ConciergeNotification>,
        /// The recent Linear issue update held for the next subscriber.
        #[serde(default)]
        work_on_issue: Option<WorkOnIssue>,
    },
    /// The server's status.
    Status {
        /// It.
        status: ControlStatus,
    },
}

/// A control subscription's update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "control", rename_all = "snake_case")]
pub enum ControlUpdate {
    /// The full unread notification snapshot, including after a clear.
    Notifications {
        /// Every unread Concierge fallback notification, oldest first.
        notifications: Vec<ConciergeNotification>,
    },
    /// A confirmation waits.
    ConfirmationPending {
        /// It.
        confirmation: PendingConfirmation,
    },
    /// A confirmation was answered or withdrawn.
    ConfirmationResolved {
        /// Its id.
        confirmation: ConfirmationId,
    },
    /// An agent asked the app to bring something forward.
    Focus {
        /// Its Workspace.
        workspace: WorkspaceId,
        /// What.
        target: FocusTarget,
    },
    /// Linear's custom script opened an issue or was refused.
    WorkOnIssue {
        /// The result to show in the app.
        update: WorkOnIssue,
    },
}

/// A persisted message that could not reach a selected Concierge Task (ADR 0252).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConciergeNotification {
    /// Stable id used when the user opens it.
    pub id: String,
    /// The sender's Workspace.
    pub workspace: WorkspaceId,
    /// The sender's Session, absent for a terminal Origin.
    pub session: Option<SessionId>,
    /// The original message's reason, in its control-wire spelling.
    pub reason: String,
    /// The original message's text.
    pub message: String,
}

/// The result of opening an issue from Linear's custom script.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum WorkOnIssue {
    /// The app should show the Workspace.
    Opened {
        /// The Workspace to show.
        workspace: WorkspaceId,
        /// Whether to put the issue in a draft.
        seed: bool,
    },
    /// The app should show why the issue could not be opened.
    Refused {
        /// The issue identifier Linear passed.
        identifier: String,
        /// Why the daemon refused.
        failure: Failure,
    },
}

/// Why a phase 12 request failed: a code (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum ControlFailure {
    /// The control server isn't running.
    #[error("the control server isn't running")]
    Unavailable,
    /// No such confirmation waits.
    #[error("confirmation {confirmation} doesn't wait")]
    UnknownConfirmation {
        /// The confirmation.
        confirmation: ConfirmationId,
    },
}
