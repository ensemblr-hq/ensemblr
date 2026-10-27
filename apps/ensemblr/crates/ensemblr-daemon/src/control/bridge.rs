//! The Concierge Bridge on Ensemblr's side (phase 13, Builder A; ADR 0112,
//! ADR 0124, ADR 0126). Once the control server listens, the daemon writes
//! `control.json` beside its socket with this run's Bridge token
//! ([`file`]); a clean stop removes it before the server stops. The Bridge
//! token's five ops ([`ops`]) mint, release and renew a Concierge Task
//! token for each Concierge Harness process, grant exact settings permits,
//! and take agents' messages by long poll; `message_concierge` posts to the
//! same mailbox ([`deliver`]).
//! Everything lives in memory for the daemon's run, so a restart rotates
//! every token and drops every waiting message.

mod deliver;
mod file;
mod ops;

use std::path::PathBuf;
use std::sync::Mutex;

use ensemblr_control::bridge::Mailbox;

pub(crate) use self::deliver::{listening, message_concierge, nobody};
pub(crate) use self::ops::run;
use super::server;
use crate::shared::Shared;
use crate::state::lock;

/// What the Bridge keeps for the daemon's run.
#[derive(Debug, Default)]
pub(crate) struct Bridge {
    /// Where agents' messages wait for Concierge's poll.
    pub(crate) mailbox: Mailbox,
    /// The control file this run wrote, until a clean stop removes it.
    written: Mutex<Option<PathBuf>>,
}

/// The control server listens on `port`: writes the control file with
/// this run's Bridge token. Without it Concierge can't find Ensemblr, and
/// everything else works on.
pub(crate) fn listening_on(shared: &Shared, port: u16) {
    let Some(token) = server::registry(shared).bridge() else {
        tracing::error!("no Bridge token: Concierge can't reach Ensemblr this run");
        return;
    };
    let path = shared.config.places.control_file();
    match file::write(&path, port, &token.hex()) {
        Ok(()) => {
            tracing::info!(path = %path.display(), "the Concierge Bridge's control file is written");
            *lock(&shared.control.bridge.written) = Some(path);
        }
        Err(error) => {
            tracing::error!(%error, path = %path.display(), "couldn't write the Concierge Bridge's control file");
        }
    }
}

/// The daemon stops: the control file goes, before the server does.
pub(crate) fn stopping(shared: &Shared) {
    if let Some(path) = lock(&shared.control.bridge.written).take() {
        file::remove(&path);
    }
}
