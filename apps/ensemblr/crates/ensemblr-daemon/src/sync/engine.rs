//! Builder A: the sync engine. One task per daemon: the push socket, a
//! round when it opens, on `Push::Events`, a second after this Machine
//! writes, when a part asks, and every five minutes, never two at once,
//! with backoff; and the [`super::port::SyncPort`] the lease and the
//! hand-over use. Pulled events are opened (`envelope`), inserted with the
//! store's `ingest` and folded again; a Workspace with no worktree here is
//! kept apart from the records, for its lease view.

#![expect(
    clippy::unused_async,
    reason = "step 0's stubs; each awaits once its Builder writes it"
)]

use std::sync::Arc;

use ensemblr_protocol::{Failure, Response};

use crate::config::Config;
use crate::shared::Shared;

/// The engine's state in `Shared.sync`.
#[derive(Debug)]
pub(crate) struct Engine {}

impl Engine {
    /// The engine of a daemon that runs with `config`: its Account file is
    /// in `config.places`' data directory.
    pub(super) const fn new(_config: &Config) -> Self {
        Self {}
    }
}

/// `Sync(Overview)`, after a round when `round_first`.
pub(super) async fn overview(
    _shared: &Arc<Shared>,
    _round_first: bool,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}

/// Signs back in from the Account file and starts the engine.
pub(super) fn started(_shared: &Arc<Shared>) {}

/// Ends the engine's task.
pub(super) fn stopping(_shared: &Shared) {}
