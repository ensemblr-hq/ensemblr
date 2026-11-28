//! Codex's structured errors and warnings as Harness events.

#[cfg(test)]
mod tests;

use ensemblr_harness::{
    Event, FailureKind, HarnessFailure, HarnessWarning, HarnessWarningSource, LimitKind, Retry,
};
use serde_json::Value;

use crate::wire::RpcError;

/// Classifies a turn error and keeps the original details. A nested 401
/// takes precedence over the tagged error, including exhausted retries.
pub(super) fn turn_error(error: &Value) -> HarnessFailure {
    let info = error.get("codexErrorInfo").unwrap_or(&Value::Null);
    let mut statuses = info.as_object().into_iter().flat_map(|tags| {
        tags.values()
            .filter_map(|details| details.get("httpStatusCode")?.as_u64()?.try_into().ok())
    });
    let first = statuses.next();
    let http_status = if first == Some(401) || statuses.any(|status| status == 401) {
        Some(401)
    } else {
        first
    };
    let kind = if http_status == Some(401) {
        FailureKind::NotSignedIn
    } else {
        kind(tag(info))
    };
    HarnessFailure {
        kind,
        text: detail(error.get("message"), error.get("additionalDetails")),
        http_status,
    }
}

/// Classifies a rejected turn/start response, preserving the JSON-RPC message.
pub(super) fn start_error(error: &RpcError) -> HarnessFailure {
    let info = error.data.get("codexErrorInfo").unwrap_or(&error.data);
    let mut failure = turn_error(&serde_json::json!({
        "codexErrorInfo": info,
        "message": error.message,
        "additionalDetails": error.data.get("additionalDetails"),
    }));
    if failure.kind == FailureKind::Other
        && let Some(name) = error.data.get("type").and_then(Value::as_str)
    {
        failure.kind = kind(Some(name));
    }
    failure
}

/// Fills gaps in the first final error with the completion's classification and details.
pub(super) fn coalesce(first: HarnessFailure, completion: HarnessFailure) -> HarnessFailure {
    let unauthorized = first.http_status == Some(401) || completion.http_status == Some(401);
    let kind = match first.kind {
        _ if unauthorized => FailureKind::NotSignedIn,
        FailureKind::Other => completion.kind,
        kind => kind,
    };
    HarnessFailure {
        kind,
        text: combined(first.text, completion.text),
        http_status: if unauthorized {
            Some(401)
        } else {
            first.http_status.or(completion.http_status)
        },
    }
}

/// Keeps the original diagnostic and adds newer detail without repeating a matching message.
fn combined(first: Option<String>, completion: Option<String>) -> Option<String> {
    match (first, completion) {
        (Some(first), Some(completion)) if first != completion => {
            if completion
                .strip_prefix(&first)
                .is_some_and(|rest| rest.starts_with("\n\n"))
            {
                Some(completion)
            } else if first
                .strip_prefix(&completion)
                .is_some_and(|rest| rest.starts_with("\n\n"))
            {
                Some(first)
            } else {
                Some(format!("{first}\n\n{completion}"))
            }
        }
        (first, completion) => first.or(completion),
    }
}

/// Returns the name of a string or externally tagged Codex error.
fn tag(info: &Value) -> Option<&str> {
    match info {
        Value::String(name) => Some(name),
        Value::Object(tags) => tags.keys().next().map(String::as_str),
        _ => None,
    }
}

/// Maps a Codex error tag to the recovery category shared by the Harnesses.
fn kind(name: Option<&str>) -> FailureKind {
    match name.unwrap_or_default() {
        "unauthorized" => FailureKind::NotSignedIn,
        "sessionBudgetExceeded"
        | "apiKeySpendLimitExceeded"
        | "projectSpendLimitExceeded"
        | "organizationSpendLimitExceeded" => FailureKind::Billing,
        "usageLimitExceeded" | "rateLimitExceeded" => FailureKind::RateLimit,
        "serverOverloaded"
        | "internalServerError"
        | "flexUnavailable"
        | "policyCapacityUnavailable"
        | "responseTooManyFailedAttempts" => FailureKind::ProviderUnavailable,
        "httpConnectionFailed"
        | "responseStreamConnectionFailed"
        | "responseStreamDisconnected" => FailureKind::Disconnected,
        "badRequest" => FailureKind::InvalidRequest,
        "modelNotFound"
        | "modelProviderMismatch"
        | "modelProviderNotConfigured"
        | "modelProviderPolicyConflict" => FailureKind::ModelUnavailable,
        "contextWindowExceeded" => FailureKind::ContextFull,
        "tooManyDenials" => FailureKind::Limit(LimitKind::Attempts),
        "cyberPolicy" | "bioPolicy" | "misalignmentPolicyViolation" => FailureKind::Refusal,
        "inferenceHookDenied" => FailureKind::Cancelled { by_hook: true },
        _ => FailureKind::Other,
    }
}

/// Combines the provider's primary text and supplementary detail when present.
fn detail(primary: Option<&Value>, extra: Option<&Value>) -> Option<String> {
    let mut parts = [primary, extra]
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|text| !text.trim().is_empty());
    let first = parts.next()?;
    Some(match parts.next().filter(|extra| *extra != first) {
        Some(extra) => format!("{first}\n\n{extra}"),
        None => first.to_owned(),
    })
}

/// Reports an automatic retry from its error. Codex supplies no structured schedule.
pub(super) fn retry(failure: HarnessFailure) -> Event {
    Event::Retry(Retry {
        attempt: None,
        max_attempts: None,
        delay_ms: None,
        text: failure.text,
        http_status: failure.http_status,
    })
}

/// Builds a warning from the named notification and its parameters, when reportable.
pub(super) fn warning(method: &str, params: &Value) -> Option<Event> {
    let (source, name, text) = match method {
        "configWarning" => (
            HarnessWarningSource::Config,
            params.get("path").and_then(Value::as_str),
            detail(params.get("summary"), params.get("details"))?,
        ),
        "deprecationNotice" => (
            HarnessWarningSource::Harness,
            params.get("summary").and_then(Value::as_str),
            detail(params.get("summary"), params.get("details"))?,
        ),
        "hook/completed" => {
            let run = params.get("run")?;
            let status = run.get("status")?.as_str()?;
            if !matches!(status, "failed" | "blocked") {
                return None;
            }
            (
                HarnessWarningSource::Hook,
                run.get("eventName").and_then(Value::as_str),
                hook_detail(run, status),
            )
        }
        _ => return None,
    };
    Some(Event::Warning(HarnessWarning {
        source,
        name: name.map(str::to_owned),
        text,
    }))
}

/// Collects a failed or blocked hook run's status and diagnostic output.
fn hook_detail(run: &Value, status: &str) -> String {
    let message = run.get("statusMessage").and_then(Value::as_str);
    let entries = run.get("entries").and_then(Value::as_array);
    let details = message
        .into_iter()
        .chain(entries.into_iter().flatten().filter_map(
            |entry| match entry.get("kind")?.as_str()? {
                "error" | "stop" | "warning" | "feedback" => entry.get("text")?.as_str(),
                _ => None,
            },
        ))
        .filter(|text| !text.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n\n");
    if details.is_empty() {
        status.to_owned()
    } else {
        details
    }
}
