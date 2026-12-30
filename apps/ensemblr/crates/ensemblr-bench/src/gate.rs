//! The gate's budget (phase 11, ADR 0108: p99 under 1 ms): every tool call
//! of every Harness asks `ensemblr_policy::gate`, synchronously, from the
//! daemon's in-memory snapshot. This times the gate itself over the mix
//! of calls the 50 fake sessions make, in each of the modes, in this
//! process; the daemon adds a lock and an `Arc` clone around it.
//!
//! shortcut: the gate alone, not dequeue to answer in the daemon; a
//! `DaemonMetrics` histogram (the lead's field) would measure the whole
//! answer once it exists.

use std::path::Path;
use std::sync::LazyLock;
use std::time::Instant;

use ensemblr_core::HarnessId;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::queue::QueueSettings;
use ensemblr_policy::{Call, Moment, Role, Spelling, gate};
use serde_json::{Value, json};

use crate::stats::percentile;
use crate::{Budget, Measure};

/// How many calls are timed.
const CALLS: usize = 20_000;

/// The gate's p99 over [`CALLS`] calls.
pub(crate) fn measure() -> Measure {
    let calls: [(&str, Value); 6] = [
        ("Read", json!({"file_path": "src/lib.rs"})),
        (
            "Bash",
            json!({"command": "git log --oneline -20 | head -5"}),
        ),
        ("Bash", json!({"command": "cargo test --workspace"})),
        (
            "Edit",
            json!({"file_path": "src/lib.rs", "old_string": "a", "new_string": "b"}),
        ),
        ("Grep", json!({"pattern": "fn main", "path": "."})),
        ("mcp__notes__search", json!({"query": "receipts"})),
    ];
    let moments = [
        moment(false, false, PermissionMode::WorkspaceTrusted),
        moment(true, false, PermissionMode::WorkspaceTrusted),
        moment(false, true, PermissionMode::ApprovalRequired),
        moment(false, false, PermissionMode::ReadOnly),
    ];
    let mut nanos: Vec<u64> = Vec::with_capacity(CALLS);
    let pairs = moments
        .iter()
        .flat_map(|moment| calls.iter().map(move |call| (moment, call)))
        .cycle()
        .take(CALLS);
    for (moment, (tool, input)) in pairs {
        let asked = Call {
            tool,
            input,
            sub_agent: false,
        };
        let started = Instant::now();
        let verdict = gate(moment, &asked);
        let elapsed = started.elapsed();
        std::hint::black_box(verdict);
        nanos.push(u64::try_from(elapsed.as_nanos()).unwrap_or(u64::MAX));
    }
    nanos.sort_unstable();
    let p99 = percentile(&nanos, 990).unwrap_or(u64::MAX);
    Measure::new(Budget::GateP99, crate::stats::float(p99) / 1e6)
}

/// The compute queue as a Machine has it unless its user says otherwise.
static QUEUE: LazyLock<QueueSettings> = LazyLock::new(QueueSettings::default);

/// A root Claude Code Session's moment with Plan Mode `plan`, AFK `afk` and
/// the Permission mode `mode`.
fn moment(plan: bool, afk: bool, mode: PermissionMode) -> Moment<'static> {
    Moment {
        stopped: false,
        plan,
        afk,
        mode,
        role: Role::Root,
        harness: HarnessId::ClaudeCode,
        spelling: Spelling::of(HarnessId::ClaudeCode),
        trusted: &[],
        queue: &QUEUE,
        linked: &[],
        worktree: Path::new("/work"),
        root: None,
        memory_folders: &[],
        connectors: &[],
        annotated: &[],
    }
}

#[cfg(test)]
mod tests {
    use super::measure;

    #[test]
    fn the_gate_is_timed_in_milliseconds() {
        let measured = measure();

        assert_eq!(measured.unit, "ms");
        assert!(measured.value >= 0.0 && measured.value.is_finite());
    }
}
