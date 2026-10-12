//! What a Task's `claude` starts with for its Connectors (ADR 0056).
//!
//! The Task's effective setting decides for each Connector the catalog
//! holds, and for each one a layer names. Off leaves the server out with
//! Claude Code's `deniedMcpServers`, which reaches plugin and claude.ai
//! servers too; Ask first adds an `ask` rule on its tools. Below Full
//! access a Connector that loads is also let through the sandbox: an
//! Online service's host on its own port, an App on this computer's port
//! on the loopback, and a Program on this computer started on the host.

use concierge_claude::mcp_tool_prefix;
use concierge_computer_use::SERVER_NAME;
use concierge_core::{
    AccessLevel, ConnectorAddress, ConnectorChoices, ConnectorName, ConnectorSetting, HostPattern,
};
use concierge_store::{CatalogEntry, CatalogTransport};
use serde_json::{Map, Value, json};

/// What a Task's `claude` starts with for its Connectors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The Connectors it doesn't get, in name order.
    pub(crate) denied: Vec<ConnectorName>,
    /// The Connectors whose every call asks first, in name order.
    pub(crate) ask_first: Vec<ConnectorName>,
    /// Below Full access, the hosts of the Online services it gets, each
    /// on its own port.
    pub(crate) hosts: Vec<(HostPattern, u16)>,
    /// Below Full access, the ports of the Apps on this computer it gets,
    /// on the loopback.
    pub(crate) ports: Vec<u16>,
    /// Below Full access, the Programs on this computer it gets, which the
    /// daemon runs on the host for it.
    pub(crate) programs: Vec<Program>,
}

/// A Program on this computer, as the catalog has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Program {
    /// Its Connector's name.
    pub(crate) name: ConnectorName,
    /// The program.
    pub(crate) command: String,
    /// Its arguments.
    pub(crate) args: Vec<String>,
    /// The environment its configuration gives it.
    pub(crate) env: Vec<(String, String)>,
}

impl Plan {
    /// The plan for a Task at `level` whose layers, the most specific
    /// first, are `layers`, with the Connectors `catalog` holds.
    pub(crate) fn new(
        catalog: &[CatalogEntry],
        layers: &[&ConnectorChoices],
        level: AccessLevel,
    ) -> Self {
        let mut names: Vec<ConnectorName> =
            catalog.iter().map(|entry| entry.name.clone()).collect();
        names.extend(
            layers
                .iter()
                .flat_map(|layer| layer.named().map(|(name, _)| name.clone())),
        );
        names.sort();
        names.dedup();
        let mut plan = Self::default();
        for name in names {
            let setting = ConnectorChoices::effective(layers, &name);
            match setting {
                ConnectorSetting::Off => {
                    plan.denied.push(name);
                    continue;
                }
                ConnectorSetting::AskFirst => plan.ask_first.push(name.clone()),
                ConnectorSetting::Allowed => {}
            }
            if level != AccessLevel::FullAccess
                && let Some(entry) = catalog.iter().find(|entry| entry.name == name)
            {
                plan.let_through(entry);
            }
        }
        plan
    }

    /// Lets the Connector `entry` describes through the sandbox.
    fn let_through(&mut self, entry: &CatalogEntry) {
        match &entry.transport {
            CatalogTransport::Http { url }
            | CatalogTransport::Sse { url }
            | CatalogTransport::WebSocket { url } => {
                let Some(address) = ConnectorAddress::parse(url) else {
                    return;
                };
                if address.is_loopback() {
                    if !self.ports.contains(&address.port) {
                        self.ports.push(address.port);
                    }
                } else if let Ok(host) = address.host.parse::<HostPattern>() {
                    let host = (host, address.port);
                    if !self.hosts.contains(&host) {
                        self.hosts.push(host);
                    }
                }
            }
            // Concierge's own Computer use server needs Full access, and a
            // Program without a command can't be started.
            CatalogTransport::Program { command, args, env }
                if !command.is_empty() && entry.name.as_str() != SERVER_NAME =>
            {
                self.programs.push(Program {
                    name: entry.name.clone(),
                    command: command.clone(),
                    args: args.clone(),
                    env: env.clone(),
                });
            }
            // A claude.ai connector goes through Anthropic's API, which every
            // level reaches.
            CatalogTransport::Program { .. }
            | CatalogTransport::ClaudeAi { .. }
            | CatalogTransport::Unknown => {}
        }
    }

    /// The Claude Code settings that leave out the denied Connectors and
    /// ask before every call to the Ask first ones, or `None` when there
    /// are none of either.
    pub(crate) fn settings(&self) -> Option<Value> {
        if self.denied.is_empty() && self.ask_first.is_empty() {
            return None;
        }
        let mut settings = Map::new();
        if !self.denied.is_empty() {
            let denied: Vec<Value> = self
                .denied
                .iter()
                .map(|name| json!({"serverName": name.as_str()}))
                .collect();
            settings.insert("deniedMcpServers".to_owned(), Value::Array(denied));
        }
        if !self.ask_first.is_empty() {
            let ask: Vec<Value> = self
                .ask_first
                .iter()
                .map(|name| Value::String(rule(name)))
                .collect();
            settings.insert("permissions".to_owned(), json!({"ask": ask}));
        }
        Some(Value::Object(settings))
    }

    /// The prefixes of the tools of the Ask first Connectors.
    pub(crate) fn ask_prefixes(&self) -> Vec<String> {
        self.ask_first
            .iter()
            .map(|name| mcp_tool_prefix(name.as_str()))
            .collect()
    }
}

/// The permission rule that matches every tool of the Connector `name`:
/// its tools' prefix without the trailing `__`.
fn rule(name: &ConnectorName) -> String {
    let prefix = mcp_tool_prefix(name.as_str());
    prefix
        .strip_suffix("__")
        .map_or_else(|| prefix.clone(), str::to_owned)
}

#[cfg(test)]
mod tests {
    use concierge_core::{
        AccessLevel, ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting,
    };
    use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};
    use serde_json::json;

    use super::{Plan, Program};

    fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    fn entry(text: &str, transport: CatalogTransport) -> CatalogEntry {
        CatalogEntry {
            name: name(text),
            transport,
            status: CatalogStatus::Connected,
            error: None,
            tools: Vec::new(),
            scope: Some("user".to_owned()),
            source: Some("user".to_owned()),
            directory: None,
            seen: 1,
        }
    }

    fn url(text: &str) -> CatalogTransport {
        CatalogTransport::Http {
            url: text.to_owned(),
        }
    }

    fn catalog() -> Vec<CatalogEntry> {
        vec![
            entry("linear", url("https://mcp.linear.app/mcp?account=secret")),
            entry("plugin:hm:mailspring", url("http://127.0.0.1:2587/mcp")),
            entry(
                "plugin:hm:rea",
                CatalogTransport::Program {
                    command: "rea".to_owned(),
                    args: vec!["mcp".to_owned()],
                    env: Vec::new(),
                },
            ),
            entry(
                "claude.ai Slack",
                CatalogTransport::ClaudeAi {
                    url: Some("https://mcp.slack.com/mcp".to_owned()),
                },
            ),
        ]
    }

    fn set(
        choices: ConnectorChoices,
        connector: &str,
        setting: ConnectorSetting,
    ) -> ConnectorChoices {
        choices.changed(&ConnectorChange {
            connector: Some(name(connector)),
            setting: Some(setting),
        })
    }

    #[test]
    fn with_nothing_said_every_connector_is_allowed_and_nothing_is_added() {
        let plan = Plan::new(&catalog(), &[], AccessLevel::FullAccess);

        assert_eq!(plan, Plan::default());
        assert_eq!(plan.settings(), None);
    }

    #[test]
    fn off_denies_the_server_and_ask_first_asks_for_every_tool() {
        let defaults = set(ConnectorChoices::new(), "linear", ConnectorSetting::Off);
        let task = set(
            ConnectorChoices::new(),
            "claude.ai Slack",
            ConnectorSetting::AskFirst,
        );

        let plan = Plan::new(&catalog(), &[&task, &defaults], AccessLevel::FullAccess);

        assert_eq!(
            plan.settings(),
            Some(json!({
                "deniedMcpServers": [{"serverName": "linear"}],
                "permissions": {"ask": ["mcp__claude_ai_Slack"]},
            }))
        );
        assert_eq!(plan.ask_prefixes(), ["mcp__claude_ai_Slack__"]);
        assert!(plan.hosts.is_empty() && plan.ports.is_empty() && plan.programs.is_empty());
    }

    #[test]
    fn a_connector_named_only_by_a_layer_is_still_left_out() {
        let automation = ConnectorChoices::only([name("plugin:hm:mailspring")]);
        let project = set(
            ConnectorChoices::new(),
            "added-later",
            ConnectorSetting::Off,
        );

        let plan = Plan::new(&[], &[&automation, &project], AccessLevel::FullAccess);

        assert_eq!(plan.denied, [name("added-later")]);
    }

    #[test]
    fn below_full_access_what_loads_is_let_through_the_sandbox() {
        let plan = Plan::new(&catalog(), &[], AccessLevel::Sandboxed);

        assert_eq!(
            plan.hosts,
            [("mcp.linear.app".parse().unwrap(), 443)],
            "{plan:?}"
        );
        assert_eq!(plan.ports, [2587]);
        assert_eq!(
            plan.programs,
            [Program {
                name: name("plugin:hm:rea"),
                command: "rea".to_owned(),
                args: vec!["mcp".to_owned()],
                env: Vec::new(),
            }]
        );
    }

    #[test]
    fn a_connector_that_is_off_is_not_let_through() {
        let everything_off = ConnectorChoices::only([]);

        let plan = Plan::new(&catalog(), &[&everything_off], AccessLevel::FolderAccess);

        assert_eq!(plan.denied.len(), 4);
        assert!(plan.hosts.is_empty() && plan.ports.is_empty() && plan.programs.is_empty());
    }

    #[test]
    fn computer_use_and_a_program_without_a_command_are_never_started_on_the_host() {
        let catalog = [
            entry(
                concierge_computer_use::SERVER_NAME,
                CatalogTransport::Program {
                    command: "concierge-computer-use-mcp".to_owned(),
                    args: Vec::new(),
                    env: Vec::new(),
                },
            ),
            entry(
                "blank",
                CatalogTransport::Program {
                    command: String::new(),
                    args: Vec::new(),
                    env: Vec::new(),
                },
            ),
        ];

        assert_eq!(
            Plan::new(&catalog, &[], AccessLevel::HomeAccess).programs,
            Vec::new()
        );
    }
}
