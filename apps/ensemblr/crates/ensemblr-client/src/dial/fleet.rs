//! The Fleet's route (ADR 0195): a member reached through the tunnel socket
//! of the app's own Environment. The app never holds the Machine's key; its
//! own daemon dials TCP, runs the Noise handshake and copies bytes both ways.

use std::path::PathBuf;

use ensemblr_protocol::{FleetMember, TunnelFailure};

use super::{Dial, DialError, Dialing};

/// Reaches `member` through `tunnel`, the `fleet.sock` of the app's own
/// Environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FleetDial {
    /// The tunnel socket.
    pub tunnel: PathBuf,
    /// The member to reach: its key, addresses, hostnames and port.
    pub member: FleetMember,
}

impl Dial for FleetDial {
    // Stub until part D4: it answers `NotJoined` and opens nothing.
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            Err(DialError::Fleet {
                target: self.describe(),
                failure: TunnelFailure::NotJoined,
            })
        })
    }

    fn describe(&self) -> String {
        format!("fleet://{}", self.member.name)
    }
}
