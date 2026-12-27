//! Phase 11's helpers for the modes, plans and AFK tests (Builder B): a
//! daemon on the fake with more scripts, Sessions opened with modes, and
//! what their timelines say.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::path::Path;
use std::sync::Arc;

use ensemblr_client::{NewSession, SessionSummary};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::RefuseReason;
use ensemblr_core::timeline::{EntryKind, SessionNotice, TimelineEntry};
use ensemblr_fake_harness::{FakeConfig, Script};

use crate::support::sessions::{World, fake};

/// Plan Mode on.
pub(crate) const PLANNING: SessionModes = SessionModes {
    plan: true,
    afk: false,
};

/// AFK on.
pub(crate) const AWAY: SessionModes = SessionModes {
    plan: false,
    afk: true,
};

/// The plan the `submit` scripts submit, and its revision.
pub(crate) const PLAN: &str = "# Sort the receipts\n\n1. Read them.";
pub(crate) const REVISED: &str = "# Sort the receipts\n\n1. Read them.\n2. Group them by month.";

/// The fake at `rate`, with the support module's scripts, the bench's, and
/// `scripts` (name, JSON Lines).
pub(crate) fn fake_with(rate: f64, scripts: &[(&str, String)]) -> FakeConfig {
    let base = fake(rate);
    let mut all = (*base.scripts).clone();
    for (name, text) in scripts {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
        all.insert((*name).to_owned(), script);
    }
    FakeConfig {
        scripts: Arc::new(all),
        ..base
    }
}

/// A tool step: `name` called with `input` (JSON), answering `result`.
pub(crate) fn tool(name: &str, input: &serde_json::Value) -> String {
    serde_json::json!({"step": "tool", "name": name, "input": input, "result": "ok"}).to_string()
}

/// A script that writes `path` through the file tool, asking first.
pub(crate) fn writes(path: impl serde::Serialize) -> Script {
    let step = serde_json::json!({
        "step": "tool",
        "name": "Write",
        "input": { "file_path": path, "content": "x" },
        "result": "ok",
        "permission": { "wait_ms": 30_000_000, "on_timeout": "deny" },
    });
    Script::parse(Path::new("write.jsonl"), &step.to_string()).unwrap()
}

/// A text step.
pub(crate) fn text(literal: &str) -> String {
    serde_json::json!({"step": "text", "literal": literal}).to_string()
}

/// A step that submits `plan` through Claude Code's `ExitPlanMode`.
pub(crate) fn submit(plan: &str) -> String {
    tool("ExitPlanMode", &serde_json::json!({ "plan": plan }))
}

/// Opens a Session on `fake/<script>` with `modes`, sent `prompt`.
pub(crate) async fn open(
    world: &World,
    script: &str,
    prompt: &str,
    modes: SessionModes,
) -> SessionSummary {
    world
        .client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace: world.workspace,
            model: Some(format!("fake/{script}")),
            thinking: None,
            prompt: Some(Message::text(prompt)),
            modes: Some(modes),
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap()
}

/// The calls `entries` record refused: their tool and why.
pub(crate) fn refused(entries: &[TimelineEntry]) -> Vec<(&str, RefuseReason)> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::ToolRefused { tool, reason, .. } => Some((tool.as_str(), *reason)),
            _ => None,
        })
        .collect()
}

/// The notices among `entries`.
pub(crate) fn notices(entries: &[TimelineEntry]) -> Vec<SessionNotice> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Notice { notice, .. } => Some(notice.clone()),
            _ => None,
        })
        .collect()
}

/// Whether a tool call among `entries` ran and succeeded.
pub(crate) fn ran(entries: &[TimelineEntry]) -> bool {
    entries.iter().any(|entry| {
        matches!(
            entry.kind,
            EntryKind::ToolResult {
                is_error: false,
                ..
            }
        )
    })
}
