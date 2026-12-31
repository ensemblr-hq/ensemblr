//! The `config.json` keys the gate, the compute queue and the sleep
//! inhibitor read (phase 11): `app.general.caffeinateWhileRunning`,
//! `app.providers.claudeReadOnlyTools` and `piReadOnlyTools`, and
//! `app.computeQueue`. Read from the raw file, as the terminal keys are
//! (phase 9), so `app.providers` and `app.computeQueue` stay pass-through
//! for the typed settings phase 15 folds them into, and a bad value falls
//! back to the schema's default without failing the parse.

use serde_json::Value;

use crate::queue::{CONCURRENCY_MAX, NICENESS_MAX, QueueSettings};

/// What the gate, the queue and the inhibitor read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PolicyConfig {
    /// `app.general.caffeinateWhileRunning` (default false): hold a sleep
    /// inhibitor while any Session runs a turn. An AFK Session's turn
    /// holds one whatever this says (Q16).
    pub caffeinate_while_running: bool,
    /// `app.providers.claudeReadOnlyTools`: the `mcp__<server>__<tool>`
    /// names the user vouched for as read-only, and `Skill`; any other name
    /// is ignored.
    pub claude_read_only_tools: Vec<String>,
    /// `app.providers.museReadOnlyTools`: the same list for Muse Code.
    pub muse_read_only_tools: Vec<String>,
    /// `app.providers.piReadOnlyTools`: Pi tools the user vouched for. It
    /// never lifts `bash`, `edit` or `write`, and `powershell`, `mcp` and
    /// `mcpScript` are never trusted.
    pub pi_read_only_tools: Vec<String>,
    /// `app.computeQueue`.
    pub compute_queue: QueueSettings,
}

impl PolicyConfig {
    /// The keys as `raw`, the whole `config.json`, holds them, each falling
    /// back to its default alone.
    #[must_use]
    pub fn from_raw(raw: &Value) -> Self {
        let app = &raw["app"];
        let providers = &app["providers"];
        Self {
            caffeinate_while_running: raw
                .pointer("/app/general/caffeinateWhileRunning")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            // `Skill` too: trusting it lets skills load while classifying (ADR 0170).
            claude_read_only_tools: names(&providers["claudeReadOnlyTools"], vouchable_mcp_tool),
            muse_read_only_tools: names(&providers["museReadOnlyTools"], vouchable_mcp_tool),
            pi_read_only_tools: names(&providers["piReadOnlyTools"], |name| {
                !PI_NEVER_TRUSTED.contains(&name)
            }),
            compute_queue: queue(&app["computeQueue"]),
        }
    }
}

/// Whether a Claude Code or Muse Code trust list may name `name`: an MCP
/// tool, or `Skill`.
fn vouchable_mcp_tool(name: &str) -> bool {
    name.starts_with("mcp__") || name == "Skill"
}

/// Pi tools a trust list never lifts or trusts (the schema's description
/// of `piReadOnlyTools`).
const PI_NEVER_TRUSTED: [&str; 6] = ["bash", "edit", "write", "powershell", "mcp", "mcpScript"];

/// The strings of the array `value`, if it is one, that `keep` keeps.
fn names(value: &Value, keep: impl Fn(&str) -> bool) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|name| keep(name))
        .map(str::to_owned)
        .collect()
}

/// `app.computeQueue`, each key in its range or at its default.
fn queue(value: &Value) -> QueueSettings {
    let default = QueueSettings::default();
    let number = |key: &str, low: u8, high: u8, default: u8| {
        value[key]
            .as_u64()
            .and_then(|number| u8::try_from(number).ok())
            .filter(|number| (low..=high).contains(number))
            .unwrap_or(default)
    };
    QueueSettings {
        enabled: value["enabled"].as_bool().unwrap_or(default.enabled),
        concurrency: number("concurrency", 1, CONCURRENCY_MAX, default.concurrency),
        niceness: number("niceness", 0, NICENESS_MAX, default.niceness),
        extra_patterns: names(&value["extraPatterns"], |pattern| {
            !pattern.trim().is_empty()
        }),
        exempt_patterns: names(&value["exemptPatterns"], |pattern| {
            !pattern.trim().is_empty()
        }),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::PolicyConfig;
    use crate::queue::QueueSettings;

    #[test]
    fn the_keys_are_read_where_the_schema_puts_them() {
        let raw = json!({"app": {
            "general": {"caffeinateWhileRunning": true},
            "providers": {
                "claudeReadOnlyTools": ["mcp__notes__search", "Bash", "Skill", 3],
                "piReadOnlyTools": ["lookup", "bash", "mcpScript", "write"],
            },
            "computeQueue": {
                "enabled": false,
                "concurrency": 4,
                "niceness": 19,
                "extraPatterns": ["make check", ""],
                "exemptPatterns": ["cargo check"],
            },
        }});

        let config = PolicyConfig::from_raw(&raw);

        assert!(config.caffeinate_while_running);
        assert_eq!(
            config.claude_read_only_tools,
            ["mcp__notes__search", "Skill"]
        );
        assert_eq!(config.pi_read_only_tools, ["lookup"]);
        assert_eq!(
            config.compute_queue,
            QueueSettings {
                enabled: false,
                concurrency: 4,
                niceness: 19,
                extra_patterns: vec!["make check".to_owned()],
                exempt_patterns: vec!["cargo check".to_owned()],
            }
        );
    }

    #[test]
    fn a_bad_value_falls_back_to_its_default_alone() {
        let raw = json!({"app": {
            "general": {"caffeinateWhileRunning": "yes"},
            "providers": {"claudeReadOnlyTools": "mcp__x__y"},
            "computeQueue": {"concurrency": 17, "niceness": 4, "enabled": "no"},
        }});

        let config = PolicyConfig::from_raw(&raw);

        assert!(!config.caffeinate_while_running);
        assert_eq!(config.claude_read_only_tools, Vec::<String>::new());
        let queue = config.compute_queue;
        assert_eq!(
            (queue.enabled, queue.concurrency, queue.niceness),
            (true, 1, 4)
        );
        assert_eq!(PolicyConfig::from_raw(&json!([])), PolicyConfig::default());
    }
}
