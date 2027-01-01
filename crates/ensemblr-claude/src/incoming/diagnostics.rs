//! Diagnostic events that accompany Claude Code's regular stream events.

use ensemblr_harness::{
    AssistantError, AssistantMessage, CompactionPhase, ContentBlock, Event, FailureKind,
    HarnessFailure, HarnessWarning, HarnessWarningSource, LimitKind, ResultSubtype, Retry,
    SystemMessage, TurnResult,
};
use serde_json::{Map, Value};

/// Tracks assistant failures that affect the interpretation of a terminal result.
#[derive(Default)]
pub(crate) struct Diagnostics {
    invalid_request: Option<HarnessFailure>,
    account_limit: Option<FailureKind>,
}

impl Diagnostics {
    /// Returns diagnostics to publish before `event`, in failure precedence order.
    ///
    /// Claude Code can describe a full context window as an invalid request on its
    /// assistant frame and only name the context limit in the final result. A
    /// generic result after an account limit can supply its HTTP status. Once the
    /// main thread writes on, it got past either, and neither explains the result.
    pub(crate) fn before(&mut self, event: &Event) -> impl Iterator<Item = Event> + use<> {
        let mut current = diagnostic(event);
        if current.is_none() && is_main_thread(event) {
            *self = Self::default();
        }
        if matches!(event, Event::Result(_)) {
            if let Some(kind) = self.account_limit.take()
                && let Some(Event::Failure(failure)) = &mut current
                && failure.kind == FailureKind::Other
            {
                if failure.http_status.is_some() {
                    failure.kind = kind;
                } else {
                    current = None;
                }
            }
        } else if let Some(Event::Failure(failure)) = &current
            && matches!(failure.kind, FailureKind::RateLimit | FailureKind::Billing)
        {
            self.account_limit = Some(failure.kind);
        }
        let (first, second) = match (event, current) {
            (Event::Assistant(_), Some(Event::Failure(failure)))
                if failure.kind == FailureKind::InvalidRequest
                    && self.invalid_request.is_none() =>
            {
                self.invalid_request = Some(failure);
                (None, None)
            }
            (Event::Result(_), Some(Event::Failure(failure)))
                if failure.kind == FailureKind::ContextFull =>
            {
                let (text, status) = self
                    .invalid_request
                    .take()
                    .map_or((None, None), |earlier| (earlier.text, earlier.http_status));
                let failure = HarnessFailure {
                    kind: failure.kind,
                    text: failure.text.or(text),
                    http_status: failure.http_status.or(status),
                };
                (Some(Event::Failure(failure)), None)
            }
            (Event::Result(_), current) | (_, current @ Some(Event::Failure(_))) => {
                (self.invalid_request.take().map(Event::Failure), current)
            }
            (_, current) => (None, current),
        };
        first.into_iter().chain(second)
    }
}

/// Returns whether `event` is a message of the main thread, not a subagent's.
fn is_main_thread(event: &Event) -> bool {
    matches!(event, Event::Assistant(message) if message.parent_tool_use_id.is_none())
}

/// Classifies an event from Claude Code, returning its companion diagnostic.
fn diagnostic(event: &Event) -> Option<Event> {
    match event {
        Event::Assistant(message) if is_main_thread(event) => assistant(message),
        Event::Result(result) => result_failure(result),
        Event::System(message) => system(message),
        _ => None,
    }
}

/// Returns the failure reported by a main-thread assistant message and its text blocks.
fn assistant(message: &AssistantMessage) -> Option<Event> {
    let kind = match message.error.as_ref() {
        Some(error) => assistant_kind(error),
        None if message.message.stop_reason.as_deref() == Some("refusal") => FailureKind::Refusal,
        None => return None,
    };
    let text = join_text(message.message.content.iter().filter_map(|block| {
        if let ContentBlock::Text { text, .. } = block {
            Some(text.as_str())
        } else {
            None
        }
    }));
    Some(Event::Failure(HarnessFailure {
        kind,
        text,
        http_status: http_status(&message.extra, "api_error_status"),
    }))
}

/// Maps an assistant error to the recovery category it earns.
fn assistant_kind(error: &AssistantError) -> FailureKind {
    match error {
        AssistantError::AuthenticationFailed => FailureKind::NotSignedIn,
        AssistantError::BillingError => FailureKind::Billing,
        AssistantError::RateLimit => FailureKind::RateLimit,
        AssistantError::Overloaded | AssistantError::ServerError => {
            FailureKind::ProviderUnavailable
        }
        AssistantError::InvalidRequest => FailureKind::InvalidRequest,
        AssistantError::MaxOutputTokens => FailureKind::Limit(LimitKind::Output),
        AssistantError::Other(name) => match name.as_str() {
            "oauth_org_not_allowed"
            | "account_on_hold"
            | "verification_required"
            | "cloud_credential_error" => FailureKind::AccountBlocked,
            "model_not_found" => FailureKind::ModelUnavailable,
            _ => FailureKind::Other,
        },
        AssistantError::Disconnected => FailureKind::Disconnected,
    }
}

/// Returns the final result's failure classification and diagnostic fields, if it failed.
fn result_failure(result: &TurnResult) -> Option<Event> {
    let kind =
        terminal_kind(field(&result.extra, "terminal_reason")).or_else(|| result_kind(result))?;
    let text = join_text(
        result
            .errors
            .iter()
            .map(String::as_str)
            .chain(result.result.as_deref()),
    );
    Some(Event::Failure(HarnessFailure {
        kind,
        text,
        http_status: http_status(&result.extra, "api_error_status"),
    }))
}

/// Classifies a terminal reason when it identifies a specific recovery.
fn terminal_kind(reason: Option<&str>) -> Option<FailureKind> {
    Some(match reason? {
        "prompt_too_long" => FailureKind::ContextFull,
        "image_error" => FailureKind::InvalidRequest,
        "hook_stopped" | "stop_hook_prevented" => FailureKind::Cancelled { by_hook: true },
        "malformed_tool_use_exhausted" => FailureKind::Limit(LimitKind::Attempts),
        _ => return None,
    })
}

/// Classifies a result using its subtype, stop reason and error flag.
fn result_kind(result: &TurnResult) -> Option<FailureKind> {
    Some(match &result.subtype {
        ResultSubtype::ErrorMaxTurns => FailureKind::Limit(LimitKind::Turns),
        ResultSubtype::ErrorMaxBudgetUsd => FailureKind::Limit(LimitKind::Spend),
        ResultSubtype::Other(name) if name == "error_max_structured_output_retries" => {
            FailureKind::Limit(LimitKind::Attempts)
        }
        _ if result.stop_reason.as_deref() == Some("refusal") => FailureKind::Refusal,
        _ if result.is_error || result.subtype.is_error() => FailureKind::Other,
        _ => return None,
    })
}

/// Classifies a system message that reports a diagnostic, keeping its raw counterpart in the stream.
fn system(message: &SystemMessage) -> Option<Event> {
    let fields = &message.extra;
    match message.subtype.as_str() {
        "model_refusal_no_fallback" => Some(Event::Failure(HarnessFailure {
            kind: FailureKind::Refusal,
            text: field(fields, "api_refusal_explanation")
                .or_else(|| field(fields, "content"))
                .map(str::to_owned),
            http_status: None,
        })),
        "api_retry" => Some(Event::Retry(Retry {
            attempt: number(fields, "attempt").and_then(|n| u32::try_from(n).ok()),
            max_attempts: number(fields, "max_retries").and_then(|n| u32::try_from(n).ok()),
            delay_ms: number(fields, "retry_delay_ms"),
            text: field(fields, "error").map(str::to_owned),
            http_status: http_status(fields, "error_status"),
        })),
        "status" => compaction(fields).map(Event::Compaction),
        "hook_response" => hook_warning(fields).map(Event::Warning),
        _ => None,
    }
}

/// Reads a compaction start or failure from a status frame's fields.
fn compaction(fields: &Map<String, Value>) -> Option<CompactionPhase> {
    match field(fields, "compact_result") {
        Some("failed") => Some(CompactionPhase::Failed {
            text: field(fields, "compact_error").map(str::to_owned),
        }),
        None if field(fields, "status") == Some("compacting") => Some(CompactionPhase::Started),
        _ => None,
    }
}

/// Returns the name and stderr of a failed or blocking hook from its response fields.
fn hook_warning(fields: &Map<String, Value>) -> Option<HarnessWarning> {
    (field(fields, "outcome") == Some("error") || number(fields, "exit_code") == Some(2)).then(
        || HarnessWarning {
            source: HarnessWarningSource::Hook,
            name: field(fields, "hook_name").map(str::to_owned),
            text: field(fields, "stderr").unwrap_or_default().to_owned(),
        },
    )
}

/// Joins the nonempty diagnostic strings, if any, in their reported order.
fn join_text<'a>(parts: impl Iterator<Item = &'a str>) -> Option<String> {
    let text = parts
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    (!text.is_empty()).then_some(text)
}

/// Reads a string field from a diagnostic payload.
fn field<'a>(fields: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    fields.get(key).and_then(Value::as_str)
}

/// Reads a nonnegative integer field from a diagnostic payload.
fn number(fields: &Map<String, Value>, key: &str) -> Option<u64> {
    fields.get(key).and_then(Value::as_u64)
}

/// Reads an HTTP status from the named field, if it fits the event type.
fn http_status(fields: &Map<String, Value>, key: &str) -> Option<u16> {
    number(fields, key).and_then(|status| u16::try_from(status).ok())
}

#[cfg(test)]
mod tests;
