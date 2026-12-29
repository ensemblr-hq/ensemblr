//! Project automations on the wire (ADR 0250): listing a Project's
//! automations, turning one on or off, Run now and a run's log. They ride
//! [`crate::Request::Automation`] (`{"type":"automation","op":"list",…}`);
//! the answers are [`crate::Response::Automation`], a refusal is
//! [`crate::Failure::Automation`] and the daemon pushes
//! [`AutomationUpdate::Changed`] inside [`crate::Update::Automation`] to
//! summaries subscriptions whenever a Project's automations change, and
//! [`AutomationUpdate::Host`] whenever who runs them does (ADR 0276).
//!
//! Only the socket carries these. The Control layer has no op that
//! enables, disables or runs an automation (ADR 0250's security rule 1).

use ensemblr_core::ProjectId;
use ensemblr_core::automation::declaration::{Action, Shown};
use ensemblr_core::automation::interval::{Cause, Span};
use ensemblr_core::automation::pickup::PickupLimit;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_core::fleet::MachineKey;
use ensemblr_core::fleet::automations::Held;
use ensemblr_core::integrations::LinkTracker;
use ensemblr_core::{AutomationName, AutomationRunId};
use serde::{Deserialize, Serialize};

use crate::integrations::LinkRow;

mod host;
mod pickup;

pub use host::{
    AutomationHost, GiveUpScope, MachineGiveUp, MachineRef, RepositoryHost, ShownMachines, Stopping,
};
pub use pickup::{
    LeftOut, LeftOutReason, PickedUp, PickedUpState, PickupIssue, PickupNotice, PickupReport,
    PickupRepository, PickupStatus, StartProblem,
};

/// The [`AutomationRunView::reason`] of a pickup run that succeeded and only
/// checked whether a finished Workspace can be archived. A code: the app words
/// it from its catalogue (ADR 0285).
pub const ARCHIVE_CHECK_REASON: &str = "archive check";

/// The most bytes of a run's log one `Log` answer carries; a longer log is
/// cut to its last bytes and says so.
pub const LOG_MAX: usize = 256 * 1024;

/// A request about a Project's automations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum AutomationRequest {
    /// The automations the Project's automation checkout declares, as of its
    /// last fetch, with their state → `Listed`.
    List {
        /// The Project.
        project: ProjectId,
    },
    /// Fetches the automation checkout now, when no run of the Project is
    /// queued or running, then lists → `Listed`. Settings asks when it opens.
    Refresh {
        /// The Project.
        project: ProjectId,
    },
    /// Turns an automation on and records the fingerprint of `shown`
    /// → `Enabled`. `shown` is what the user was shown; the daemon refuses
    /// with `CommandChanged` when the checkout declares something else now,
    /// other Issue links are in effect or its issues come from another
    /// repository, so the user never enables what they didn't see.
    Enable {
        /// The Project.
        project: ProjectId,
        /// The automation.
        automation: AutomationName,
        /// The command, or the marker and prompt, shown beside the switch or
        /// by the CLI.
        shown: Shown,
    },
    /// Turns an automation off → `Disabled`. A run going finishes.
    Disable {
        /// The Project.
        project: ProjectId,
        /// The automation.
        automation: AutomationName,
    },
    /// Queues a run now, whatever the interval → `Started`. Only an enabled,
    /// unchanged automation runs, and only while none of the Project's runs
    /// is queued or running.
    RunNow {
        /// The Project.
        project: ProjectId,
        /// The automation.
        automation: AutomationName,
    },
    /// A run's record and its log, redacted → `Log`: the named run's, or
    /// the latest when `run` is `None`.
    Logs {
        /// The Project.
        project: ProjectId,
        /// The automation.
        automation: AutomationName,
        /// The run; `None` for the latest.
        run: Option<AutomationRunId>,
    },
    /// Earlier runs, newest recorded first → `Runs`.
    Runs {
        /// The Project.
        project: ProjectId,
        /// The automation.
        automation: AutomationName,
        /// Continue strictly before this retained run.
        before: Option<AutomationRunId>,
    },
    /// The automations of every Project of this Environment that was read, as
    /// of each last fetch → `Overview`. It fetches nothing.
    Overview,
    /// Who runs automations, as this Environment knows → `Host`.
    Host,
    /// Sets or clears this Environment's limit on pickups → `Host`.
    SetLimit {
        /// The limit; `None` leaves each block's `max_active`.
        limit: Option<PickupLimit>,
    },
    /// Selects the Machine that runs automations → `Host`. Refused outside a
    /// Fleet (`fleet.not_joined`), with `NotAMember`, and with
    /// `SelectionChanged` when other Machines than `shown` run it by now.
    SelectMachine {
        /// Canonical repository keys; empty selects the default.
        repositories: Vec<String>,
        /// The member, or `None` to follow the default.
        key: Option<MachineKey>,
        /// What the user was shown; `None` selects whatever runs it now.
        shown: Option<ShownMachines>,
    },
    /// Takes one Machine off the stopping list on the user's word that it
    /// won't come back → `Host`. Refused with `SelectionChanged` when it no
    /// longer owes exactly the displayed scopes and their newest picks.
    GiveUpMachine {
        /// The member.
        key: MachineKey,
        /// The complete scope set the user saw, including each newest pick.
        scopes: Vec<GiveUpScope>,
    },
    /// The labels of the Project's forge repository, for the ready marker's
    /// picker → `Labels`.
    ForgeLabels {
        /// The Project.
        project: ProjectId,
    },
}

/// How a run stands or ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunOutcome {
    /// Its job waits for a slot.
    Queued,
    /// Its job runs.
    Running,
    /// The command exited with code 0.
    Succeeded,
    /// The command exited with another code or a signal.
    Failed,
    /// It ran past its `timeout` and the queue cancelled it.
    TimedOut,
    /// The user or the daemon's stop cancelled it.
    Cancelled,
    /// The checkout's fetch failed, so nothing ran: the run's `reason`
    /// names the error.
    FetchFailed,
}

impl RunOutcome {
    /// Whether the run is over.
    #[must_use]
    pub const fn ended(self) -> bool {
        !matches!(self, Self::Queued | Self::Running)
    }
}

/// One run of an automation, as the app and the CLI show it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationRunView {
    /// Its id.
    pub id: AutomationRunId,
    /// The automation.
    pub automation: AutomationName,
    /// Why it fired.
    pub cause: Cause,
    /// How it stands or ended.
    pub outcome: RunOutcome,
    /// When it was recorded, in milliseconds since the Unix epoch.
    pub queued_at: i64,
    /// When its command started.
    pub started_at: Option<i64>,
    /// When it ended.
    pub ended_at: Option<i64>,
    /// The command's exit code; `None` while it runs, after a signal and
    /// for a failed fetch.
    pub exit_code: Option<i32>,
    /// Why it didn't run or didn't finish: the fetch error, or `timeout`.
    pub reason: Option<String>,
    /// What a pickup run started and left out; `None` for a command.
    pub pickup: Option<PickupReport>,
}

/// One automation the Project's checkout declares.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationView {
    /// Its name.
    pub name: AutomationName,
    /// What it does, as the checkout declares it, in full.
    pub action: Action,
    /// How often it runs.
    pub every: Span,
    /// Off, on, changed or failing.
    pub state: AutomationState,
    /// When the user enabled it, in milliseconds since the Unix epoch.
    pub enabled_at: Option<i64>,
    /// When it last fired.
    pub last_fired_at: Option<i64>,
    /// When it falls due next; `None` unless it runs.
    pub next_due_at: Option<i64>,
    /// Its latest run.
    pub latest: Option<AutomationRunView>,
    /// How a pickup stands; `None` for a command.
    pub pickup: Option<PickupStatus>,
}

/// What a Project's automations are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutomationList {
    /// The Project.
    pub project: ProjectId,
    /// Its automations, by name.
    pub automations: Vec<AutomationView>,
    /// One of the Project's runs is queued or running, so Run now is
    /// refused and a due tick is skipped.
    pub busy: bool,
    /// The Project's automation checkout hasn't been fetched yet, or the
    /// last fetch failed: `automations` is what the last good fetch held.
    pub fetch_error: Option<String>,
    /// In a Fleet, this Environment can't read the Project's clone and hasn't
    /// since it started, so it can't tell which Machine runs its automations and
    /// starts none of them.
    #[serde(default)]
    pub repository_unreadable: bool,
    /// How many of the Project's picked-up Sessions are at work here.
    pub active_pickups: u32,
    /// The Issue links in effect of each tracker the user picked them for in the
    /// app or the checkout's settings file names some of, whether the Project has
    /// a pickup yet or not.
    pub links: Vec<PickupLinks>,
    /// The fingerprint of `links`, which turning a pickup on sends back.
    pub links_shown: [u8; 32],
    /// The repository a pickup's forge issues come from, which turning it on
    /// sends back too; `None` until a request worked it out.
    pub repository: Option<PickupRepository>,
}

impl AutomationList {
    /// The repository's name, when one was read.
    #[must_use]
    pub fn repository_name(&self) -> Option<&str> {
        match &self.repository {
            Some(PickupRepository::Read { name }) => name.as_deref(),
            _ => None,
        }
    }

    /// What the user is shown of `action` beside this list's links and
    /// repository, which turning it on sends back.
    #[must_use]
    pub fn shown_of(&self, action: &Action) -> Shown {
        action.shown(self.links_shown, self.repository_name())
    }
}

/// What a Project's pickups take the issues of one tracker from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PickupLinks {
    /// The tracker.
    pub tracker: LinkTracker,
    /// The user picked them in the app; else the settings file names them.
    pub picked: bool,
    /// Each, named by what this Environment's accounts have cached. With none,
    /// and with `None` for a pick that can't be read, no issue is taken.
    pub rows: Option<Vec<LinkRow>>,
}

/// An answer about a Project's automations.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum AutomationResponse {
    /// The Project's automations.
    Listed(AutomationList),
    /// The automation is on.
    Enabled {
        /// It, as it is now.
        automation: Box<AutomationView>,
    },
    /// The automation is off.
    Disabled {
        /// It, as it is now.
        automation: Box<AutomationView>,
    },
    /// A run was queued.
    Started {
        /// The run.
        run: AutomationRunView,
    },
    /// A run and its log.
    Log {
        /// The run.
        run: AutomationRunView,
        /// The log, redacted; only its last [`LOG_MAX`] bytes when longer.
        text: String,
        /// `text` is the end of a longer log.
        truncated: bool,
    },
    /// A page of retained runs, newest recorded first.
    Runs {
        /// Up to twenty records, including pickup reports.
        runs: Vec<AutomationRunView>,
        /// Continue before this record; absent on the last page.
        next: Option<AutomationRunId>,
    },
    /// Every Project that was read, those that declare nothing included.
    Overview {
        /// Their lists.
        projects: Vec<AutomationList>,
    },
    /// Who runs automations.
    Host(AutomationHost),
    /// The forge repository's labels.
    Labels {
        /// Their names.
        names: Vec<String>,
        /// The repository has more than these.
        truncated: bool,
    },
}

/// What changed about automations: pushed to summaries subscriptions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "automation", rename_all = "snake_case")]
pub enum AutomationUpdate {
    /// The Project's automations, as they are now.
    Changed(AutomationList),
    /// Who runs automations, as it is now.
    Host(AutomationHost),
}

/// Why an automation request was refused: a code (ADR 0115).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum AutomationFailure {
    /// The checkout declares no such automation.
    #[error("no automation {automation} is declared")]
    Unknown {
        /// The name.
        automation: AutomationName,
    },
    /// The Project has no automation checkout yet: it hasn't been fetched,
    /// or its Base branch can't be reached.
    #[error("the Project's automation checkout isn't ready: {reason}")]
    NoCheckout {
        /// Why, as the fetch said.
        reason: String,
    },
    /// What the user saw is not what the checkout declares, or what Issue links
    /// are picked, now. Enabling again shows the new one.
    #[error("what {automation} does changed since it was shown")]
    CommandChanged {
        /// The automation.
        automation: AutomationName,
    },
    /// Run now needs the automation on.
    #[error("{automation} is off: enable it first")]
    Off {
        /// The automation.
        automation: AutomationName,
    },
    /// Run now needs an unchanged declaration, and for a pickup the Issue links
    /// picked when it was enabled: what it does was changed since
    /// it was enabled, and it starts nothing until enabled again or, for the
    /// links, until the approved ones are picked.
    #[error("what {automation} does changed since it was enabled: enable it again")]
    Changed {
        /// The automation.
        automation: AutomationName,
    },
    /// One of the Project's runs is queued or running.
    #[error("a run of {running} holds this Project: wait until it ends")]
    Busy {
        /// The automation whose run holds the Project.
        running: AutomationName,
    },
    /// No such run, or it was pruned past the last 50.
    #[error("no such run")]
    UnknownRun,
    /// The run's record or log couldn't be read or written; the daemon's
    /// log says why.
    #[error("the automation's store couldn't be read or written")]
    StoreFailed,
    /// An update is installing, so nothing new starts.
    #[error("an update is installing")]
    Updating,
    /// This Environment starts no automation now.
    #[error("this Machine starts no automation now")]
    Held {
        /// Why.
        held: Held,
        /// The selected Machine.
        selected: Option<Box<MachineRef>>,
        /// The members the reason names: those that haven't stopped, or
        /// those that turned this Machine away.
        machines: Vec<MachineRef>,
    },
    /// Other Machines run automations, or owe a pick, than the user saw.
    #[error("the selection changed meanwhile")]
    SelectionChanged,
    /// No member of the Fleet has the key.
    #[error("no such member of the Fleet")]
    NotAMember,
    /// It can't be told which repository a pickup's issues come from, so the
    /// user can't be shown what they would approve.
    #[error("it can't be told which repository {automation} would read")]
    RepositoryUnknown {
        /// The automation.
        automation: AutomationName,
        /// The notice a run would record.
        why: Box<PickupNotice>,
    },
}
