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

/// Converts a validated shared MCP server `server` to Muse's native transport shape.
fn server_config(server: &serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::Value;
    let (transport, fields) = match server.get("type").and_then(Value::as_str) {
        None | Some("stdio") if server.get("command").and_then(Value::as_str).is_some() => {
            ("stdio", &["command", "args", "env"][..])
        }
        None | Some("http") if server.get("url").and_then(Value::as_str).is_some() => {
            ("streamableHttp", &["url", "headers"][..])
        }
        _ => return None,
    };
    let values = fields.iter().filter_map(|field| {
        server
            .get(*field)
            .map(|value| ((*field).to_owned(), value.clone()))
    });
    Some(Value::Object(
        values
            .chain([
                ("transport".into(), json!(transport)),
                ("toolTimeoutSec".into(), json!(86_400)),
            ])
            .collect(),
    ))
}

/// Builds the per-session config from `settings`, preserving the caller's MCP environment.
pub(super) async fn config(settings: &ensemblr_harness::SpawnSettings) -> serde_json::Value {
    let servers = ensemblr_harness::mcp_servers(&settings.mcp_configs, "Muse", server_config).await;
    let agent = settings
        .environment
        .iter()
        .rev()
        .find(|(key, _)| key == "ENSEMBLR_AGENT")
        .and_then(|(_, value)| value.as_ref())
        .and_then(|value| value.to_str());
    let servers = servers
        .into_iter()
        .map(|(name, mut server)| {
            if server.get("transport").and_then(serde_json::Value::as_str) == Some("stdio")
                && let Some(agent) = agent
                && let Some(server) = server.as_object_mut()
            {
                let env = server.entry("env").or_insert_with(|| json!({}));
                if let Some(env) = env.as_object_mut() {
                    env.insert("ENSEMBLR_AGENT".into(), json!(agent));
                }
            }
            (name, server)
        })
        .collect::<serde_json::Map<_, _>>();
    let mut config = json!({"mcpServers":servers});
    if let Some(prompt) = &settings.append_system_prompt {
        config["developerPrompt"] = json!(prompt);
    }
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn opening_config_preserves_mcp_and_prompt_and_injects_agent_into_stdio() {
        let mut settings = ensemblr_harness::SpawnSettings::new("/work/notes");
        settings.append_system_prompt = Some("Use the notes tools".into());
        settings.mcp_configs = vec![json!({"mcpServers":{
            "local":{"command":"notes-server","args":["serve"]},
            "remote":{"type":"http","url":"https://tools.example.test/mcp","headers":{"Authorization":"Bearer made-up"}}
        }}).to_string()];
        settings.environment = vec![("ENSEMBLR_AGENT".into(), Some("muse".into()))];
        let config = config(&settings).await;
        assert_eq!(config["developerPrompt"], "Use the notes tools");
        assert_eq!(config["mcpServers"]["local"]["transport"], "stdio");
        assert_eq!(
            config["mcpServers"]["local"]["env"]["ENSEMBLR_AGENT"],
            "muse"
        );
        assert_eq!(
            config["mcpServers"]["remote"]["transport"],
            "streamableHttp"
        );
        assert_eq!(
            config["mcpServers"]["remote"]["headers"]["Authorization"],
            "Bearer made-up"
        );
    }
}
