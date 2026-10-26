//! The control server's life in the daemon (Builder A): started once the
//! store is open and before Sessions resume, on `127.0.0.1:0`, answering
//! through `super::dispatch::dispatcher`; a new port and new tokens on every
//! daemon start. Its status answers `ControlRequest::Status`, the bench's
//! dispatch histogram included.

use std::sync::Arc;

use ensemblr_protocol::{ControlResponse, ControlStatus, Response};

use crate::shared::Shared;

/// The running server, its tokens and its counters.
#[derive(Debug, Default)]
pub(crate) struct Server {
    /// Its loopback port while it listens.
    port: Option<u16>,
}

/// Starts the server. Step 0: it doesn't run.
pub(crate) fn started(shared: &Arc<Shared>) {
    let _ = shared;
}

/// Stops it.
pub(crate) fn stopping(shared: &Shared) {
    let _ = shared;
}

/// `ControlRequest::Status` → `Control(Status)`.
pub(crate) fn status(shared: &Shared) -> Response {
    Response::Control(ControlResponse::Status {
        status: ControlStatus {
            port: shared.control.server.port,
            origins: 0,
            dispatched: 0,
            dispatch_p99_us: 0,
        },
    })
}
