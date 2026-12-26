//! Connectors: the MCP servers Claude Code would load in a Task, and what
//! the user lets Tasks do with each (ADR 0056).
//!
//! A Connector has one setting, Allowed, Ask first or Off. The default for
//! every Task is Allowed unless the user set another; a Project, an
//! Automation or a single Task can say otherwise, about one Connector by
//! name or about every Connector it doesn't name. [`ConnectorChoices`]
//! holds what one of them says and [`ConnectorChoices::effective`] reads
//! the layers, the most specific first.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::{CODEX_APP_PREFIX, ConnectorSetting};

/// The longest name a Connector may have, in characters.
pub const MAX_CONNECTOR_NAME: usize = 200;

/// The prefix Claude Code gives the name of a server a plugin ships:
/// `plugin:<plugin>:<server>`.
const PLUGIN_PREFIX: &str = "plugin:";

/// The prefix Claude Code gives a connector claude.ai provides.
const CLAUDE_AI_PREFIX: &str = "claude.ai ";

/// What a Connector gets when nothing says otherwise: Allowed, which is
/// what every Task got before Connectors existed.
pub const DEFAULT_CONNECTOR_SETTING: ConnectorSetting = ConnectorSetting::Allowed;

/// The Ensemblr Connector's name (ADR 0124): Concierge's own, as Computer
/// use's is, so the catalog never learns it, and Claude Code knows its
/// server by it, so its tools are `mcp__ensemblr__ensemblr_*`. It reaches
/// Ensemblr's agents, which run without a sandbox, so only a layer that
/// names it decides it: a layer's setting for every Connector it doesn't
/// name never reaches it, and with no name anywhere it is Off.
pub const ENSEMBLR_CONNECTOR: &str = "ensemblr";

/// The name Claude Code knows an MCP server by, which is also the name of
/// its Connector: `plugin:hm:mailspring`, `claude.ai Slack`, `linear`.
///
/// It is the key the server's configuration has, as Claude Code reports
/// it. Two Machines with the same configuration name their Connectors the
/// same, so a Project or an Automation can name one wherever it runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConnectorName(String);

impl ConnectorName {
    /// The Connector called `name`.
    ///
    /// # Errors
    ///
    /// [`InvalidConnectorName`] when `name` is empty or only whitespace,
    /// longer than [`MAX_CONNECTOR_NAME`] characters, or holds a control
    /// character.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidConnectorName> {
        let name = name.into();
        let valid = !name.trim().is_empty()
            && name.chars().count() <= MAX_CONNECTOR_NAME
            && !name.chars().any(char::is_control);
        if valid {
            Ok(Self(name))
        } else {
            Err(InvalidConnectorName(name))
        }
    }

    /// The name as Claude Code has it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name without where it comes from, for a list: `mailspring` for
    /// `plugin:hm:mailspring`, `Slack` for `claude.ai Slack`, `GitHub` for
    /// `Codex GitHub`, and the name itself for any other.
    #[must_use]
    pub fn title(&self) -> &str {
        let title = match self.origin() {
            ConnectorOrigin::Plugin(plugin) => self
                .0
                .strip_prefix(PLUGIN_PREFIX)
                .and_then(|rest| rest.strip_prefix(plugin))
                .and_then(|rest| rest.strip_prefix(':')),
            ConnectorOrigin::ClaudeAi => self.0.strip_prefix(CLAUDE_AI_PREFIX),
            ConnectorOrigin::Codex => self.0.strip_prefix(CODEX_APP_PREFIX),
            ConnectorOrigin::Configured => None,
        };
        title.unwrap_or(&self.0)
    }

    /// The [`title`](Self::title) of the Connector called `name`, borrowed
    /// from `name`; `name` itself when it isn't a valid Connector name.
    #[must_use]
    pub fn title_of(name: &str) -> &str {
        Self::new(name).map_or(name, |valid| {
            let start = name.len().saturating_sub(valid.title().len());
            name.get(start..).unwrap_or(name)
        })
    }

    /// Where the server's definition comes from, as far as its name says.
    #[must_use]
    pub fn origin(&self) -> ConnectorOrigin<'_> {
        if let Some(rest) = self.0.strip_prefix(PLUGIN_PREFIX)
            && let Some((plugin, server)) = rest.split_once(':')
            && !plugin.is_empty()
            && !server.is_empty()
        {
            return ConnectorOrigin::Plugin(plugin);
        }
        let named = |prefix| {
            self.0
                .strip_prefix(prefix)
                .is_some_and(|rest: &str| !rest.trim().is_empty())
        };
        if named(CLAUDE_AI_PREFIX) {
            ConnectorOrigin::ClaudeAi
        } else if named(CODEX_APP_PREFIX) {
            ConnectorOrigin::Codex
        } else {
            ConnectorOrigin::Configured
        }
    }
}

impl fmt::Display for ConnectorName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// A name no Connector can have; see [`ConnectorName::new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidConnectorName(pub String);

impl fmt::Display for InvalidConnectorName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "\"{}\" isn't a Connector's name: it needs at least one visible character, at most \
             {MAX_CONNECTOR_NAME} characters and no control characters",
            self.0.escape_debug()
        )
    }
}

impl Error for InvalidConnectorName {}

/// Where a Connector's definition comes from, as its name tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorOrigin<'a> {
    /// A plugin ships it; the plugin's name.
    Plugin(&'a str),
    /// claude.ai provides it for the signed-in account.
    ClaudeAi,
    /// It is an app of the user's Codex account, which only Codex reaches.
    Codex,
    /// The user configured it: in Claude Code's settings, a Project's
    /// `.mcp.json`, or Concierge for Computer use.
    Configured,
}

/// What a Connector is, in the plain words Settings shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConnectorKind {
    /// A server on another host, reached over the network: a URL that
    /// isn't this computer's, or a connector claude.ai provides.
    OnlineService,
    /// A server an app runs on this computer, at a URL on its loopback.
    AppOnThisComputer,
    /// A program Claude Code starts and talks to over its standard input
    /// and output.
    ProgramOnThisComputer,
}

impl ConnectorKind {
    /// Every kind.
    pub const ALL: [Self; 3] = [
        Self::OnlineService,
        Self::AppOnThisComputer,
        Self::ProgramOnThisComputer,
    ];

    /// The kind of a server Claude Code reaches at `url`: an App on this
    /// computer when its host is this computer's loopback, and an Online
    /// service otherwise, a URL that can't be read included.
    #[must_use]
    pub fn of_url(url: &str) -> Self {
        match ConnectorAddress::parse(url) {
            Some(address) if address.is_loopback() => Self::AppOnThisComputer,
            _ => Self::OnlineService,
        }
    }

    /// The word the wire takes: `online_service`, `app_on_this_computer`
    /// or `program_on_this_computer`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::OnlineService => "online_service",
            Self::AppOnThisComputer => "app_on_this_computer",
            Self::ProgramOnThisComputer => "program_on_this_computer",
        }
    }

    /// Whether the Connector runs on this computer with the user's
    /// permissions, so that a Task at any Access level can reach the user's
    /// files through it while it is allowed.
    #[must_use]
    pub const fn runs_here(self) -> bool {
        matches!(self, Self::ProgramOnThisComputer)
    }
}

impl fmt::Display for ConnectorKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::OnlineService => "Online service",
            Self::AppOnThisComputer => "App on this computer",
            Self::ProgramOnThisComputer => "Program on this computer",
        })
    }
}

/// The host and port of a server's URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ConnectorAddress {
    /// The host, lowercase, without the brackets of an IPv6 address.
    pub host: String,
    /// The port: the URL's own, or its scheme's (80 for `http` and `ws`,
    /// 443 for `https` and `wss`).
    pub port: u16,
}

impl ConnectorAddress {
    /// The address `url` names, or `None` when its scheme isn't `http`,
    /// `https`, `ws` or `wss`, or it has no host, a host that isn't one
    /// exact name or IP address (`*.example.com` names many), or a port
    /// that isn't one.
    #[must_use]
    pub fn parse(url: &str) -> Option<Self> {
        let (scheme, rest) = url.split_once("://")?;
        let default_port = match scheme.to_ascii_lowercase().as_str() {
            "http" | "ws" => 80,
            "https" | "wss" => 443,
            _ => return None,
        };
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let authority = authority
            .rsplit_once('@')
            .map_or(authority, |(_, host)| host);
        let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
            let (host, after) = bracketed.split_once(']')?;
            host.parse::<Ipv6Addr>().ok()?;
            (host, after.strip_prefix(':'))
        } else {
            let (host, port) = match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            };
            if !is_exact_host(host) {
                return None;
            }
            (host, port)
        };
        let port = match port {
            Some(port) => port.parse().ok().filter(|port| *port != 0)?,
            None => default_port,
        };
        Some(Self {
            host: host.to_ascii_lowercase(),
            port,
        })
    }

    /// Whether the host is this computer's loopback: `localhost`, a name
    /// under it, `127.0.0.0/8` or `::1`.
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        let host = self.host.trim_end_matches('.');
        host == "localhost"
            || host.ends_with(".localhost")
            || host
                .parse::<Ipv4Addr>()
                .is_ok_and(|address| address.is_loopback())
            || host
                .parse::<Ipv6Addr>()
                .is_ok_and(|address| address.is_loopback())
    }
}

/// The longest host name, without a trailing dot.
const MAX_HOST: usize = 253;

/// The longest label of a host name.
const MAX_LABEL: usize = 63;

/// Whether `host` is one exact host name or IPv4 address: dot-separated
/// labels of ASCII letters, digits, `-` and `_`, none empty and none
/// starting or ending with `-`, with at most one trailing dot. A `*`, a
/// space or a percent-encoded byte names no single host.
fn is_exact_host(host: &str) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host);
    !host.is_empty()
        && host.len() <= MAX_HOST
        && host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= MAX_LABEL
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|character| character.is_ascii_alphanumeric() || "-_".contains(character))
        })
}

/// One change to what a Project, an Automation, a Task or the defaults say
/// about Connectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorChange {
    /// The Connector it is about, or `None` for every Connector not named.
    pub connector: Option<ConnectorName>,
    /// Its setting from now on, or `None` to say nothing about it and
    /// follow the layer below.
    pub setting: Option<ConnectorSetting>,
}

/// What one layer says about Connectors: a setting for some by name, and
/// one for every Connector it doesn't name. Saying nothing about one
/// leaves it to the layer below; see [`ConnectorChoices::effective`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectorChoices {
    named: BTreeMap<ConnectorName, ConnectorSetting>,
    others: Option<ConnectorSetting>,
}

impl ConnectorChoices {
    /// Choices that say nothing, so every Connector follows the layer
    /// below.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            named: BTreeMap::new(),
            others: None,
        }
    }

    /// Choices that allow `names` and turn every other Connector off, the
    /// ones that appear later included: an Automation limited to those.
    #[must_use]
    pub fn only(names: impl IntoIterator<Item = ConnectorName>) -> Self {
        Self {
            named: names
                .into_iter()
                .map(|name| (name, ConnectorSetting::Allowed))
                .collect(),
            others: Some(ConnectorSetting::Off),
        }
    }

    /// Whether these choices say nothing at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.named.is_empty() && self.others.is_none()
    }

    /// The Connectors named, each with its setting, in name order.
    pub fn named(&self) -> impl Iterator<Item = (&ConnectorName, ConnectorSetting)> {
        self.named.iter().map(|(name, setting)| (name, *setting))
    }

    /// The setting for every Connector not named, if these choices give
    /// one.
    #[must_use]
    pub const fn others(&self) -> Option<ConnectorSetting> {
        self.others
    }

    /// The setting these choices give `name` by name.
    #[must_use]
    pub fn get(&self, name: &ConnectorName) -> Option<ConnectorSetting> {
        self.named.get(name).copied()
    }

    /// What these choices say about `name`: its own setting, or the one
    /// for every Connector not named, or nothing. The Ensemblr Connector
    /// takes only its own.
    #[must_use]
    pub fn opinion(&self, name: &ConnectorName) -> Option<ConnectorSetting> {
        if name.as_str() == ENSEMBLR_CONNECTOR {
            self.get(name)
        } else {
            self.get(name).or(self.others)
        }
    }

    /// These choices with `change` made.
    #[must_use]
    pub fn changed(mut self, change: &ConnectorChange) -> Self {
        match (&change.connector, change.setting) {
            (Some(name), Some(setting)) => {
                self.named.insert(name.clone(), setting);
            }
            (Some(name), None) => {
                self.named.remove(name);
            }
            (None, setting) => self.others = setting,
        }
        self
    }

    /// The setting a Task gets for `name` from `layers`, the most specific
    /// first: its own choices, its Automation's when it is a Run, its
    /// Project's, then the defaults. The first layer with an opinion
    /// decides, so an Automation that turns every other Connector off wins
    /// over a Project that allows one. With no opinion anywhere it is
    /// [`DEFAULT_CONNECTOR_SETTING`], or Off for the Ensemblr Connector.
    #[must_use]
    pub fn effective(layers: &[&Self], name: &ConnectorName) -> ConnectorSetting {
        layers
            .iter()
            .find_map(|layer| layer.opinion(name))
            .unwrap_or(if name.as_str() == ENSEMBLR_CONNECTOR {
                ConnectorSetting::Off
            } else {
                DEFAULT_CONNECTOR_SETTING
            })
    }

    /// Whether `after`, put in place of `before` above the layers `below`,
    /// leaves every Connector at least as open as it was: none goes from
    /// Allowed to Ask first or Off, or from Ask first to Off. That holds
    /// for the Connectors any layer names, and for every other one, which
    /// takes the layers' setting for those not named.
    #[must_use]
    pub fn widens(before: &Self, after: &Self, below: &[&Self]) -> bool {
        let named: BTreeSet<&ConnectorName> = before
            .named
            .keys()
            .chain(after.named.keys())
            .chain(below.iter().flat_map(|layer| layer.named.keys()))
            .collect();
        let others = |top: &Self| {
            top.others
                .or_else(|| below.iter().find_map(|layer| layer.others))
                .unwrap_or(DEFAULT_CONNECTOR_SETTING)
        };
        let effective = |top: &Self, name: &ConnectorName| {
            let mut layers = Vec::with_capacity(below.len() + 1);
            layers.push(top);
            layers.extend_from_slice(below);
            Self::effective(&layers, name)
        };
        others(after).is_as_open_as(others(before))
            && named
                .into_iter()
                .all(|name| effective(after, name).is_as_open_as(effective(before, name)))
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ConnectorAddress, ConnectorChange, ConnectorChoices, ConnectorKind, ConnectorName,
        ConnectorOrigin, ConnectorSetting, ENSEMBLR_CONNECTOR, MAX_CONNECTOR_NAME,
    };

    fn name(text: &str) -> ConnectorName {
        ConnectorName::new(text).unwrap()
    }

    fn set(connector: Option<&str>, setting: Option<ConnectorSetting>) -> ConnectorChange {
        ConnectorChange {
            connector: connector.map(name),
            setting,
        }
    }

    #[test]
    fn a_name_needs_something_visible_and_no_control_characters() {
        assert!(ConnectorName::new("plugin:hm:mailspring").is_ok());
        assert!(ConnectorName::new("claude.ai Slack").is_ok());
        for bad in ["", "   ", "a\nb", "tab\there"] {
            assert!(ConnectorName::new(bad).is_err(), "{bad:?}");
        }
        assert!(ConnectorName::new("x".repeat(MAX_CONNECTOR_NAME)).is_ok());
        assert!(ConnectorName::new("x".repeat(MAX_CONNECTOR_NAME + 1)).is_err());
    }

    #[test]
    fn the_title_leaves_out_the_plugin_claude_ai_and_codex() {
        let plugin = name("plugin:hm:mailspring");
        assert_eq!(plugin.title(), "mailspring");
        assert_eq!(plugin.origin(), ConnectorOrigin::Plugin("hm"));
        let claude_ai = name("claude.ai Google Calendar");
        assert_eq!(claude_ai.title(), "Google Calendar");
        assert_eq!(claude_ai.origin(), ConnectorOrigin::ClaudeAi);
        let codex = name("Codex Google Drive");
        assert_eq!(codex.title(), "Google Drive");
        assert_eq!(codex.origin(), ConnectorOrigin::Codex);
        for configured in [
            "linear",
            "plugin:",
            "plugin:x",
            "plugin::y",
            "claude.ai ",
            "Codex",
            "Codex  ",
            "codex GitHub",
        ] {
            let configured = name(configured);
            assert_eq!(configured.title(), configured.as_str());
            assert_eq!(configured.origin(), ConnectorOrigin::Configured);
        }
    }

    #[test]
    fn a_url_on_the_loopback_is_an_app_on_this_computer() {
        for url in [
            "http://127.0.0.1:2587/mcp",
            "http://localhost:3000",
            "http://LOCALHOST/mcp",
            "http://[::1]:8080/mcp",
            "ws://127.0.0.2:9/x",
            "http://mcp.localhost/",
        ] {
            assert_eq!(
                ConnectorKind::of_url(url),
                ConnectorKind::AppOnThisComputer,
                "{url}"
            );
        }
        for url in [
            "https://mcp.linear.app/mcp",
            "https://10.0.0.7/mcp",
            "not a url",
            "file:///tmp/x",
        ] {
            assert_eq!(
                ConnectorKind::of_url(url),
                ConnectorKind::OnlineService,
                "{url}"
            );
        }
        assert!(ConnectorKind::ProgramOnThisComputer.runs_here());
        assert!(!ConnectorKind::AppOnThisComputer.runs_here());
    }

    #[test]
    fn an_address_takes_the_schemes_port_when_the_url_has_none() {
        assert_eq!(
            ConnectorAddress::parse("https://user:secret@mcp.Linear.app/mcp?acct=x"),
            Some(ConnectorAddress {
                host: "mcp.linear.app".to_owned(),
                port: 443
            })
        );
        assert_eq!(
            ConnectorAddress::parse("http://127.0.0.1:2587/mcp"),
            Some(ConnectorAddress {
                host: "127.0.0.1".to_owned(),
                port: 2587
            })
        );
        assert_eq!(
            ConnectorAddress::parse("ws://[::1]:9"),
            Some(ConnectorAddress {
                host: "::1".to_owned(),
                port: 9
            })
        );
        for bad in [
            "https://",
            "http://host:0/",
            "http://host:99999/",
            "ftp://host/",
            "host:80",
        ] {
            assert_eq!(ConnectorAddress::parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_address_names_one_exact_host_or_none() {
        for wide in [
            "https://*.com/mcp",
            "https://*/mcp",
            "https://mcp.*.example.com/",
            "https://exa mple.com/",
            "https://ex%61mple.com/",
            "https://-bad.example.com/",
            "https://a..b/",
            "http://[not-an-address]:80/",
            "http://[::1/",
        ] {
            assert_eq!(ConnectorAddress::parse(wide), None, "{wide}");
            assert_eq!(
                ConnectorKind::of_url(wide),
                ConnectorKind::OnlineService,
                "{wide}"
            );
        }
        assert_eq!(
            ConnectorAddress::parse("https://mcp.example.com./x").map(|address| address.host),
            Some("mcp.example.com.".to_owned())
        );
        assert!(ConnectorAddress::parse("http://10.0.0.7:8080/").is_some());
    }

    #[test]
    fn a_name_on_the_loopback_is_this_computers_and_a_name_like_it_isnt() {
        for loopback in [
            "http://localhost./mcp",
            "http://app.localhost:9/",
            "http://127.255.0.1/",
        ] {
            assert!(
                ConnectorAddress::parse(loopback).is_some_and(|address| address.is_loopback()),
                "{loopback}"
            );
        }
        for elsewhere in [
            "http://localhost.example.com/",
            "http://notlocalhost/",
            "http://128.0.0.1/",
        ] {
            assert!(
                ConnectorAddress::parse(elsewhere).is_some_and(|address| !address.is_loopback()),
                "{elsewhere}"
            );
        }
    }

    #[test]
    fn the_most_specific_layer_with_an_opinion_decides() {
        let linear = name("linear");
        let slack = name("slack");
        let defaults =
            ConnectorChoices::new().changed(&set(Some("slack"), Some(ConnectorSetting::AskFirst)));
        let project =
            ConnectorChoices::new().changed(&set(Some("linear"), Some(ConnectorSetting::Off)));
        let task = ConnectorChoices::new();
        assert_eq!(
            ConnectorChoices::effective(&[&task, &project, &defaults], &linear),
            ConnectorSetting::Off
        );
        assert_eq!(
            ConnectorChoices::effective(&[&task, &project, &defaults], &slack),
            ConnectorSetting::AskFirst
        );
        assert_eq!(
            ConnectorChoices::effective(&[&task, &project, &defaults], &name("figma")),
            ConnectorSetting::Allowed
        );
    }

    #[test]
    fn only_a_layer_that_names_the_ensemblr_connector_decides_it() {
        let ensemblr = name(ENSEMBLR_CONNECTOR);
        let allowed = ConnectorChoices::new().changed(&set(None, Some(ConnectorSetting::Allowed)));
        assert_eq!(
            ConnectorChoices::effective(&[], &ensemblr),
            ConnectorSetting::Off
        );
        assert_eq!(
            ConnectorChoices::effective(&[&allowed], &ensemblr),
            ConnectorSetting::Off
        );
        assert_eq!(allowed.opinion(&ensemblr), None);
        let task = ConnectorChoices::new().changed(&set(
            Some(ENSEMBLR_CONNECTOR),
            Some(ConnectorSetting::AskFirst),
        ));
        assert_eq!(
            ConnectorChoices::effective(&[&task, &allowed], &ensemblr),
            ConnectorSetting::AskFirst
        );
        let project = ConnectorChoices::new().changed(&set(
            Some(ENSEMBLR_CONNECTOR),
            Some(ConnectorSetting::Allowed),
        ));
        let off = ConnectorChoices::new()
            .changed(&set(Some(ENSEMBLR_CONNECTOR), Some(ConnectorSetting::Off)));
        assert_eq!(
            ConnectorChoices::effective(&[&off, &project], &ensemblr),
            ConnectorSetting::Off
        );
        // Turning every other Connector off above a layer that names it
        // doesn't move it.
        let none = ConnectorChoices::new().changed(&set(None, Some(ConnectorSetting::Off)));
        assert_eq!(
            ConnectorChoices::effective(&[&none, &project], &ensemblr),
            ConnectorSetting::Allowed
        );
        assert!(ConnectorChoices::widens(
            &ConnectorChoices::new(),
            &project,
            &[]
        ));
        assert!(!ConnectorChoices::widens(
            &project,
            &ConnectorChoices::new(),
            &[]
        ));
    }

    #[test]
    fn an_automation_limited_to_some_connectors_turns_the_rest_off() {
        let automation = ConnectorChoices::only([name("mailspring"), name("slack")]);
        let project =
            ConnectorChoices::new().changed(&set(Some("linear"), Some(ConnectorSetting::Allowed)));
        let layers = [&automation, &project];
        assert_eq!(
            ConnectorChoices::effective(&layers, &name("mailspring")),
            ConnectorSetting::Allowed
        );
        assert_eq!(
            ConnectorChoices::effective(&layers, &name("linear")),
            ConnectorSetting::Off
        );
        assert_eq!(
            ConnectorChoices::effective(&layers, &name("added later")),
            ConnectorSetting::Off
        );
    }

    #[test]
    fn a_change_without_a_setting_follows_the_layer_below_again() {
        let choices = ConnectorChoices::new()
            .changed(&set(Some("linear"), Some(ConnectorSetting::Off)))
            .changed(&set(None, Some(ConnectorSetting::AskFirst)));
        assert_eq!(choices.get(&name("linear")), Some(ConnectorSetting::Off));
        assert_eq!(
            choices.opinion(&name("x")),
            Some(ConnectorSetting::AskFirst)
        );
        let cleared = choices
            .changed(&set(Some("linear"), None))
            .changed(&set(None, None));
        assert!(cleared.is_empty());
    }

    #[test]
    fn switching_a_connector_on_widens_and_switching_it_off_does_not() {
        let before =
            ConnectorChoices::new().changed(&set(Some("linear"), Some(ConnectorSetting::Off)));
        let on = before
            .clone()
            .changed(&set(Some("linear"), Some(ConnectorSetting::AskFirst)));
        let off = ConnectorChoices::new().changed(&set(Some("slack"), Some(ConnectorSetting::Off)));

        assert!(ConnectorChoices::widens(&before, &on, &[]));
        assert!(!ConnectorChoices::widens(&on, &before, &[]));
        assert!(!ConnectorChoices::widens(&before, &off, &[]));
    }

    #[test]
    fn asking_first_where_a_connector_was_allowed_does_not_widen() {
        let before = ConnectorChoices::new();
        let after = before
            .clone()
            .changed(&set(Some("linear"), Some(ConnectorSetting::AskFirst)));

        assert!(!ConnectorChoices::widens(&before, &after, &[]));
    }

    #[test]
    fn a_task_that_stops_saying_something_follows_the_layers_below() {
        let project =
            ConnectorChoices::new().changed(&set(Some("linear"), Some(ConnectorSetting::Off)));
        let allowed =
            ConnectorChoices::new().changed(&set(Some("linear"), Some(ConnectorSetting::Allowed)));
        let silent = ConnectorChoices::new();

        // The Project turns it off again.
        assert!(!ConnectorChoices::widens(&allowed, &silent, &[&project]));
        // With nothing below, it stays Allowed.
        assert!(ConnectorChoices::widens(&allowed, &silent, &[]));
    }

    #[test]
    fn the_setting_for_every_other_connector_counts_too() {
        let silent = ConnectorChoices::new();
        let others_off = silent
            .clone()
            .changed(&set(None, Some(ConnectorSetting::Off)));
        let defaults_off = ConnectorChoices::new().changed(&set(None, Some(ConnectorSetting::Off)));

        assert!(!ConnectorChoices::widens(&silent, &others_off, &[]));
        assert!(ConnectorChoices::widens(&others_off, &silent, &[]));
        // A Connector the defaults name, and the Task now leaves to them.
        let named_below =
            ConnectorChoices::new().changed(&set(Some("slack"), Some(ConnectorSetting::AskFirst)));
        let others_allowed = silent
            .clone()
            .changed(&set(None, Some(ConnectorSetting::Allowed)));
        assert!(ConnectorChoices::widens(
            &others_allowed,
            &others_allowed,
            &[&named_below]
        ));
        assert!(!ConnectorChoices::widens(
            &others_allowed,
            &silent,
            &[&named_below]
        ));
        assert!(ConnectorChoices::widens(
            &others_off,
            &silent,
            &[&defaults_off]
        ));
    }
}
