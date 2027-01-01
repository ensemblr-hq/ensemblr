//! Pi's retry, compaction and failure records.

use ensemblr_harness::{
    CompactionPhase, Event, FailureKind, HarnessFailure, HarnessWarning, HarnessWarningSource,
    LimitKind, Retry,
};
use serde_json::Value;

use super::{Output, Run, Translator, build, text};

impl Translator {
    /// Emits retry progress from Pi's record and discards the failed attempt it supersedes.
    pub(super) fn retry_started(&mut self, record: &Value, out: &mut Vec<Output>) {
        self.run.failure = None;
        let count = |key| u32::try_from(record.get(key)?.as_u64()?).ok();
        out.push(Output::Event(Event::Retry(Retry {
            attempt: count("attempt"),
            max_attempts: count("maxAttempts"),
            delay_ms: record.get("delayMs").and_then(Value::as_u64),
            text: detail(record, "errorMessage"),
            http_status: None,
        })));
    }

    /// Holds Pi's final retry error for settlement. The preceding assistant error
    /// can supply the detail if Pi omitted it from the retry record.
    pub(super) fn retry_ended(&mut self, record: &Value) {
        if record.get("success").and_then(Value::as_bool) != Some(false) || self.run.was_cancelled()
        {
            return;
        }
        let last = self.run.failure.take();
        let error = detail(record, "finalError").or_else(|| last.and_then(|failure| failure.text));
        let kind = provider_kind(
            error.as_deref().unwrap_or_default(),
            FailureKind::ProviderUnavailable,
        );
        self.run.failure = Some(failure(kind, error));
    }

    /// Emits compaction progress and remembers an overflow for this turn.
    pub(super) fn compaction_started(&mut self, record: &Value, out: &mut Vec<Output>) {
        self.run.overflow |= text(record.get("reason")) == "overflow";
        out.push(Output::Event(Event::Compaction(CompactionPhase::Started)));
    }

    /// Emits the outcome of Pi's compaction, keeping the token counts on success.
    pub(super) fn compaction_ended(&mut self, record: &Value, out: &mut Vec<Output>) {
        self.run.overflow |= text(record.get("reason")) == "overflow";
        let event = if record.get("aborted").and_then(Value::as_bool) == Some(true) {
            Event::Compaction(CompactionPhase::Cancelled)
        } else if let Some(error) = detail(record, "errorMessage") {
            Event::Compaction(CompactionPhase::Failed { text: Some(error) })
        } else if let Some(result) = record.get("result").and_then(Value::as_object) {
            let tokens = |field: &str| result.get(field).and_then(Value::as_u64);
            build::compact_boundary(tokens("tokensBefore"), tokens("estimatedTokensAfter"))
        } else {
            return;
        };
        out.push(Output::Event(event));
    }

    /// Appends the final failure to `out` from Pi's `terminal` candidate and
    /// the `aborted` and `overflow` flags. Returns the error text for legacy
    /// result consumers. Ensemblr-requested aborts are classified by the daemon.
    pub(super) fn finish_failure(
        &self,
        terminal: Option<HarnessFailure>,
        aborted: bool,
        overflow: bool,
        out: &mut Vec<Output>,
    ) -> Option<String> {
        if aborted {
            if !self.interrupting {
                let detail = terminal.and_then(|failure| failure.text);
                self.emit_failure(
                    failure(FailureKind::Cancelled { by_hook: false }, detail),
                    out,
                );
            }
            return None;
        }
        let terminal = terminal?;
        let terminal = if overflow
            && matches!(
                terminal.kind,
                FailureKind::Other | FailureKind::InvalidRequest | FailureKind::ProviderUnavailable
            ) {
            HarnessFailure {
                kind: FailureKind::ContextFull,
                ..terminal
            }
        } else {
            terminal
        };
        let error = terminal
            .text
            .clone()
            .unwrap_or_else(|| "The model's request failed.".to_owned());
        self.emit_failure(terminal, out);
        Some(error)
    }

    /// Publishes a final failure before the result, retaining the legacy
    /// sign-in event for callers that still consume it.
    pub(super) fn emit_failure(&self, failure: HarnessFailure, out: &mut Vec<Output>) {
        if failure.kind == FailureKind::NotSignedIn {
            let provider = self
                .model
                .split_once('/')
                .map_or("its provider", |(provider, _)| provider);
            let error = failure.text.as_deref().unwrap_or_default();
            out.push(Output::Event(build::not_signed_in(
                &self.session,
                &self.model,
                &format!("Pi couldn't sign in to {provider}: {error}"),
            )));
        }
        out.push(Output::Event(Event::Failure(failure)));
    }
}

impl Run {
    /// Returns whether Pi's last assistant message reported an abort.
    pub(super) fn was_cancelled(&self) -> bool {
        self.failure
            .as_ref()
            .is_some_and(|failure| matches!(failure.kind, FailureKind::Cancelled { .. }))
    }
}

/// The terminal candidate reported by an assistant message. A successful
/// answer supersedes the prior candidate.
pub(super) fn assistant_failure(message: &Value) -> Option<HarnessFailure> {
    let error = detail(message, "errorMessage");
    let kind = match text(message.get("stopReason")) {
        "error" => provider_kind(error.as_deref().unwrap_or_default(), FailureKind::Other),
        "length" => FailureKind::Limit(LimitKind::Output),
        "aborted" => FailureKind::Cancelled { by_hook: false },
        _ => return None,
    };
    Some(failure(kind, error))
}

/// The OAuth error of a sign-in that expired or was revoked (RFC 6749, 5.2).
/// It comes with a 400, so no status tells it from a rejected request.
const EXPIRED_SIGN_IN: &str = "invalid_grant";

/// Classifies Pi's unstructured provider text, `error`, and returns
/// `fallback` when the text has no more specific match.
fn provider_kind(error: &str, fallback: FailureKind) -> FailureKind {
    let error = error.to_ascii_lowercase();
    let has_status = |status: &str| {
        error
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|word| word == status)
    };
    if has_status("401")
        || ["unauthorized", "api key", "api_key", EXPIRED_SIGN_IN]
            .iter()
            .any(|sign| error.contains(sign))
    {
        FailureKind::NotSignedIn
    } else if fallback == FailureKind::Other
        && [
            "insufficient_quota",
            "out of budget",
            "quota exceeded",
            "billing",
        ]
        .iter()
        .any(|sign| error.contains(sign))
    {
        FailureKind::Billing
    } else if [
        "rate limit",
        "rate_limit",
        "rate-limit",
        "too many requests",
    ]
    .iter()
    .any(|sign| error.contains(sign))
        || has_status("429")
    {
        FailureKind::RateLimit
    } else {
        fallback
    }
}

/// Builds a failure from its classification and Pi's optional text; the RPC
/// shapes carry no structured HTTP status.
pub(super) fn failure(kind: FailureKind, text: Option<String>) -> HarnessFailure {
    HarnessFailure {
        kind,
        text,
        http_status: None,
    }
}

/// Returns Pi's nonempty string field `key` as original error text.
fn detail(record: &Value, key: &str) -> Option<String> {
    let value = text(record.get(key));
    (!value.is_empty()).then(|| value.to_owned())
}

/// Reports the path and error of the failing extension handler in Pi's record.
pub(super) fn extension_warning(record: &Value) -> Event {
    Event::Warning(HarnessWarning {
        source: HarnessWarningSource::Extension,
        name: detail(record, "extensionPath"),
        text: text(record.get("error")).to_owned(),
    })
}
