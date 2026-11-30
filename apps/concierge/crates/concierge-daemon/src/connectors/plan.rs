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

use super::applies;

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
    /// apps apply to a Codex Task alone.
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
                // Even Full access's sandbox refuses Apple Events (ADR 0185).
                // A Program in Claude Code's catalog is Claude Code's: Codex
                // and Pi load their own (ADR 0087, 0089), so they get none
                // run outside their sandbox.
                if harness == Harness::ClaudeCode {
                    plan.host(entry, setting);
                }
                if level != AccessLevel::FullAccess {
                    plan.let_through(entry);
                }
            }
        }
        plan.ensemblr = ConnectorName::new(ENSEMBLR_CONNECTOR)
            .is_ok_and(|name| ConnectorChoices::effective(layers, &name) != ConnectorSetting::Off);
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

/// Whether `entry` is an app of the user's Codex account.
fn is_codex_app(entry: &CatalogEntry) -> bool {
    matches!(entry.transport, CatalogTransport::CodexApp { .. })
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

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use concierge_core::{
        AccessLevel, ConnectorChange, ConnectorChoices, ConnectorName, ConnectorSetting, Harness,
    };
    use concierge_store::{CatalogEntry, CatalogStatus, CatalogTransport};
    use serde_json::json;

    use super::{Plan, Program};

    /// Parses the given name for a connector fixture.
    pub(super) fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    /// Returns a connected catalogue entry for the given name and transport.
    pub(super) fn entry(text: &str, transport: CatalogTransport) -> CatalogEntry {
        CatalogEntry {
            name: name(text),
            transport,
            status: CatalogStatus::Connected,
            error: None,
            error_code: None,
            tools: Vec::new(),
            scope: Some("user".to_owned()),
            source: Some("user".to_owned()),
            directory: None,
            reported_in: None,
            seen: 1,
        }
    }

    fn url(text: &str) -> CatalogTransport {
        CatalogTransport::Http {
            url: text.to_owned(),
        }
    }

    /// Returns the standard set of connector catalogue fixtures.
    pub(super) fn catalog() -> Vec<CatalogEntry> {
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

    /// Returns the choices with the given connector set to the requested setting.
    pub(super) fn set(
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
        let plan = Plan::new(
            &catalog(),
            &[],
            AccessLevel::FullAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        );

        assert_eq!(plan.decided.len(), 4);
        assert_eq!(
            Plan {
                decided: Vec::new(),
                programs: Vec::new(),
                ..plan.clone()
            },
            Plan::default()
        );
        assert_eq!(plan.settings(), None);
    }

    #[test]
    fn at_full_access_an_allowed_program_is_hosted_and_nothing_let_through() {
        let asks = set(
            ConnectorChoices::new(),
            "plugin:hm:rea",
            ConnectorSetting::AskFirst,
        );
        let hosted = |layers: &[&ConnectorChoices]| {
            Plan::new(
                &catalog(),
                layers,
                AccessLevel::FullAccess,
                Path::new("/work"),
                Harness::ClaudeCode,
            )
        };

        let allowed = hosted(&[]);
        let asking = hosted(&[&asks]);

        assert_eq!(
            (allowed.hosts, allowed.ports, allowed.programs),
            (
                Vec::new(),
                Vec::new(),
                vec![Program {
                    name: name("plugin:hm:rea"),
                    command: "rea".to_owned(),
                    args: vec!["mcp".to_owned()],
                    env: Vec::new(),
                }],
            ),
        );
        assert_eq!(asking.programs, Vec::new());
    }

    #[test]
    fn off_denies_the_server_and_ask_first_asks_for_every_tool() {
        let defaults = set(ConnectorChoices::new(), "linear", ConnectorSetting::Off);
        let task = set(
            ConnectorChoices::new(),
            "claude.ai Slack",
            ConnectorSetting::AskFirst,
        );

        let plan = Plan::new(
            &catalog(),
            &[&task, &defaults],
            AccessLevel::FullAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        );

        assert_eq!(
            plan.settings(),
            Some(json!({
                "deniedMcpServers": [{"serverName": "linear"}],
                "permissions": {"ask": ["mcp__claude_ai_Slack"]},
            }))
        );
        assert_eq!(
            plan.ask_prefixes(),
            [("mcp__claude_ai_Slack__".to_owned(), name("claude.ai Slack"))]
        );
        assert!(plan.hosts.is_empty() && plan.ports.is_empty());
    }

    #[test]
    fn a_connector_named_only_by_a_layer_is_still_left_out() {
        let automation = ConnectorChoices::only([name("plugin:hm:mailspring")]);
        let project = set(
            ConnectorChoices::new(),
            "added-later",
            ConnectorSetting::Off,
        );

        let plan = Plan::new(
            &[],
            &[&automation, &project],
            AccessLevel::FullAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        );

        assert_eq!(plan.denied, [name("added-later")]);
    }

    #[test]
    fn below_full_access_what_loads_is_let_through_the_sandbox() {
        let plan = Plan::new(
            &catalog(),
            &[],
            AccessLevel::Sandboxed,
            Path::new("/work"),
            Harness::ClaudeCode,
        );

        assert_eq!(
            (plan.hosts, plan.ports, plan.programs,),
            (
                vec![("mcp.linear.app".parse().unwrap(), 443)],
                vec![2587],
                vec![Program {
                    name: name("plugin:hm:rea"),
                    command: "rea".to_owned(),
                    args: vec!["mcp".to_owned()],
                    env: Vec::new(),
                }],
            ),
        );
    }

    #[test]
    fn a_connector_that_is_off_is_not_let_through() {
        let everything_off = ConnectorChoices::only([]);

        let plan = Plan::new(
            &catalog(),
            &[&everything_off],
            AccessLevel::FolderAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        );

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
            Plan::new(
                &catalog,
                &[],
                AccessLevel::HomeAccess,
                Path::new("/work"),
                Harness::ClaudeCode
            )
            .programs,
            Vec::new()
        );
    }

    fn program(text: &str) -> CatalogEntry {
        entry(
            text,
            CatalogTransport::Program {
                command: text.to_owned(),
                args: Vec::new(),
                env: Vec::new(),
            },
        )
    }

    #[test]
    fn a_program_that_asks_first_stays_in_the_sandbox() {
        let defaults = set(
            ConnectorChoices::new(),
            "plugin:hm:rea",
            ConnectorSetting::AskFirst,
        );

        let plan = Plan::new(
            &catalog(),
            &[&defaults],
            AccessLevel::Sandboxed,
            Path::new("/work"),
            Harness::ClaudeCode,
        );

        assert_eq!(plan.programs, Vec::new());
        assert_eq!(plan.ask_first, [name("plugin:hm:rea")]);
        // An Online service or an App that asks first is still reached.
        assert_eq!(plan.ports, [2587]);
    }

    #[test]
    fn only_a_claude_code_task_gets_a_program_run_on_the_host() {
        let catalog = [program("notes")];
        for (harness, hosted) in [
            (Harness::ClaudeCode, 1),
            (Harness::Codex, 0),
            (Harness::Pi, 0),
        ] {
            let plan = Plan::new(
                &catalog,
                &[],
                AccessLevel::Sandboxed,
                Path::new("/work"),
                harness,
            );

            assert_eq!(plan.programs.len(), hosted, "{harness:?}");
        }
    }

    #[test]
    fn a_directorys_own_connector_applies_in_that_directory_alone() {
        let own = CatalogEntry {
            directory: Some(PathBuf::from("/work/taxes")),
            scope: Some("project".to_owned()),
            source: Some("project".to_owned()),
            ..program("ledger")
        };
        let other = CatalogEntry {
            directory: Some(PathBuf::from("/work/mail")),
            ..entry("mail-files", url("https://files.example.com/"))
        };
        let catalog = [own, other];
        let plan_in = |directory: &str| {
            Plan::new(
                &catalog,
                &[],
                AccessLevel::FolderAccess,
                Path::new(directory),
                Harness::ClaudeCode,
            )
        };

        let there = plan_in("/work/taxes");
        assert_eq!(there.programs.len(), 1);
        assert_eq!(there.hosts, Vec::new());
        let elsewhere = plan_in("/work/elsewhere");
        assert!(elsewhere.programs.is_empty() && elsewhere.hosts.is_empty());
        // Off leaves it out where it applies.
        let off = ConnectorChoices::only([]);
        let denied = Plan::new(
            &catalog,
            &[&off],
            AccessLevel::FolderAccess,
            Path::new("/work/taxes"),
            Harness::ClaudeCode,
        );
        assert_eq!(denied.denied, [name("ledger")]);
    }

    #[test]
    fn what_claude_code_wont_load_opens_nothing() {
        let disabled = CatalogEntry {
            status: CatalogStatus::Disabled,
            ..program("off-in-claude-code")
        };
        let waiting = CatalogEntry {
            status: CatalogStatus::Failed,
            error_code: Some("APPROVAL_REQUIRED".to_owned()),
            ..entry("waiting", url("https://waiting.example.com/"))
        };
        let blocked = CatalogEntry {
            error_code: Some("POLICY_BLOCKED".to_owned()),
            ..entry("blocked", url("http://127.0.0.1:4000/"))
        };
        let wildcard = entry("everywhere", url("https://*.com/mcp"));
        let failed = CatalogEntry {
            status: CatalogStatus::Failed,
            error_code: Some("CONNECT_TIMEOUT".to_owned()),
            ..entry("flaky", url("https://flaky.example.com/"))
        };

        let plan = Plan::new(
            &[disabled, waiting, blocked, wildcard, failed],
            &[],
            AccessLevel::FolderAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        );

        assert!(
            plan.programs.is_empty() && plan.ports.is_empty(),
            "{plan:?}"
        );
        // A server that failed for another reason is still let through, so
        // it can start once it works.
        assert_eq!(plan.hosts, [("flaky.example.com".parse().unwrap(), 443)]);
    }

    #[test]
    fn a_server_turned_off_in_one_directory_is_still_let_through_in_another() {
        let disabled = CatalogEntry {
            status: CatalogStatus::Disabled,
            reported_in: Some(PathBuf::from("/work/taxes")),
            ..program("rea")
        };
        let catalog = [disabled];
        let plan_in = |directory: &str| {
            Plan::new(
                &catalog,
                &[],
                AccessLevel::HomeAccess,
                Path::new(directory),
                Harness::ClaudeCode,
            )
            .programs
        };

        assert_eq!(plan_in("/work/taxes"), Vec::new());
        assert_eq!(plan_in("/work/mail").len(), 1);
    }

    #[test]
    fn a_server_a_policy_blocks_in_one_directory_is_held_back_in_every_one() {
        let blocked = CatalogEntry {
            status: CatalogStatus::Failed,
            error_code: Some("POLICY_BLOCKED".to_owned()),
            reported_in: Some(PathBuf::from("/home/ada")),
            ..program("rea")
        };
        let catalog = [blocked];
        for directory in ["/home/ada", "/work/mail"] {
            let plan = Plan::new(
                &catalog,
                &[],
                AccessLevel::HomeAccess,
                Path::new(directory),
                Harness::ClaudeCode,
            );
            assert_eq!(plan.programs, Vec::new(), "{directory}");
        }
    }

    #[test]
    fn only_a_layer_naming_ensemblr_turns_it_on_and_then_its_settings_tool_always_asks() {
        let everything = ConnectorChoices::new().changed(&ConnectorChange {
            connector: None,
            setting: Some(ConnectorSetting::Allowed),
        });
        let plain = Plan::new(
            &catalog(),
            &[&everything],
            AccessLevel::FullAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        );
        assert!(!plain.ensemblr);
        assert_eq!(plain.settings(), None);
        assert_eq!(plain.always_ask(), Vec::new());

        let task = set(
            ConnectorChoices::new(),
            "ensemblr",
            ConnectorSetting::Allowed,
        );
        let on = Plan::new(
            &catalog(),
            &[&task, &everything],
            AccessLevel::FullAccess,
            Path::new("/work"),
            Harness::ClaudeCode,
        );
        assert!(on.ensemblr);
        assert_eq!(
            on.settings(),
            Some(json!({"permissions": {"ask": ["mcp__ensemblr__ensemblr_update_app_settings"]}}))
        );
        assert_eq!(
            on.always_ask(),
            [(
                "mcp__ensemblr__ensemblr_update_app_settings".to_owned(),
                name("ensemblr")
            )]
        );
    }
}

#[cfg(test)]
mod codex_app_tests {
    use std::path::Path;

    use concierge_core::{AccessLevel, ConnectorChoices, ConnectorSetting, Harness};
    use concierge_store::{CatalogEntry, CatalogTransport};

    use super::Plan;
    use super::tests::{catalog, entry, name, set};

    /// Builds a Codex app catalogue entry for the given name and connector ids.
    fn app(text: &str, ids: &[&str]) -> CatalogEntry {
        CatalogEntry {
            scope: None,
            source: Some("codex".to_owned()),
            ..entry(
                &format!("Codex {text}"),
                CatalogTransport::CodexApp {
                    ids: ids.iter().map(|id| (*id).to_owned()).collect(),
                    tool_prefixes: vec![format!("mcp__codex_apps__{}.", text.to_lowercase())],
                },
            )
        }
    }

    /// Checks the Codex plan applies the setting for each app connector id.
    #[test]
    fn a_codex_tasks_plan_gives_each_app_id_its_effective_setting() {
        let mut catalog = catalog();
        catalog.push(app("GitHub", &["connector_1", "connector_2"]));
        catalog.push(app("Linear", &["connector_3"]));
        catalog.push(app("Figma", &["connector_4"]));
        let defaults = set(
            ConnectorChoices::new(),
            "Codex GitHub",
            ConnectorSetting::AskFirst,
        );
        let task = set(
            ConnectorChoices::new(),
            "Codex Linear",
            ConnectorSetting::Off,
        );

        let plan = Plan::new(
            &catalog,
            &[&task, &defaults],
            AccessLevel::Sandboxed,
            Path::new("/work"),
            Harness::Codex,
        );

        assert_eq!(
            plan.codex_apps,
            [
                ("connector_4".to_owned(), ConnectorSetting::Allowed),
                ("connector_1".to_owned(), ConnectorSetting::AskFirst),
                ("connector_2".to_owned(), ConnectorSetting::AskFirst),
                ("connector_3".to_owned(), ConnectorSetting::Off),
            ]
        );
        assert_eq!(plan.denied, [name("Codex Linear")]);
        assert_eq!(
            plan.ask_prefixes(),
            [("mcp__codex_apps__github.".to_owned(), name("Codex GitHub"))]
        );
        assert_eq!(plan.decided.len(), 7);
        assert_eq!(plan.ports, [2587]);
    }

    /// Checks that Claude Code and Pi plans omit Codex apps.
    #[test]
    fn a_claude_code_tasks_plan_has_no_codex_app_in_what_applies() {
        let mut catalog = catalog();
        catalog.push(app("GitHub", &["connector_1"]));

        for harness in [Harness::ClaudeCode, Harness::Pi] {
            let plan = Plan::new(
                &catalog,
                &[],
                AccessLevel::FullAccess,
                Path::new("/work"),
                harness,
            );

            assert_eq!(plan.decided.len(), 4, "{harness:?}");
            assert!(!plan.decided.contains(&name("Codex GitHub")));
            assert!(plan.codex_apps.is_empty() && plan.app_prefixes.is_empty());
        }
    }
}
