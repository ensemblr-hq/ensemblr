//! `config.json`'s `app.agentControl` (phase 12 Q4): the control layer's
//! guardrails, 0.2's numbers by default (ADR 0111). Agents can't patch the
//! key (`update_app_settings` refuses it). Read from the raw file, as the
//! policy keys are (phase 11), so a bad value falls back to its default
//! without failing the parse; the Reader notes it ([`read`]).

use serde_json::Value;

use crate::diagnostics::{DiagnosticCode, Notes, ValueKind, child};

/// The guardrails' numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlConfig {
    /// `maxDepth`, 1 or 2 (default 2): the deepest a delegation tree goes.
    pub max_depth: u8,
    /// `spawnsPerTree`: spawns a root tree may make in its lifetime. No cap
    /// unless config.json sets one (ADR 0157; Ensemblr 0.2's default was
    /// 20): `spawnsPerMinute` and the depth bound a runaway tree.
    pub spawns_per_tree: u32,
    /// `spawnsPerMinute` (10).
    pub spawns_per_minute: u32,
    /// `terminalsOpen` (8): terminals a root tree may hold open at once.
    pub terminals_open: u32,
    /// `terminalStartsPerMinute` (10).
    pub terminal_starts_per_minute: u32,
    /// `queuedJobs` (6): unfinished compute-queue jobs per root tree.
    pub queued_jobs: u32,
    /// `enqueuesPerMinute` (20).
    pub enqueues_per_minute: u32,
    /// `conciergeMessagesPerSession` (10).
    pub concierge_messages_per_session: u32,
    /// `conciergeMessagesPerMinute` (3).
    pub concierge_messages_per_minute: u32,
    /// `waitTimeoutMs` (300 000): the longest a wait may ask for.
    pub wait_timeout_ms: u64,
    /// `dispatchTimeoutMs` (120 000): a non-blocking op's deadline.
    pub dispatch_timeout_ms: u64,
}

impl Default for ControlConfig {
    fn default() -> Self {
        Self {
            max_depth: crate::control::MAX_DEPTH,
            spawns_per_tree: u32::MAX,
            spawns_per_minute: 10,
            terminals_open: 8,
            terminal_starts_per_minute: 10,
            queued_jobs: 6,
            enqueues_per_minute: 20,
            concierge_messages_per_session: 10,
            concierge_messages_per_minute: 3,
            wait_timeout_ms: 300_000,
            dispatch_timeout_ms: 120_000,
        }
    }
}

/// Each key and the range it takes (the schema's `minimum` and `maximum`).
/// `maxDepth` alone is clamped into its range rather than dropped.
pub const KEYS: [(&str, u64, u64); 11] = [
    ("maxDepth", 1, 2),
    ("spawnsPerTree", 1, 200),
    ("spawnsPerMinute", 1, 60),
    ("terminalsOpen", 1, 32),
    ("terminalStartsPerMinute", 1, 60),
    ("queuedJobs", 1, 32),
    ("enqueuesPerMinute", 1, 120),
    ("conciergeMessagesPerSession", 1, 100),
    ("conciergeMessagesPerMinute", 1, 30),
    ("waitTimeoutMs", 1_000, 1_800_000),
    ("dispatchTimeoutMs", 1_000, 600_000),
];

/// The range `key` takes; every key is in [`KEYS`].
fn range(key: &str) -> (u64, u64) {
    KEYS.iter()
        .find(|(known, ..)| *known == key)
        .map_or((0, u64::MAX), |&(_, low, high)| (low, high))
}

impl ControlConfig {
    /// `app.agentControl` as `raw`, the whole `config.json`, holds it, each
    /// key in its range or at its default alone; `maxDepth` clamped to 1–2.
    #[must_use]
    pub fn from_raw(raw: &Value) -> Self {
        let section = raw.pointer("/app/agentControl");
        let default = Self::default();
        let number = |key: &str, default: u64| {
            let (low, high) = range(key);
            section
                .and_then(|section| section.get(key))
                .and_then(Value::as_u64)
                .filter(|number| (low..=high).contains(number))
                .unwrap_or(default)
        };
        let count = |key: &str, default: u32| {
            u32::try_from(number(key, u64::from(default))).unwrap_or(default)
        };
        let max_depth = section
            .and_then(|section| section.get("maxDepth"))
            .and_then(Value::as_u64)
            .map(|depth| depth.clamp(1, u64::from(crate::control::MAX_DEPTH)))
            .and_then(|depth| u8::try_from(depth).ok())
            .unwrap_or(default.max_depth);
        Self {
            max_depth,
            spawns_per_tree: count("spawnsPerTree", default.spawns_per_tree),
            spawns_per_minute: count("spawnsPerMinute", default.spawns_per_minute),
            terminals_open: count("terminalsOpen", default.terminals_open),
            terminal_starts_per_minute: count(
                "terminalStartsPerMinute",
                default.terminal_starts_per_minute,
            ),
            queued_jobs: count("queuedJobs", default.queued_jobs),
            enqueues_per_minute: count("enqueuesPerMinute", default.enqueues_per_minute),
            concierge_messages_per_session: count(
                "conciergeMessagesPerSession",
                default.concierge_messages_per_session,
            ),
            concierge_messages_per_minute: count(
                "conciergeMessagesPerMinute",
                default.concierge_messages_per_minute,
            ),
            wait_timeout_ms: number("waitTimeoutMs", default.wait_timeout_ms),
            dispatch_timeout_ms: number("dispatchTimeoutMs", default.dispatch_timeout_ms),
        }
    }
}

/// Notes what `app.agentControl`, at `path`, holds that [`ControlConfig::
/// from_raw`] drops or clamps: a key the section doesn't take, a value that
/// isn't a whole number, one out of its range.
pub(crate) fn read(notes: &mut Notes, path: &str, value: &Value) {
    let Some(section) = value.as_object() else {
        notes.wrong_type(path, ValueKind::Table);
        return;
    };
    for (key, value) in section {
        let path = child(path, key);
        let Some(&(_, low, high)) = KEYS.iter().find(|(known, ..)| known == key) else {
            notes.unknown(&path);
            continue;
        };
        match value.as_u64() {
            Some(number) if (low..=high).contains(&number) => {}
            Some(_) => notes.warn(
                &path,
                DiagnosticCode::OutOfRange {
                    min: low.into(),
                    max: high.into(),
                },
            ),
            None if value.is_number() => notes.warn(
                &path,
                DiagnosticCode::OutOfRange {
                    min: low.into(),
                    max: high.into(),
                },
            ),
            None => notes.wrong_type(&path, ValueKind::Number),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::ControlConfig;
    use crate::config::parse;
    use crate::diagnostics::DiagnosticCode;

    #[test]
    fn every_key_is_read_where_the_schema_puts_it() {
        let raw = json!({"app": {"agentControl": {
            "maxDepth": 1,
            "spawnsPerTree": 40,
            "spawnsPerMinute": 5,
            "terminalsOpen": 4,
            "terminalStartsPerMinute": 6,
            "queuedJobs": 3,
            "enqueuesPerMinute": 9,
            "conciergeMessagesPerSession": 12,
            "conciergeMessagesPerMinute": 2,
            "waitTimeoutMs": 60_000,
            "dispatchTimeoutMs": 30_000,
        }}});

        assert_eq!(
            ControlConfig::from_raw(&raw),
            ControlConfig {
                max_depth: 1,
                spawns_per_tree: 40,
                spawns_per_minute: 5,
                terminals_open: 4,
                terminal_starts_per_minute: 6,
                queued_jobs: 3,
                enqueues_per_minute: 9,
                concierge_messages_per_session: 12,
                concierge_messages_per_minute: 2,
                wait_timeout_ms: 60_000,
                dispatch_timeout_ms: 30_000,
            }
        );
        assert_eq!(
            ControlConfig::from_raw(&json!({})),
            ControlConfig::default()
        );
    }

    #[test]
    fn a_value_out_of_its_range_falls_back_alone_and_the_depth_is_clamped() {
        let raw = json!({"app": {"agentControl": {
            "maxDepth": 7,
            "spawnsPerTree": 0,
            "spawnsPerMinute": "ten",
            "terminalsOpen": -1,
            "queuedJobs": 2.5,
            "waitTimeoutMs": 99_000_000,
            "enqueuesPerMinute": 11,
        }}});

        let config = ControlConfig::from_raw(&raw);

        let default = ControlConfig::default();
        assert_eq!(config.max_depth, 2);
        assert_eq!(config.spawns_per_tree, default.spawns_per_tree);
        assert_eq!(config.spawns_per_minute, default.spawns_per_minute);
        assert_eq!(config.terminals_open, default.terminals_open);
        assert_eq!(config.queued_jobs, default.queued_jobs);
        assert_eq!(config.wait_timeout_ms, default.wait_timeout_ms);
        assert_eq!(config.enqueues_per_minute, 11);
        let zero = json!({"app": {"agentControl": {"maxDepth": 0}}});
        assert_eq!(ControlConfig::from_raw(&zero).max_depth, 1);
    }

    #[test]
    fn the_reader_knows_the_section_and_notes_what_it_drops() {
        let text = r#"{ "app": { "agentControl": {
            "maxDepth": 2, "queuedJobs": 99, "spawnsPerMinute": "x", "glow": 1
        } } }"#;
        let loaded = parse(text).unwrap();
        let code_at = |key: &str| {
            let path = format!("$.app.agentControl.{key}");
            loaded
                .diagnostics
                .iter()
                .find(|diagnostic| diagnostic.path == path)
                .map(|diagnostic| diagnostic.code.clone())
        };

        assert_eq!(loaded.diagnostics.len(), 3, "{:?}", loaded.diagnostics);
        assert_eq!(code_at("glow"), Some(DiagnosticCode::UnknownKey));
        assert_eq!(
            code_at("queuedJobs"),
            Some(DiagnosticCode::OutOfRange {
                min: 1.into(),
                max: 32.into()
            })
        );
        assert!(matches!(
            code_at("spawnsPerMinute"),
            Some(DiagnosticCode::WrongType { .. })
        ));
        assert_eq!(code_at("maxDepth"), None);
        assert_eq!(loaded.config.control.queued_jobs, 6);
    }
}
