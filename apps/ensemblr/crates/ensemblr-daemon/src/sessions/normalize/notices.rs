//! Harness notices and the Session or turn that deduplicates them.

use std::collections::{HashMap, HashSet};

use ensemblr_core::failure::{ConnectorTrouble, DetailSource, WarningSource};
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_harness::{HarnessWarning, HarnessWarningSource, McpServer};
use serde_json::Value;

use super::{Change, entry, failure::detail};
use crate::integrations::redact_with;

/// Warnings seen this turn and Connectors down in this Harness run.
/// A restarted Harness can report the same Connector down again.
#[derive(Debug, Default)]
pub(super) struct Notices {
    warnings: HashSet<(WarningSource, Option<String>)>,
    compaction_failed: bool,
    connectors: HashMap<String, ConnectorTrouble>,
}

impl Notices {
    /// Ends the turn's deduplication window.
    pub(super) fn finish_turn(&mut self) {
        self.warnings.clear();
        self.compaction_failed = false;
    }

    /// Emits a Compaction failed notice with redacted `text` once per turn.
    pub(super) fn compaction_failed(
        &mut self,
        text: Option<&str>,
        redactor: &Redactor,
        out: &mut Vec<Change>,
    ) {
        if !std::mem::replace(&mut self.compaction_failed, true) {
            out.push(notice(SessionNotice::CompactionFailed, text, redactor));
        }
    }

    /// Emits `warning` with redacted detail once per source and name this turn.
    pub(super) fn warning(
        &mut self,
        warning: &HarnessWarning,
        redactor: &Redactor,
        out: &mut Vec<Change>,
    ) {
        let source = match warning.source {
            HarnessWarningSource::Hook => WarningSource::Hook,
            HarnessWarningSource::Extension => WarningSource::Extension,
            HarnessWarningSource::Config => WarningSource::Config,
            HarnessWarningSource::Harness => WarningSource::Harness,
        };
        if self.warnings.insert((source, warning.name.clone())) {
            let name = warning
                .name
                .as_deref()
                .and_then(|name| detail(redactor, DetailSource::Harness, Some(name), None))
                .map(|detail| detail.text);
            out.push(notice(
                SessionNotice::HarnessWarning { source, name },
                Some(&warning.text),
                redactor,
            ));
        }
    }

    /// Emits a notice when `server` first goes down or its trouble changes.
    pub(super) fn connector(
        &mut self,
        server: &McpServer,
        redactor: &Redactor,
        out: &mut Vec<Change>,
    ) {
        if server.name == crate::control::launch::SERVER {
            return;
        }
        let trouble = match server.status.as_str() {
            "failed" => ConnectorTrouble::Failed,
            "needs-auth" | "needs_auth" => ConnectorTrouble::NeedsSignIn,
            _ => {
                self.connectors.remove(&server.name);
                return;
            }
        };
        if self.connectors.insert(server.name.clone(), trouble) != Some(trouble) {
            let name = redact_with(redactor, &server.name).0;
            out.push(notice(
                SessionNotice::ConnectorDown { name, trouble },
                server.extra.get("error").and_then(Value::as_str),
                redactor,
            ));
        }
    }
}

/// Builds a timeline entry for `notice` and redacts its optional Harness `text`.
fn notice(notice: SessionNotice, text: Option<&str>, redactor: &Redactor) -> Change {
    entry(
        EntryKind::Notice {
            notice,
            detail: detail(redactor, DetailSource::Harness, text, None),
        },
        None,
    )
}
