//! A Session's Connectors as the composer's panel shows them (ADR 0145):
//! the daemon's list (`SessionDetail::mcp_servers`), grouped by where each
//! comes from, and how many the Session gets.

use ensemblr_client::{McpServerInfo, SessionDetail};
use ensemblr_core::HarnessId;
use ensemblr_core::connector::{ConnectorSetting, ConnectorSource};

use crate::model::chat::TabKey;
use crate::model::workspaces::Store;

/// The panel's facts for one tab: its Session's Harness and Connectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Connectors {
    /// The Session's Harness.
    pub(crate) harness: HarnessId,
    /// Its Connectors, in the daemon's order; none until it lists them.
    pub(crate) servers: Vec<McpServerInfo>,
    /// The daemon listed them for the Session.
    pub(crate) listed: bool,
}

impl Connectors {
    /// `tab`'s, for every Session tab, listed once its detail says;
    /// `None` for a draft tab, which has no Session yet.
    pub(crate) fn of(tab: TabKey, store: &Store, detail: Option<&SessionDetail>) -> Option<Self> {
        let TabKey::Session(session) = tab else {
            return None;
        };
        let harness = store.sessions.get(&session)?.harness;
        let servers = detail.and_then(|detail| detail.mcp_servers.clone());
        Some(Self {
            harness,
            listed: servers.is_some(),
            servers: servers.unwrap_or_default(),
        })
    }

    /// How many the Session gets: every one not Off.
    pub(crate) fn count(&self) -> usize {
        self.servers
            .iter()
            .filter(|server| server.setting != ConnectorSetting::Off)
            .count()
    }

    /// The servers by where they come from, in the daemon's order.
    pub(crate) fn groups(&self) -> Vec<(ConnectorSource, Vec<&McpServerInfo>)> {
        let mut groups: Vec<(ConnectorSource, Vec<&McpServerInfo>)> = Vec::new();
        for server in &self.servers {
            match groups
                .iter_mut()
                .find(|(source, _)| *source == server.source)
            {
                Some((_, servers)) => servers.push(server),
                None => groups.push((server.source, vec![server])),
            }
        }
        groups
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::McpServerInfo;
    use ensemblr_core::HarnessId;
    use ensemblr_core::connector::{ConnectorSetting, ConnectorSource};

    use super::Connectors;

    fn server(name: &str, source: ConnectorSource, setting: ConnectorSetting) -> McpServerInfo {
        McpServerInfo {
            source,
            setting,
            ..McpServerInfo::named(name, "connected")
        }
    }

    #[test]
    fn the_count_leaves_out_what_is_off_and_groups_keep_the_daemons_order() {
        let connectors = Connectors {
            harness: HarnessId::ClaudeCode,
            servers: vec![
                server("a", ConnectorSource::Project, ConnectorSetting::Allowed),
                server("b", ConnectorSource::Project, ConnectorSetting::Off),
                server("c", ConnectorSource::User, ConnectorSetting::AskFirst),
            ],
            listed: true,
        };
        assert_eq!(connectors.count(), 2);
        let groups: Vec<(ConnectorSource, Vec<&str>)> = connectors
            .groups()
            .into_iter()
            .map(|(source, servers)| {
                (
                    source,
                    servers.iter().map(|server| server.name.as_str()).collect(),
                )
            })
            .collect();
        assert_eq!(
            groups,
            [
                (ConnectorSource::Project, vec!["a", "b"]),
                (ConnectorSource::User, vec!["c"]),
            ]
        );
    }
}
