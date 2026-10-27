//! What Codex says about the account's usage limits, and why a turn
//! failed, as the [`Event::RateLimit`]s and [`AssistantError`]s a Claude
//! Code session gives for the same (phase 6, D3 and D4).

use ensemblr_harness::{AssistantError, Event, RateLimit};
use serde_json::{Map, Value};

/// Codex's five-hour window, in minutes, which Claude Code calls
/// `five_hour`.
const FIVE_HOURS: u64 = 5 * 60;

/// Codex's weekly window, in minutes, which Claude Code calls `seven_day`.
const SEVEN_DAYS: u64 = 7 * 24 * 60;

/// Each window of an `account/rateLimits/updated` as an
/// [`Event::RateLimit`], the primary first. The update is sparse: a window
/// it leaves out sends nothing, so the last report of it stands. The
/// snapshot's other fields (`limitId`, `planType`, `credits`…) go with each
/// window in `extra`.
pub(super) fn rate_limits(params: &Value) -> Vec<Event> {
    let Some(snapshot) = params.get("rateLimits").and_then(Value::as_object) else {
        return Vec::new();
    };
    let shared: Map<String, Value> = snapshot
        .iter()
        .filter(|(field, _)| !matches!(field.as_str(), "primary" | "secondary"))
        .map(|(field, value)| (field.clone(), value.clone()))
        .collect();
    ["primary", "secondary"]
        .into_iter()
        .filter_map(|slot| {
            let window = snapshot.get(slot)?.as_object()?;
            Some(Event::RateLimit(limit(slot, window, shared.clone())))
        })
        .collect()
}

/// One window: used up at 100%, Codex's `usedPercent`, reset at Codex's
/// `resetsAt` (Unix seconds) in milliseconds.
fn limit(slot: &str, window: &Map<String, Value>, mut extra: Map<String, Value>) -> RateLimit {
    let used = window.get("usedPercent").and_then(Value::as_f64);
    let minutes = window.get("windowDurationMins").and_then(Value::as_u64);
    if let Some(minutes) = minutes {
        extra.insert("windowDurationMins".to_owned(), minutes.into());
    }
    let status = if used.is_some_and(|used| used >= 100.0) {
        "rejected"
    } else {
        "allowed"
    };
    RateLimit {
        status: status.to_owned(),
        resets_at: window
            .get("resetsAt")
            .and_then(Value::as_i64)
            .map(|seconds| seconds.saturating_mul(1000)),
        window: Some(window_name(slot, minutes).to_owned()),
        utilization: used.map(|used| used / 100.0),
        extra,
    }
}

/// Claude Code's name for a window of `minutes`, so both Harnesses' plans
/// read alike; Codex's slot for any other.
const fn window_name(slot: &str, minutes: Option<u64>) -> &str {
    match minutes {
        Some(FIVE_HOURS) => "five_hour",
        Some(SEVEN_DAYS) => "seven_day",
        _ => slot,
    }
}

/// The kind of a failed turn's `TurnError`, from its `codexErrorInfo` (a
/// word, or an object under one key), as Claude Code names it; `None` for
/// the kinds the daemon doesn't tell apart. A missing sign-in has a
/// message of its own (`signed_out`).
pub(super) fn error_kind(error: &Value) -> Option<AssistantError> {
    let name = match error.get("codexErrorInfo")? {
        Value::String(name) => name.as_str(),
        Value::Object(tagged) => tagged.keys().next()?.as_str(),
        _ => return None,
    };
    match name {
        "usageLimitExceeded" | "rateLimitExceeded" => Some(AssistantError::RateLimit),
        "sessionBudgetExceeded" => Some(AssistantError::BillingError),
        "serverOverloaded" => Some(AssistantError::Overloaded),
        "responseStreamDisconnected"
        | "responseStreamConnectionFailed"
        | "httpConnectionFailed" => Some(AssistantError::Disconnected),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::{AssistantError, Event};
    use serde_json::json;

    use super::{error_kind, rate_limits};

    #[test]
    fn each_window_of_a_rate_limit_update_is_reported_in_claude_codes_terms() {
        let update = json!({"rateLimits": {
            "limitId": "codex",
            "planType": "plus",
            "primary": {"usedPercent": 42, "windowDurationMins": 300, "resetsAt": 1_792_572_075},
            "secondary": {"usedPercent": 100, "windowDurationMins": 10_080, "resetsAt": null},
        }});

        let events = rate_limits(&update);

        let [Event::RateLimit(primary), Event::RateLimit(secondary)] = &events[..] else {
            panic!("{events:?}")
        };
        assert_eq!(primary.status, "allowed");
        assert_eq!(primary.window.as_deref(), Some("five_hour"));
        assert_eq!(primary.resets_at, Some(1_792_572_075_000));
        assert_eq!(primary.utilization, Some(0.42));
        assert_eq!(primary.extra["planType"], "plus");
        assert_eq!(primary.extra["windowDurationMins"], 300);
        assert_eq!(secondary.status, "rejected");
        assert_eq!(secondary.window.as_deref(), Some("seven_day"));
        assert_eq!(secondary.resets_at, None);
        assert!(!secondary.extra.contains_key("primary"));
    }

    #[test]
    fn a_sparse_update_reports_only_the_windows_it_names() {
        let update = json!({"rateLimits": {
            "primary": null,
            "secondary": {"usedPercent": 7, "windowDurationMins": 60},
        }});

        let events = rate_limits(&update);

        let [Event::RateLimit(only)] = &events[..] else {
            panic!("{events:?}")
        };
        assert_eq!(only.window.as_deref(), Some("secondary"));
        assert_eq!(rate_limits(&json!({})), [] as [Event; 0]);
    }

    #[test]
    fn codexs_error_kinds_become_claude_codes() {
        let kind =
            |info: serde_json::Value| error_kind(&json!({"message": "m", "codexErrorInfo": info}));

        assert_eq!(
            kind(json!("usageLimitExceeded")),
            Some(AssistantError::RateLimit)
        );
        assert_eq!(
            kind(json!("rateLimitExceeded")),
            Some(AssistantError::RateLimit)
        );
        assert_eq!(
            kind(json!("sessionBudgetExceeded")),
            Some(AssistantError::BillingError)
        );
        assert_eq!(
            kind(json!("serverOverloaded")),
            Some(AssistantError::Overloaded)
        );
        assert_eq!(
            kind(json!({"responseStreamDisconnected": {"httpStatusCode": null}})),
            Some(AssistantError::Disconnected)
        );
        assert_eq!(
            kind(json!({"httpConnectionFailed": {"httpStatusCode": 502}})),
            Some(AssistantError::Disconnected)
        );
        assert_eq!(kind(json!("contextWindowExceeded")), None);
        assert_eq!(kind(json!(null)), None);
        assert_eq!(error_kind(&json!({"message": "m"})), None);
    }
}
