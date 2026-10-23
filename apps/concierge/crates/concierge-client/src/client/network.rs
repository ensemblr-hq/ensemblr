//! The hosts a sandbox may reach below Home access, as Settings and
//! `concierge network` show and change them (ADR 0048).

use concierge_protocol::{NetworkSettings, Request, Response, ServerHosts};

use super::Client;
use crate::error::ClientError;

impl Client {
    /// What `sandbox.json` says about the network now: the built-in hosts,
    /// the user's own, the MCP servers' exceptions, and whether the daemon
    /// can change the file or why it can't read it.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses.
    pub async fn network_settings(&self) -> Result<NetworkSettings, ClientError> {
        match self.request(Request::NetworkSettings).await? {
            Response::NetworkSettings { settings } => Ok(*settings),
            _ => Err(ClientError::Unexpected),
        }
    }

    /// Replaces the hosts Folder access reaches on top of the built-in ones
    /// with `allow`, and the hosts of each MCP server `servers` names, then
    /// returns what the file now says. The rest of `sandbox.json` stays. A
    /// Task or Run gets the change the next time its `claude` starts.
    ///
    /// # Errors
    ///
    /// A [`ClientError`] when the daemon can't be reached or refuses: a host
    /// that isn't a name, a `*.` wildcard or an IP address, a server with no
    /// exception, and a file that is read-only or can't be read all fail
    /// with
    /// [`FailureKind::InvalidRequest`](concierge_protocol::FailureKind::InvalidRequest).
    pub async fn set_network_settings(
        &self,
        allow: Vec<String>,
        servers: Vec<ServerHosts>,
    ) -> Result<NetworkSettings, ClientError> {
        match self
            .request(Request::SetNetworkSettings { allow, servers })
            .await?
        {
            Response::NetworkSettings { settings } => Ok(*settings),
            _ => Err(ClientError::Unexpected),
        }
    }
}
