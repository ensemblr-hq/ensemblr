//! Failed turns to failure kinds.

use ensemblr_harness::{Event, FailureKind, HarnessFailure, LimitKind, Retry};
use serde_json::Value;

/// Words that say the plan or quota is used up, lower case. Muse words this
/// error freely, so an unknown wording reads as a plain failure.
const USED_UP: [&str; 4] = [
    "insufficient_quota",
    "usage limit",
    "quota exhausted",
    "plan limit",
];

/// The failure a failed `turn/completed` reports, text kept.
pub(super) fn turn(params: &Value) -> HarnessFailure {
    let error = params.get("error").unwrap_or(&Value::Null);
    let text = error
        .get("message")
        .and_then(Value::as_str)
        .or_else(|| params.get("reason").and_then(Value::as_str))
        .map(str::to_owned);
    let lower = text.as_deref().unwrap_or_default().to_lowercase();
    let status = http_status(&lower);
    let filtered = params.get("finishReason").and_then(Value::as_str) == Some("content_filter");
    let kind = match error.get("kind").and_then(Value::as_str) {
        Some("authRequired") => FailureKind::NotSignedIn,
        _ if error.get("quota").is_some_and(|quota| !quota.is_null()) => FailureKind::RateLimit,
        _ if status == Some(402) || USED_UP.iter().any(|words| lower.contains(words)) => {
            FailureKind::Billing
        }
        Some("contextOverflow") => FailureKind::ContextFull,
        Some("stepLimit") => FailureKind::Limit(LimitKind::Turns),
        _ if status == Some(429) => FailureKind::RateLimit,
        _ if status.is_some_and(|status| status >= 500) => FailureKind::ProviderUnavailable,
        _ if filtered => FailureKind::Refusal,
        _ => FailureKind::Other,
    };
    HarnessFailure {
        kind,
        text,
        http_status: status,
    }
}

/// The failure of a turn that completed with `finishReason: content_filter`.
pub(super) fn refusal(params: &Value) -> HarnessFailure {
    HarnessFailure {
        kind: FailureKind::Refusal,
        text: params
            .get("reason")
            .and_then(Value::as_str)
            .map(str::to_owned),
        http_status: None,
    }
}

/// The status in Muse's `API error NNN:` wording, from a lower-case message.
fn http_status(message: &str) -> Option<u16> {
    let rest = message.split_once("api error ")?.1;
    rest.get(..3)?.parse().ok()
}

/// A `turn/modelRetryScheduled` as a retry.
pub(super) fn retry(params: &Value) -> Event {
    let number = |key: &str| params.get(key).and_then(Value::as_u64);
    let short = |key: &str| number(key).and_then(|value| u32::try_from(value).ok());
    Event::Retry(Retry {
        attempt: short("attempt"),
        max_attempts: short("maxAttempts"),
        delay_ms: number("retryDelayMs"),
        text: params
            .get("errorKind")
            .and_then(Value::as_str)
            .map(str::to_owned),
        http_status: number("httpStatus").and_then(|status| u16::try_from(status).ok()),
    })
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::{FailureKind, LimitKind};
    use serde_json::json;

    use super::turn;

    /// The kind read from a turn error `error`.
    fn kind(error: serde_json::Value) -> FailureKind {
        turn(&json!({"error": error})).kind
    }

    #[test]
    fn each_error_reads_as_its_failure_kind() {
        let cases = [
            (
                json!({"kind": "authRequired", "message": "x"}),
                FailureKind::NotSignedIn,
            ),
            (
                json!({"kind": "modelError", "message": "x", "quota": {"limitKind": "tierLimit"}}),
                FailureKind::RateLimit,
            ),
            (
                json!({"kind": "modelError", "message": "API error 402: no"}),
                FailureKind::Billing,
            ),
            (
                json!({"kind": "modelError", "message": "Usage limit hit"}),
                FailureKind::Billing,
            ),
            (
                json!({"kind": "contextOverflow", "message": "x"}),
                FailureKind::ContextFull,
            ),
            (
                json!({"kind": "stepLimit", "message": "x"}),
                FailureKind::Limit(LimitKind::Turns),
            ),
            (
                json!({"kind": "modelError", "message": "API error 429: slow"}),
                FailureKind::RateLimit,
            ),
            (
                json!({"kind": "modelError", "message": "API error 529: busy"}),
                FailureKind::ProviderUnavailable,
            ),
            (
                json!({"kind": "modelError", "message": "odd"}),
                FailureKind::Other,
            ),
        ];
        for (error, expected) in cases {
            assert_eq!(kind(error.clone()), expected, "{error}");
        }
    }
}
