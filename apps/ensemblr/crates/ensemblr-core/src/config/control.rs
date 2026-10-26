//! `config.json`'s `app.agentControl` (phase 12 Q4): the control layer's
//! guardrails, 0.2's numbers by default (ADR 0111). Agents can't patch the
//! key (`update_app_settings` refuses it). Read from the raw file, as the
//! policy keys are (phase 11), so a bad value falls back to its default
//! without failing the parse; Builder B writes [`ControlConfig::from_raw`].

use serde_json::Value;

/// The guardrails' numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlConfig {
    /// `maxDepth`, 1 or 2 (default 2): the deepest a delegation tree goes.
    pub max_depth: u8,
    /// `spawnsPerTree` (20): spawns a root tree may make in its lifetime.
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
            spawns_per_tree: 20,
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

impl ControlConfig {
    /// `app.agentControl` as `raw`, the whole `config.json`, holds it, each
    /// key in its range or at its default alone. Step 0: the defaults.
    #[must_use]
    pub fn from_raw(raw: &Value) -> Self {
        let _ = raw;
        Self::default()
    }
}
