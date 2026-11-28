//! Harness notices and the Session or turn that deduplicates them.

use std::collections::HashSet;

use ensemblr_core::failure::{ConnectorTrouble, DetailSource, WarningSource};
use ensemblr_core::terminal::Redactor;
use ensemblr_core::timeline::{EntryKind, SessionNotice};
use ensemblr_harness::{HarnessWarning, HarnessWarningSource, McpServer};
use serde_json::Value;

use super::{Change, entry, failure::detail};
use crate::integrations::redact_with;

/// Warnings seen this turn, and whether the Session said its Connectors
/// are down, in this Harness run or an earlier one.
#[derive(Debug, Default)]
pub(super) struct Notices {
    warnings: HashSet<(WarningSource, Option<String>)>,
    compaction_failed: bool,
    connectors_said: bool,
}

impl Notices {
    /// The notices of a Session whose timeline `said` its Connectors are
    /// down already, in an earlier Harness run.
    pub(super) fn new(said: bool) -> Self {
        Self {
            connectors_said: said,
            ..Self::default()
        }
    }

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

    /// Emits a notice for each of `servers`, one Init's Connectors, that is
    /// down, the first time the Session has any down: it says so once, and
    /// the Connectors panel shows each one's status from then on.
    pub(super) fn connectors(
        &mut self,
        servers: &[McpServer],
        redactor: &Redactor,
        out: &mut Vec<Change>,
    ) {
        if self.connectors_said {
            return;
        }
        let before = out.len();
        let connectors = servers
            .iter()
            .filter(|server| server.name != crate::control::launch::SERVER);
        for server in connectors {
            let trouble = match server.status.as_str() {
                "failed" => ConnectorTrouble::Failed,
                "needs-auth" | "needs_auth" => ConnectorTrouble::NeedsSignIn,
                _ => continue,
            };
            let name = redact_with(redactor, &server.name).0;
            out.push(notice(
                SessionNotice::ConnectorDown { name, trouble },
                server.extra.get("error").and_then(Value::as_str),
                redactor,
            ));
        }
        self.connectors_said = out.len() > before;
    }
}

/// Whether `kind` is a notice of a problem that didn't stop the turn:
/// Compaction failed, a Connector down, a Harness warning, a checkpoint
/// that wasn't recorded. A sub-agent's Session, a Manager's or a Leaf's,
/// records none of them: the user follows the Session at the root.
pub(crate) const fn quiet_below_root(kind: &EntryKind) -> bool {
    matches!(
        kind,
        EntryKind::Notice {
            notice: SessionNotice::CompactionFailed
                | SessionNotice::ConnectorDown { .. }
                | SessionNotice::HarnessWarning { .. }
                | SessionNotice::CheckpointFailed { .. },
            ..
        }
    )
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
