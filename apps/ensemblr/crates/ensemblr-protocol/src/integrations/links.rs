//! A Project's Issue links as Settings shows them (ADR 0278): the daemon's
//! finished answer, each link and each choice with its state worked out, so an
//! app only draws them.

use ensemblr_core::integrations::{IssueLink, LinkKind, LinkTracker};
use serde::{Deserialize, Serialize};

use crate::Failure;
use crate::settings::RepoFile;

/// Which Linear and Kaneo issues belong to a Project's repository, and what
/// else can be linked to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IssueLinksInfo {
    /// Where the checkout's settings file stands. One that doesn't parse names
    /// no link.
    pub file: RepoFile,
    /// How far what the user picks here goes.
    pub reach: LinkReach,
    /// Linear's teams and projects.
    pub linear: TrackerLinksInfo,
    /// Kaneo's projects.
    pub kaneo: TrackerLinksInfo,
}

impl IssueLinksInfo {
    /// The part of `tracker`.
    #[must_use]
    pub const fn of(&self, tracker: LinkTracker) -> &TrackerLinksInfo {
        match tracker {
            LinkTracker::Linear => &self.linear,
            LinkTracker::Kaneo => &self.kaneo,
        }
    }
}

/// How far a Project's picked Issue links go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkReach {
    /// To every clone, on every Machine of the Fleet.
    Shared,
    /// Nowhere else: the repository has no usable `origin`.
    NoRemote,
    /// A pick made before the repository had its `origin` is still this
    /// clone's alone ([`TrackerLinksInfo::this_clone`]).
    ThisClone,
    /// To every clone on this Machine, which is in no Fleet.
    OutsideFleet,
}

/// One tracker's links of a Project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackerLinksInfo {
    /// Where the links in effect come from.
    pub source: LinkSource,
    /// The links in effect are a pick no other clone has, which
    /// [`LinkChange::Share`](ensemblr_core::integrations::LinkChange::Share)
    /// gives them.
    pub this_clone: bool,
    /// The links in effect, in the order they were made.
    pub rows: Vec<LinkRow>,
    /// Everything the accounts offer, each thing once: projects before teams,
    /// each by name.
    pub choices: Vec<LinkChoice>,
    /// The tracker's accounts; none when it isn't connected.
    pub accounts: Vec<LinkAccount>,
    /// An account has more Linear projects than it lists.
    pub more_projects: bool,
}

/// Where the links in effect come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkSource {
    /// Nothing names any: every issue is taken.
    Nowhere,
    /// The repository's settings file.
    File,
    /// The user's pick, with nothing named in any settings file.
    Picked,
    /// The user's pick, instead of what a settings file names: the checkout's,
    /// another clone's, or the one on the Base branch that issue pickup reads.
    PickedOverFile,
    /// The user's pick, which can't be read: no issue is taken.
    Unreadable,
}

/// One link in effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkRow {
    /// What it names.
    pub kind: LinkKind,
    /// Its id as it is stored, which a settings file may give as a key; what
    /// [`LinkChange::Remove`](ensemblr_core::integrations::LinkChange::Remove)
    /// takes.
    pub id: String,
    /// Its name now, else the one it was picked under or the key a file names
    /// it by; `None` when nothing says it.
    pub name: Option<String>,
    /// The numbering prefix of the one thing it names; empty for a Linear
    /// project and for a link nothing connected has.
    pub key: String,
    /// The Linear teams whose issues alone it takes, by key where one is known, as
    /// a settings file's `teams` narrow its `projects`; empty for every one.
    pub teams: Vec<String>,
    /// The organizations of what it names: none for a link nothing connected
    /// has, several for a key more than one of them uses.
    pub organizations: Vec<String>,
    /// Whether it takes issues.
    pub state: LinkState,
}

/// Whether a link takes issues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    /// It does.
    Found,
    /// Every account listed all it has, and none has this.
    Missing,
    /// A Kaneo key more than one project has, which takes none.
    Ambiguous,
    /// No account that answered has it, but one that didn't may.
    Unknown,
}

/// Something the repository can take issues from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkChoice {
    /// What [`LinkChange::Add`](ensemblr_core::integrations::LinkChange::Add)
    /// takes: its id and its name.
    pub link: IssueLink,
    /// Its numbering prefix; empty for a Linear project.
    pub key: String,
    /// The organization it is in.
    pub organization: String,
    /// A link in effect names it.
    pub linked: bool,
}

/// An account of the tracker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkAccount {
    /// What the user calls it: its organization, or its Kaneo instance.
    pub name: String,
    /// Whether it listed what it has.
    pub listed: Listed,
}

/// Whether an account listed what it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "listed", rename_all = "snake_case")]
pub enum Listed {
    /// It did.
    Listed,
    /// It has to be reconnected first, so it wasn't asked.
    Reconnect,
    /// It couldn't be read. What it listed before still counts.
    Failed {
        /// Why.
        failure: Failure,
    },
}
