//! The setup checks (phase 15 §1.4, §2.3, Builder B): one task per check,
//! run at the daemon's start in the background, on a recheck, and never on
//! a timer (ADR 0108). Harness checks map phase 6's cached readiness and
//! probe again on a recheck; command checks run through `spawn::command`
//! with a 10 s timeout and keep their output, trimmed, for the bundle only.
//! Subscribers get each check's moves, coalesced at 50 ms. `report` in
//! `ensemblr_core::setup` gives the roles and the verdict.

use std::sync::Arc;

use ensemblr_core::setup::CheckId;
use ensemblr_protocol::{Failure, RequestId, Response};

use crate::config::Config;
use crate::outbox::{ConnectionId, Subscriber};
use crate::shared::Shared;

/// The checks' state: each check as it is now, their kept output, the
/// subscribers (Builder B fills it in).
#[derive(Debug)]
pub(crate) struct Service {}

impl Service {
    /// The service for a daemon run with `config`; it runs nothing yet.
    pub(crate) fn new(config: &Config) -> Self {
        let _ = config;
        Self {}
    }
}

/// Starts every check in the background, once the daemon's state is open.
pub(crate) fn start(shared: &Arc<Shared>) {
    let _ = shared;
}

/// Opens a setup subscription → `SetupSubscribed`, then `setup_changed`
/// updates.
pub(crate) fn subscribe(shared: &Arc<Shared>, subscriber: Subscriber) -> Result<Response, Failure> {
    let _ = (shared, subscriber);
    Err(Failure::Unsupported)
}

/// Ends `subscription` on `connection`, if it is a setup subscription.
/// Whether it was.
pub(crate) fn unsubscribe(
    shared: &Arc<Shared>,
    connection: ConnectionId,
    subscription: RequestId,
) -> bool {
    let _ = (shared, connection, subscription);
    false
}

/// Ends every setup subscription of `connection`, which has gone.
pub(crate) fn disconnected(shared: &Arc<Shared>, connection: ConnectionId) {
    let _ = (shared, connection);
}

/// Runs the checks again, all or `only` these → `Done`; the results go
/// out on the subscriptions.
///
/// # Errors
///
/// None yet.
pub(crate) fn recheck(
    shared: &Arc<Shared>,
    only: Option<Vec<CheckId>>,
) -> Result<Response, Failure> {
    let _ = (shared, only);
    Err(Failure::Unsupported)
}
