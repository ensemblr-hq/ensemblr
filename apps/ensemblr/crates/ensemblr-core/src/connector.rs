//! A Session's Connectors (ADR 0145): the MCP servers its Harness loads,
//! each with one setting for the Session, Allowed, Ask first or Off. The
//! gate enforces Off and Ask first on the server's tools; the Harness's own
//! settings are never narrowed (ADR 0104).

use std::collections::BTreeMap;

pub use ensemblr_base::ConnectorSetting;
use serde::{Deserialize, Serialize};

/// What reaches a Connector, from how its Harness starts it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorKind {
    /// A program the Harness starts.
    #[default]
    ProgramOnThisComputer,
    /// A server an app runs on this computer, reached on its loopback.
    AppOnThisComputer,
    /// A server on another host.
    OnlineService,
}

/// Where a Connector's definition comes from, which the panel groups by.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorSource {
    /// The repository's `.mcp.json`.
    Project,
    /// The user's Claude Code settings for this repository only.
    Local,
    /// The user's own Claude Code settings.
    User,
    /// A Claude Code plugin.
    Plugin,
    /// claude.ai.
    ClaudeAi,
    /// A managed or enterprise policy.
    Managed,
    /// The user's Codex settings.
    Codex,
    /// Anywhere else, or the Harness didn't say.
    #[default]
    Other,
}

/// Whether a Connector answered when its Harness started it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorStatus {
    /// It connected.
    Connected,
    /// It didn't start or didn't answer.
    Failed,
    /// It needs the user to sign in.
    NeedsAuth,
    /// It is still starting.
    Pending,
    /// The user turned it off in the Harness's own settings.
    Disabled,
    /// Not known: read from the settings, before the Session started.
    #[default]
    Unknown,
}

/// Why a Connector's setting can't change in this Session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorLock {
    /// Its Harness runs some MCP tools without asking Ensemblr (Codex), so
    /// the gate couldn't hold Ask first or Off.
    HarnessSkipsGate,
}

/// The settings the user gave a Session's Connectors, by server name. A
/// server it doesn't name is Allowed.
pub type ConnectorChoices = BTreeMap<String, ConnectorSetting>;

/// A Connector the gate holds back: the prefix its tools carry
/// (`mcp__github__`), its name and its setting. Allowed ones aren't kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorRule {
    /// The server's name, as its Harness has it.
    pub server: String,
    /// What its tools' names start with.
    pub prefix: String,
    /// Ask first or Off.
    pub setting: ConnectorSetting,
}

/// The rule for `tool`, a call's name, among `rules`: the longest prefix
/// wins, so `mcp__a_b__` beats `mcp__a__`.
#[must_use]
pub fn rule_for<'a>(rules: &'a [ConnectorRule], tool: &str) -> Option<&'a ConnectorRule> {
    rules
        .iter()
        .filter(|rule| !rule.prefix.is_empty() && tool.starts_with(&rule.prefix))
        .max_by_key(|rule| rule.prefix.len())
}

/// `setting` as the store and the wire spell it: `allowed`, `ask`, `off`.
pub mod setting_word {
    use serde::de::Error as _;
    use serde::{Deserialize as _, Deserializer, Serializer};

    use super::ConnectorSetting;

    /// Writes the word.
    ///
    /// # Errors
    ///
    /// The serializer's.
    pub fn serialize<S: Serializer>(setting: &ConnectorSetting, out: S) -> Result<S::Ok, S::Error> {
        out.serialize_str(setting.word())
    }

    /// Reads the word.
    ///
    /// # Errors
    ///
    /// A word that isn't a setting.
    pub fn deserialize<'de, D: Deserializer<'de>>(input: D) -> Result<ConnectorSetting, D::Error> {
        let word = String::deserialize(input)?;
        ConnectorSetting::from_word(&word)
            .ok_or_else(|| D::Error::custom(format!("not a Connector setting: {word}")))
    }
}

#[cfg(test)]
mod tests {
    use super::{ConnectorRule, ConnectorSetting, rule_for};

    fn rule(prefix: &str, setting: ConnectorSetting) -> ConnectorRule {
        ConnectorRule {
            server: prefix.to_owned(),
            prefix: prefix.to_owned(),
            setting,
        }
    }

    #[test]
    fn the_longest_prefix_names_the_tools_connector() {
        let rules = [
            rule("mcp__a__", ConnectorSetting::Off),
            rule("mcp__a__b__", ConnectorSetting::AskFirst),
        ];
        assert_eq!(
            rule_for(&rules, "mcp__a__b__run").map(|rule| rule.setting),
            Some(ConnectorSetting::AskFirst)
        );
        assert_eq!(
            rule_for(&rules, "mcp__a__run").map(|rule| rule.setting),
            Some(ConnectorSetting::Off)
        );
        assert!(rule_for(&rules, "mcp__ab__run").is_none());
        assert!(rule_for(&rules, "Bash").is_none());
    }
}
