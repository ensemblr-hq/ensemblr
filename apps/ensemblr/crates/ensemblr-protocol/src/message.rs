//! What goes over a connection once the handshake is done.

use std::fmt;

use ensemblr_core::terminal::Frame;
use ensemblr_core::{ProjectId, WorkspaceId};
use serde::{Deserialize, Serialize};

use crate::agent::AgentUpdate;
use crate::automation::AutomationUpdate;
use crate::control::ControlUpdate;
use crate::failure::Failure;
use crate::harness::HarnessInfo;
use crate::info::{ProjectInfo, WorkspaceDetail, WorkspaceSummary};
use crate::integrations::IntegrationsUpdate;
use crate::memory::MemoryUpdate;
use crate::request::Request;
use crate::response::Response;
use crate::review::ReviewUpdate;
use crate::session::{SessionChange, SessionSummary, SessionView};
use crate::settings::SettingsUpdate;

/// Identifies a request on its connection. The client picks it and never
/// reuses one on the same connection. A subscription is identified by the
/// id of the request that opened it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RequestId(pub u64);

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

/// A request from a client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientFrame {
    /// The id its response comes back under.
    pub id: RequestId,
    /// What the client asks for.
    pub request: Request,
}

/// What the daemon sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "frame", rename_all = "snake_case")]
#[expect(
    clippy::large_enum_variant,
    reason = "a frame lives only while it is encoded or decoded, never in a collection; its Response is the large one, as in Outcome"
)]
pub enum ServerFrame {
    /// The answer to a request.
    Response {
        /// The request's id.
        id: RequestId,
        /// The answer.
        outcome: Outcome,
    },
    /// Something a subscription covers changed.
    Update {
        /// The id of the request that opened the subscription.
        subscription: RequestId,
        /// What changed.
        update: Update,
    },
    /// This subscription ended because its view could not fit one frame.
    SubscriptionEnded {
        /// The request that opened the subscription.
        subscription: RequestId,
    },
}

/// Whether a request succeeded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[expect(
    clippy::large_enum_variant,
    reason = "an outcome lives only while its one frame is encoded or decoded, never in a collection"
)]
pub enum Outcome {
    /// It did.
    Ok(Response),
    /// It didn't.
    Err(Failure),
}

/// A change a subscription covers. The daemon coalesces them: a client
/// gets at most one per Workspace or Session per frame, and one that falls
/// behind gets the latest state, never a backlog (ADR 0108).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Update {
    /// A Project was added or changed. Summaries subscriptions get it.
    ProjectChanged {
        /// The Project as it is now.
        project: ProjectInfo,
    },
    /// A Project was removed. Summaries subscriptions get it.
    ProjectRemoved {
        /// The Project.
        project: ProjectId,
    },
    /// A Workspace was created or changed. Summaries subscriptions get it.
    WorkspaceChanged {
        /// The Workspace as it is now.
        summary: Box<WorkspaceSummary>,
    },
    /// A Workspace was deleted. Both kinds of subscription get it; a detail
    /// subscription ends with it.
    WorkspaceRemoved {
        /// The Workspace.
        workspace: WorkspaceId,
    },
    /// A detail subscription's Workspace changed.
    Detail {
        /// The Workspace as it is now.
        detail: Box<WorkspaceDetail>,
    },
    /// A Harness's readiness changed, or the models one offers did, with
    /// `harnesses` as before (ADR 0327): ask `list_models` again. Summaries
    /// subscriptions get it.
    HarnessesChanged {
        /// Every Harness, as it is now.
        harnesses: Vec<HarnessInfo>,
    },
    /// The Fleet's list changed, by a change here or by gossip from another
    /// member. Summaries subscriptions get it; ask `fleet_view` again.
    FleetChanged,
    /// Sessions were opened or changed. Summaries subscriptions get it:
    /// each Session's latest summary, once per frame at most, and a change
    /// of nothing but its last line or context at most four times a
    /// second (phase 7).
    SessionsChanged {
        /// The Sessions that changed, as they are now.
        sessions: Vec<SessionSummary>,
    },
    /// A Session subscription's Session changed, since the last frame.
    SessionChanges {
        /// The changes, in order.
        changes: Vec<SessionChange>,
    },
    /// A Session subscriber fell behind: start again from this, which
    /// holds every change it missed. Changes that follow build on it.
    SessionResync {
        /// The Session as it is now.
        view: Box<SessionView>,
    },
    /// A terminal subscription's rows changed, since its last frame
    /// (phase 9).
    TerminalFrame {
        /// What changed.
        frame: Box<Frame>,
    },
    /// A review subscription's value changed (phase 10).
    Review(ReviewUpdate),
    /// A phase 11 subscription's value changed: the compute queue's.
    Agent(AgentUpdate),
    /// The control subscription's: a confirmation or a focus request
    /// (phase 12).
    Control(ControlUpdate),
    /// A phase 14 subscription's change: the accounts, a notice, or the
    /// Backlog's Tracker issues.
    Integrations(IntegrationsUpdate),
    /// A Project's automations changed (ADR 0250). Summaries subscriptions
    /// get it.
    Automation(AutomationUpdate),
    /// The shared memory changed. Its own subscription gets it.
    Memory(MemoryUpdate),
    /// Phase 15's: the config and the setup checks changed.
    #[serde(untagged)]
    Settings(SettingsUpdate),
}
