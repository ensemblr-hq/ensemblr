//! Request failure mapping and the bounded text that accompanies it.

use ensemblr_core::WorkspaceId;
use ensemblr_core::failure::{DETAIL_MAX, DetailSource, FailureDetail};
use ensemblr_core::timeline::EntryKind;
use ensemblr_harness::{AssistantMessage, CompactionPhase, Event, SessionError};
use ensemblr_protocol::{Failure, SessionSetting};

use super::Publisher;
use crate::shared::Shared;

/// Keeps `text` from `source` and its HTTP `status`, capped and redacted
/// against the values the daemon handed out in `workspace`.
pub(in crate::sessions) fn failure_detail(
    shared: &Shared,
    workspace: WorkspaceId,
    source: DetailSource,
    text: &str,
    status: Option<u16>,
) -> Option<FailureDetail> {
    let redact = crate::integrations::workspace_redactor(shared, workspace);
    let (text, _) = crate::integrations::redact_with(&redact, text);
    let start = if source == DetailSource::Stderr {
        text.ceil_char_boundary(text.len().saturating_sub(DETAIL_MAX))
    } else {
        0
    };
    let mut detail = FailureDetail::new(source, text.get(start..).unwrap_or_default(), status)?;
    detail.cut |= start > 0;
    refresh_detail(&redact, detail)
}

/// Applies the current `redact` to detail text, including any secret
/// exposed only after stripping terminal controls. Keeps its prior cut flag.
fn refresh_detail(
    redact: &ensemblr_core::terminal::Redactor,
    detail: FailureDetail,
) -> Option<FailureDetail> {
    let (text, changed) = crate::integrations::redact_with(redact, &detail.text);
    if !changed {
        return Some(detail);
    }
    let mut updated = FailureDetail::new(detail.source, &text, detail.http_status)?;
    updated.cut |= detail.cut;
    Some(updated)
}

impl Publisher {
    /// Refreshes known Workspace secrets before an `event` can record or
    /// log failure text, avoiding a redactor rebuild for plain deltas.
    pub(super) fn refresh_failure_redactor(&mut self, event: &Event) {
        if matches!(
            event,
            Event::Failure(_)
                | Event::Warning(_)
                | Event::Init(_)
                | Event::Result(_)
                | Event::Compaction(CompactionPhase::Failed { .. })
                | Event::Assistant(AssistantMessage { error: Some(_), .. })
        ) {
            self.normalizer
                .set_redactor(crate::integrations::workspace_redactor(
                    &self.shared,
                    self.workspace,
                ));
        }
    }

    /// Redacts `kind`'s optional detail again at the timeline boundary,
    /// since the Workspace's known values can change between Harness events.
    pub(super) fn redact_entry_detail(&self, mut kind: EntryKind) -> EntryKind {
        if let EntryKind::Failure { detail, .. } | EntryKind::Notice { detail, .. } = &mut kind
            && let Some(text) = detail.take()
        {
            let redact = crate::integrations::workspace_redactor(&self.shared, self.workspace);
            *detail = refresh_detail(&redact, text);
        }
        kind
    }

    /// Keeps the Harness's `text` and HTTP `status` from `source` as a detail.
    pub(super) fn failure_detail(
        &self,
        source: DetailSource,
        text: &str,
        status: Option<u16>,
    ) -> Option<FailureDetail> {
        failure_detail(&self.shared, self.workspace, source, text, status)
    }

    /// Maps the Harness's answer to changing `setting`, keeping refusals as
    /// a distinct failure with the supplied reason.
    pub(super) fn changed(
        &self,
        setting: SessionSetting,
        result: Result<(), SessionError>,
    ) -> Result<(), Failure> {
        result.map_err(|error| match error {
            SessionError::Refused(_) | SessionError::InvalidModel(_) => {
                let text = match &error {
                    SessionError::Refused(text) => text.clone(),
                    _ => error.to_string(),
                };
                tracing::warn!(session = %self.id, ?setting, %error, "a Harness refused a change");
                Failure::ChangeRefused {
                    harness: self.harness,
                    setting,
                    detail: self.failure_detail(DetailSource::Harness, &text, None),
                }
            }
            error => self.request_failed(&error),
        })
    }

    /// Maps an error answering a live request, with timeouts and process
    /// exit kept separate from a refusal.
    pub(in crate::sessions) fn request_failed(&self, error: &SessionError) -> Failure {
        match error {
            SessionError::Timeout(_) => Failure::HarnessTimedOut {
                harness: self.harness,
            },
            SessionError::Exited => Failure::SessionNotRunning { session: self.id },
            SessionError::Refused(_) => Failure::Refused,
            _ => Failure::Internal,
        }
    }
}
