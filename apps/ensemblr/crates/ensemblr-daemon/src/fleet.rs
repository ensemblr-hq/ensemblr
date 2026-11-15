//! The Fleet's daemon side (ADR 0190, 0192, 0195): this Machine's key, the
//! list of its Fleet's Machines, the TCP listener, the tunnel socket the app
//! reaches the other members through, and passing the list on. Answers
//! `Request::Fleet`.
//!
//! - `key`: the Machine's X25519 key in the keyring.
//! - `store`: the list in SQLite.
//! - `listen`: binding the listener per the setting.
//! - `accept`: each accepted connection, past the Noise handshake.
//! - `tunnel`: `fleet.sock`, where the app asks for a member.
//! - `gossip`: passing a changed list on to the other members.
//! - `requests`: one function for each `FleetRequest`.

mod accept;
mod gossip;
mod key;
mod listen;
mod requests;
mod store;
mod tunnel;

use std::sync::Arc;

use ensemblr_protocol::{Failure, FleetRequest, Response};

use crate::shared::Shared;

/// The answer to a request about the Fleet.
#[expect(
    clippy::unused_async,
    reason = "part D2 writes the body, which awaits the store and the listeners"
)]
pub(crate) async fn handle(
    _shared: &Arc<Shared>,
    _request: FleetRequest,
) -> Result<Response, Failure> {
    Err(Failure::Unsupported)
}
