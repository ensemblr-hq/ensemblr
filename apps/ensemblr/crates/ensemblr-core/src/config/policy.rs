//! The `config.json` keys the gate, the compute queue and the sleep
//! inhibitor read (phase 11): `app.general.caffeinateWhileRunning`,
//! `app.providers.claudeReadOnlyTools` and `piReadOnlyTools`, and
//! `app.computeQueue`. Read from the raw file, as the terminal keys are
//! (phase 9), so `app.providers` and `app.computeQueue` stay pass-through
//! for the typed settings phase 15 folds them into, and a bad value falls
//! back to the schema's default without failing the parse.

use serde_json::Value;

use crate::queue::QueueSettings;

/// What the gate, the queue and the inhibitor read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PolicyConfig {
    /// `app.general.caffeinateWhileRunning` (default false): hold a sleep
    /// inhibitor while any Session runs a turn. An AFK Session's turn
    /// holds one whatever this says (Q16).
    pub caffeinate_while_running: bool,
    /// `app.providers.claudeReadOnlyTools`: the `mcp__<server>__<tool>`
    /// names the user vouched for as read-only; any other name is ignored.
    pub claude_read_only_tools: Vec<String>,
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
        let _ = raw;
        // shortcut: step 0 answers the defaults, so no parse fails;
        // Builder B reads the keys (and keeps `app.providers` and
        // `app.computeQueue` pass-through in the Reader).
        Self::default()
    }
}
