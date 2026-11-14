//! The Environment's own facts (ADR 0193): its id, its Machine's name, the
//! home folder of the user the daemon runs as, and its log's tail. Part B0's
//! stub; part B2a keeps the id in `<data>/environment-id`, fills the
//! addresses and reads the log.
#![expect(
    clippy::unused_async,
    reason = "part B0's stub; part B2a reads the log"
)]

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use ensemblr_core::EnvironmentId;
use ensemblr_protocol::{Failure, Response};
use uuid::Uuid;

use crate::shared::Shared;

/// What `Status` says about the Environment itself.
pub(crate) struct EnvironmentFacts {
    /// Its id.
    pub(crate) environment: EnvironmentId,
    /// Its Machine's name.
    pub(crate) machine: String,
    /// The home folder of the user the daemon runs as.
    pub(crate) home: PathBuf,
    /// The addresses of the Machine's interfaces, loopback left out.
    pub(crate) addresses: Vec<std::net::IpAddr>,
}

/// The facts. Part B0: an id minted once per process, the host name from
/// `uname`, `$HOME`, and no addresses.
pub(crate) fn facts(_shared: &Shared) -> EnvironmentFacts {
    static ID: OnceLock<EnvironmentId> = OnceLock::new();
    let uname = rustix::system::uname();
    EnvironmentFacts {
        environment: *ID.get_or_init(|| EnvironmentId::from_uuid(Uuid::now_v7())),
        machine: uname.nodename().to_string_lossy().trim().to_owned(),
        home: std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from),
        addresses: Vec::new(),
    }
}

/// `LogTail` → `LogTail`: not yet.
pub(crate) async fn log_tail(shared: &Arc<Shared>, lines: u16) -> Result<Response, Failure> {
    let _ = (shared, lines);
    Err(Failure::Unsupported)
}
