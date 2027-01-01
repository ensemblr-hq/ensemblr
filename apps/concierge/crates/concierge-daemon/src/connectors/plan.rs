//! What a Task's `claude` starts with for its Connectors (ADR 0056).
//!
//! The Task's effective setting decides for each Connector that applies in
//! its working directory, and for each one a layer names. Off leaves the
//! server out with Claude Code's `deniedMcpServers`, which reaches plugin
//! and claude.ai servers too; Ask first adds an `ask` rule on its tools.
//! Below Full access a Connector that loads is also let through the
//! sandbox: an Online service's host on its own port and an App on this
//! computer's port on the loopback. At every level an allowed Program on
//! this computer is started on the host whenever `claude` runs in a
//! sandbox, Full access's included, which refuses Apple Events (ADR 0185);
//! one that asks first stays in the sandbox, where nothing else in the
//! sandbox can reach it without the question.
//!
//! A server Claude Code won't load, one the user turned off in Claude Code
//! or a project's server waiting for their approval, opens nothing.
//!
//! The apps of the user's Codex account apply to a Codex Task alone (ADR
//! 0096). Its plan gives each app's ids the app's effective setting, which
//! `ensemblr-codex` turns into the thread's `apps` configuration; Codex
//! reaches them through `chatgpt.com`, which every level reaches already,
//! so none is let through the sandbox.

use std::path::Path;

use concierge_computer_use::SERVER_NAME;
use concierge_core::{
    AccessLevel, ConnectorAddress, ConnectorChoices, ConnectorName, ConnectorSetting,
    ENSEMBLR_CONNECTOR, Harness, HostPattern,
};
use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};
use ensemblr_harness::mcp_tool_prefix;
use serde_json::{Map, Value, json};

use super::{applies, is_codex_app};
use crate::agents::SERVER_NAME as AGENTS_SERVER;

/// Claude Code's code for a project's server the user hasn't approved,
/// which it keeps per directory.
const AWAITING_APPROVAL: &str = "APPROVAL_REQUIRED";

/// Claude Code's code for a server a managed policy blocks, which holds on
/// the whole machine.
const POLICY_BLOCKED: &str = "POLICY_BLOCKED";

/// The Ensemblr tool that changes Ensemblr's app settings: every call to it
/// asks the user, at every Approval mode (ADR 0124).
pub(crate) const ENSEMBLR_SETTINGS_TOOL: &str = "mcp__ensemblr__ensemblr_update_app_settings";

/// What a Task's `claude` starts with for its Connectors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The Harness it is for.
    pub(crate) harness: Harness,
    /// Every Connector it decides about, in name order: those the catalog
    /// has where it runs, and those a layer names. A server it reports
    /// that isn't one of them is new to it.
    pub(crate) decided: Vec<ConnectorName>,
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
    /// The allowed Programs on this computer it gets, which the daemon runs
    /// on the host for it when it runs in a sandbox.
    pub(crate) programs: Vec<Program>,
    /// For a Codex Task, the setting each id of each Codex app gets.
    pub(crate) codex_apps: Vec<(String, ConnectorSetting)>,
    /// For a Codex Task, the prefixes of the calls to each Codex app's
    /// tools, with the app's Connector: one Connector may have several.
    pub(crate) app_prefixes: Vec<(String, ConnectorName)>,
    /// Whether the layers turn the Ensemblr Connector on: the Harness gets
    /// Ensemblr's server while Ensemblr runs (ADR 0124).
    pub(crate) ensemblr: bool,
    /// Whether the Harness gets Concierge's own tools for starting agents
    /// (ADR 0325): unless a layer names them and turns them off.
    pub(crate) agents: bool,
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
    /// The plan for a Task on `harness` at `level` running in
    /// `working_directory` whose layers, the most specific first, are
    /// `layers`, with the Connectors `catalog` holds that apply there. Codex
    /// apps apply to a Codex Task alone. Returns the effective launch plan.
    /// Claude Code's allowed Programs run on the host because even Full access's
    /// sandbox refuses Apple Events; Codex and Pi load their own Programs.
    pub(crate) fn new(
        catalog: &[CatalogEntry],
        layers: &[&ConnectorChoices],
        level: AccessLevel,
        working_directory: &Path,
        harness: Harness,
    ) -> Self {
        let applying: Vec<&CatalogEntry> = applies::in_directory(catalog, working_directory)
            .into_iter()
            .filter(|entry| harness == Harness::Codex || !is_codex_app(entry))
            .collect();
        let mut names: Vec<ConnectorName> =
            applying.iter().map(|entry| entry.name.clone()).collect();
        names.extend(
            layers
                .iter()
                .flat_map(|layer| layer.named().map(|(name, _)| name.clone())),
        );
        names.sort();
        names.dedup();
        let mut plan = Self {
            harness,
            decided: names.clone(),
            ..Self::default()
        };
        for entry in &applying {
            if let CatalogTransport::CodexApp { ids, tool_prefixes } = &entry.transport {
                let setting = ConnectorChoices::effective(layers, &entry.name);
                plan.codex_apps
                    .extend(ids.iter().map(|id| (id.clone(), setting)));
                plan.app_prefixes.extend(
                    tool_prefixes
                        .iter()
                        .map(|prefix| (prefix.clone(), entry.name.clone())),
                );
            }
        }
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
            if let Some(entry) = applying.iter().find(|entry| entry.name == name)
                && loads(entry, working_directory)
            {
                if harness == Harness::ClaudeCode {
                    plan.host(entry, setting);
                }
                if level != AccessLevel::FullAccess {
                    plan.let_through(entry);
                }
            }
        }
        plan.ensemblr = ensemblr_on(layers);
        plan.agents = !plan
            .denied
            .iter()
            .any(|name| name.as_str() == AGENTS_SERVER);
        plan
    }

    /// Lets the Connector `entry` describes through the sandbox's network.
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
            // A Program on this computer runs on the host ([`Plan::host`]).
            // A claude.ai connector goes through Anthropic's API, which every
            // level reaches.
            // A Codex app goes through `chatgpt.com`, which every level
            // reaches.
            CatalogTransport::Program { .. }
            | CatalogTransport::ClaudeAi { .. }
            | CatalogTransport::CodexApp { .. }
            | CatalogTransport::Unknown => {}
        }
    }

    /// Has the daemon run the Program on this computer `entry` describes
    /// on the host, when its `setting` allows it, for a `claude` that runs
    /// in a sandbox. Concierge's own Computer use server needs Full access
    /// without one, and a Program without a command can't be started. One
    /// that asks first stays in the sandbox: anything there could reach it
    /// on the host without the question.
    fn host(&mut self, entry: &CatalogEntry, setting: ConnectorSetting) {
        if let CatalogTransport::Program { command, args, env } = &entry.transport
            && setting == ConnectorSetting::Allowed
            && !command.is_empty()
            && entry.name.as_str() != SERVER_NAME
        {
            self.programs.push(Program {
                name: entry.name.clone(),
                command: command.clone(),
                args: args.clone(),
                env: env.clone(),
            });
        }
    }

    /// The Claude Code settings that leave out the denied Connectors and
    /// ask before every call to the Ask first ones, or `None` when there
    /// are none of either.
    pub(crate) fn settings(&self) -> Option<Value> {
        if self.denied.is_empty() && self.ask_first.is_empty() && !self.ensemblr {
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
        let ask: Vec<Value> = self
            .ask_first
            .iter()
            .map(rule)
            .chain(self.ensemblr.then(|| ENSEMBLR_SETTINGS_TOOL.to_owned()))
            .map(Value::String)
            .collect();
        if !ask.is_empty() {
            settings.insert("permissions".to_owned(), json!({"ask": ask}));
        }
        Some(Value::Object(settings))
    }

    /// The tools every call to which asks, whatever the Connector's
    /// setting, each with its Connector: Ensemblr's settings tool while the
    /// Ensemblr Connector is on.
    pub(crate) fn always_ask(&self) -> Vec<(String, ConnectorName)> {
        let ensemblr = ConnectorName::new(ENSEMBLR_CONNECTOR).ok();
        ensemblr
            .filter(|_| self.ensemblr)
            .map(|name| (ENSEMBLR_SETTINGS_TOOL.to_owned(), name))
            .into_iter()
            .collect()
    }

    /// The prefixes of the tools of the Ask first Connectors, each with its
    /// Connector.
    pub(crate) fn ask_prefixes(&self) -> Vec<(String, ConnectorName)> {
        self.ask_first
            .iter()
            .flat_map(|name| {
                tool_prefixes(&self.app_prefixes, name)
                    .into_iter()
                    .map(|prefix| (prefix, name.clone()))
            })
            .collect()
    }
}

/// The prefixes of the calls to the Connector `name`'s tools: those
/// `app_prefixes` gives a Codex app, and the one Claude Code gives any
/// other.
pub(crate) fn tool_prefixes(
    app_prefixes: &[(String, ConnectorName)],
    name: &ConnectorName,
) -> Vec<String> {
    let apps: Vec<String> = app_prefixes
        .iter()
        .filter(|(_, app)| app == name)
        .map(|(prefix, _)| prefix.clone())
        .collect();
    if apps.is_empty() {
        vec![mcp_tool_prefix(name.as_str())]
    } else {
        apps
    }
}

/// Whether Claude Code would load the server `entry` describes for a
/// `claude` in `working_directory`: not one a managed policy blocks,
/// anywhere, nor one the user turned off in Claude Code or a project's
/// server waiting for their approval. Claude Code keeps those two per
/// directory, so such a status reported from another directory doesn't
/// hold here.
fn loads(entry: &CatalogEntry, working_directory: &Path) -> bool {
    let code = entry.error_code.as_deref();
    if code == Some(POLICY_BLOCKED) {
        return false;
    }
    let held_back = entry.status == CatalogStatus::Disabled || code == Some(AWAITING_APPROVAL);
    !held_back
        || entry
            .reported_in
            .as_deref()
            .is_some_and(|there| !applies::same_directory(there, working_directory))
}

/// The permission rule that matches every tool of the Connector `name`:
/// its tools' prefix without the trailing `__`.
fn rule(name: &ConnectorName) -> String {
    let prefix = mcp_tool_prefix(name.as_str());
    prefix
        .strip_suffix("__")
        .map_or_else(|| prefix.clone(), str::to_owned)
}

/// Whether the most specific named Ensemblr choice in `layers` permits its Connector.
/// Returns false when no layer names Ensemblr, matching the next Harness launch.
pub(super) fn ensemblr_on(layers: &[&ConnectorChoices]) -> bool {
    ConnectorName::new(ENSEMBLR_CONNECTOR)
        .is_ok_and(|name| ConnectorChoices::effective(layers, &name) != ConnectorSetting::Off)
}

#[cfg(test)]
mod tests;
