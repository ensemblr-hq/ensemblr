//! `redactText` (§2.3, row 58) and the redaction every output an agent
//! reads from here passes: the exact values replaced by `[redacted:NAME]`
//! through phase 9's [`Redactor`]. The live control tokens minted in the
//! caller's Workspace always (every one for the Concierge); the
//! Workspace's secret values join them when phase 14 provides them.

use ensemblr_control::Origin;
use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::Redactor;
use serde_json::{Value, json};

use crate::control::launch::TOKEN;
use crate::control::server;
use crate::shared::Shared;

/// `redactText`'s answer: `{text, redacted}`.
pub(super) fn redact_text(shared: &Shared, origin: &Origin, text: &str) -> Value {
    let (text, redacted) = redact(shared, origin.workspace, text);
    json!({"text": text, "redacted": redacted})
}

/// `text` with every live token of `workspace` (of every Workspace for
/// `None`) replaced, and whether anything was.
pub(crate) fn redact(
    shared: &Shared,
    workspace: Option<WorkspaceId>,
    text: &str,
) -> (String, bool) {
    let values: Vec<(String, Vec<u8>)> = server::registry(shared)
        .tokens(workspace)
        .iter()
        .map(|token| (TOKEN.to_owned(), token.hex().into_bytes()))
        .collect();
    let mut redactor = Redactor::with(values);
    if redactor.is_empty() {
        return (text.to_owned(), false);
    }
    let mut out = Vec::with_capacity(text.len());
    redactor.apply(text.as_bytes(), &mut out);
    redactor.flush(&mut out);
    let redacted = String::from_utf8_lossy(&out).into_owned();
    let changed = redacted != text;
    (redacted, changed)
}
