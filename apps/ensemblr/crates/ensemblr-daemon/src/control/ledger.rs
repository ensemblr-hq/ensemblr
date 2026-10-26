//! The guardrails' ledger (Builder B; phase 12's §3.7): a local table
//! (ADR 0113, never synced) of what each tree spent and when. Lifetime
//! counts survive a restart; rate-only rows are pruned after a minute.
//! Count-and-insert runs under one lock, the only writer in the process,
//! and answers a reservation the call settles or refunds.

/// The table, as the store's next local migration (the orchestrator
/// numbers it after phase 11's `LOCAL_V8`).
pub(crate) const LOCAL: &str = r"
CREATE TABLE control_ledger (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    key TEXT NOT NULL,
    at INTEGER NOT NULL
) STRICT;
CREATE INDEX control_ledger_by_key ON control_ledger (kind, key, at);
";
