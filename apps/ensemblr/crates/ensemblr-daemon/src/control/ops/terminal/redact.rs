//! `redactText` (§2.3, row 58) and the redaction every output an agent
//! reads from here passes: the exact values replaced by `[redacted:NAME]`
//! through phase 9's [`Redactor`]. The live control tokens minted in the
//! caller's Workspace always (every one for the Concierge), and phase 14's
//! redaction set: every secret put into one of its processes' environments
//! this run (every Workspace's for the Concierge).

use ensemblr_control::Origin;
use ensemblr_core::WorkspaceId;
use serde_json::{Value, json};

use crate::control::launch::TOKEN;
use crate::control::server;
use crate::integrations::secrets;
use crate::shared::Shared;

/// The control layer's half of the redaction set: its live tokens, which
/// only it can see.
impl Shared {
    /// Phase 12's live control tokens, `ENSEMBLR_CONTROL_TOKEN` and its
    /// value: `workspace`'s, or for `None` every Workspace's and the
    /// Concierge's.
    pub(crate) fn live_tokens(&self, workspace: Option<WorkspaceId>) -> Vec<(String, Vec<u8>)> {
        server::registry(self)
            .tokens(workspace)
            .iter()
            .map(|token| (TOKEN.to_owned(), token.hex().into_bytes()))
            .collect()
    }
}

/// `redactText`'s answer, `{text, redacted}`: `text` with every live token and
/// secret of `origin`'s Workspace (of every Workspace for none) replaced, as
/// `shared` knows them, and whether anything was.
pub(super) fn redact_text(shared: &Shared, origin: &Origin, text: &str) -> Value {
    let (text, redacted) = secrets::redact_text(shared, origin.workspace, text);
    json!({"text": text, "redacted": redacted})
}
