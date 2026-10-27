//! Whose turn it is to work in a Task (ADR 0066).

use std::time::Duration;

use ensemblr_base::{EmailAddress, MachineId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The turns running now: `GET` answers [`Turns`]. `POST`, `PUT` and
/// `DELETE` on `/v1/turns/{task}` claim, renew and release one. `PUT` takes
/// a [`TurnRenewal`]; `DELETE` names its lease in the query, as
/// [`turn_release_path`] builds it.
pub const TURNS_PATH: &str = "/v1/turns";

/// How long a claim or a renewal holds a turn. A Machine that doesn't renew
/// it in that time loses the turn.
pub const TURN_LEASE: Duration = Duration::from_secs(90);

/// How often the Machine that runs a turn renews it.
pub const TURN_RENEW_EVERY: Duration = Duration::from_secs(30);

/// The path of the turn in `task`.
#[must_use]
pub fn turn_path(task: Uuid) -> String {
    format!("{TURNS_PATH}/{task}")
}

/// The path that lets go of the turn in `task` under `lease`. The lease goes
/// in the query, since a `DELETE` has no body every proxy passes on.
#[must_use]
pub fn turn_release_path(task: Uuid, lease: u64) -> String {
    format!("{}?lease={lease}", turn_path(task))
}

/// What a Machine sends to let its turn go: the lease it was granted. A
/// release names it so one that comes late, from a lease since replaced,
/// can't end the turn that replaced it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnRelease {
    /// The [`TurnClaim::Granted::lease`] the Machine lets go of.
    pub lease: u64,
}

/// The turns the Account has running, and those in the Tasks it shares
/// with other Accounts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turns {
    /// One per Task that has a turn running.
    pub turns: Vec<TurnInfo>,
}

/// A turn some Machine runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnInfo {
    /// The Task.
    #[serde(with = "super::id")]
    pub task: Uuid,
    /// The Machine that runs the turn.
    #[serde(with = "super::id")]
    pub machine: MachineId,
    /// Its name, as it gave it when it signed in.
    pub machine_name: String,
    /// When the turn started, in milliseconds since the Unix epoch.
    pub since: i64,
    /// The Account the Machine is signed in to, for a turn in a Task shared
    /// between Accounts (ADR 0086): whose turn it is. A server from before
    /// Collaborators leaves it out.
    #[serde(
        default,
        with = "super::opt_email",
        skip_serializing_if = "Option::is_none"
    )]
    pub email: Option<EmailAddress>,
}

/// A Machine, by id and name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineRef {
    /// The Machine.
    #[serde(with = "super::id")]
    pub id: MachineId,
    /// Its name.
    pub name: String,
}

/// What a Machine sends to renew its turn: the lease it was granted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnRenewal {
    /// The [`TurnClaim::Granted::lease`] the Machine holds.
    pub lease: u64,
}

/// The answer to claiming or renewing a turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum TurnClaim {
    /// The asking Machine holds the turn for `lease_seconds` more.
    Granted {
        /// Names this grant, and no other: the server numbers every grant
        /// once, a claim by the Machine that holds the turn already
        /// included. A renewal or a release must send it back, so a Machine
        /// that lost the turn can't take it up again by renewing, and a
        /// lease replaced since can't let the new one go.
        lease: u64,
        /// How long the lease lasts, in seconds, from this answer.
        lease_seconds: u32,
        /// The Machine whose lease ran out and whose turn this one took
        /// over, if there was one. A renewal never has one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cut_off: Option<MachineRef>,
    },
    /// Another Machine holds the turn. Only a claim gets this.
    Taken {
        /// The turn it runs.
        holder: TurnInfo,
    },
    /// The renewal came too late or too stale: the lease ended, and the
    /// asking Machine no longer holds the turn. It should stop the turn.
    /// Only a renewal gets this.
    Lost,
}
