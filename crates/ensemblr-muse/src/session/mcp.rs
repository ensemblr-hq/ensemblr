//! Detached MCP inventory requests.

use super::{MuseSession, REQUEST_TIMEOUT};
use ensemblr_harness::{PendingMcpStatus, SessionError};
use serde_json::json;

impl MuseSession {
    /// Requests the Session's inventory, returning a future independent of polling.
    pub(super) fn mcp_status(&mut self) -> Result<PendingMcpStatus, SessionError> {
        let reply = self.request(
            "mcpServer/readInventory",
            json!({"sessionId":self.id.to_string(),"includeTools":true}),
            REQUEST_TIMEOUT,
        )?;
        Ok(Box::pin(async move {
            Ok(crate::options::mcp_status(&reply.await?))
        }))
    }
}
