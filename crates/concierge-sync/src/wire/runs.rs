//! Runs a Machine asks another to start (ADR 0065).

use std::fmt;
use std::str::FromStr;

use concierge_core::{AutomationId, MachineId};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::MachineRef;

/// Run requests: `POST` a [`RunRequest`], answered with [`RunRequested`];
/// `GET` answers [`RunRequests`], the ones waiting for the asking Machine as
/// a Run machine; `DELETE` on `/v1/runs/{id}` acknowledges one, answered
/// `204 No Content`.
pub const RUNS_PATH: &str = "/v1/runs";

/// The path of the run request `id`.
#[must_use]
pub fn run_request_path(id: RunRequestId) -> String {
    format!("{RUNS_PATH}/{id}")
}

/// Identifies a [`RunRequest`]. The server makes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RunRequestId(Uuid);

impl RunRequestId {
    /// Wraps a UUID the server generated.
    #[must_use]
    pub const fn from_uuid(uuid: Uuid) -> Self {
        Self(uuid)
    }

    /// The UUID inside.
    #[must_use]
    pub const fn uuid(self) -> Uuid {
        self.0
    }
}

/// The UUID in its hyphenated, lowercase form.
impl fmt::Display for RunRequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl FromStr for RunRequestId {
    type Err = uuid::Error;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Uuid::try_parse(text).map(Self)
    }
}

/// Asks one of an Automation's Run machines to start a Run now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRequest {
    /// The Automation.
    #[serde(with = "super::id")]
    pub automation: AutomationId,
    /// The Run machine asked. The field keeps the name it had when an
    /// Automation had one Home machine, so servers and daemons of either
    /// age read it.
    #[serde(with = "super::id")]
    pub home: MachineId,
}

/// The server holds the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRequested {
    /// The request's id.
    #[serde(with = "super::id")]
    pub id: RunRequestId,
}

/// The run requests waiting for the asking Machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRequests {
    /// The oldest first.
    pub requests: Vec<RunRequestInfo>,
}

/// A request to start a Run, as the Run machine asked reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRequestInfo {
    /// The request's id, which the Run machine acknowledges.
    #[serde(with = "super::id")]
    pub id: RunRequestId,
    /// The Automation to run.
    #[serde(with = "super::id")]
    pub automation: AutomationId,
    /// The Machine that asked.
    pub requested_by: MachineRef,
    /// When it asked, in milliseconds since the Unix epoch.
    pub requested_at: i64,
}
