//! Codex account limits as Harness rate-limit events.

use ensemblr_harness::{AssistantError, Event, FailureKind, RateLimit};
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
/// `resetsAt` (Unix seconds) in milliseconds. The quota bucket and `slot`
/// supply a stable window identity alongside the display window in `extra`.
fn limit(slot: &str, window: &Map<String, Value>, mut extra: Map<String, Value>) -> RateLimit {
    let used = window.get("usedPercent").and_then(Value::as_f64);
    let minutes = window.get("windowDurationMins").and_then(Value::as_u64);
    let bucket = extra
        .get("limitId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let identity = format!("{bucket}:{slot}");
    extra.insert("window_identity".to_owned(), identity.into());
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

/// Whether the account snapshot identifies credit or spend exhaustion instead of a timed quota.
pub(super) fn billing_limit(params: &Value) -> Option<bool> {
    let snapshot = params.get("rateLimits")?;
    let spend = snapshot.get("spendControlReached").and_then(Value::as_bool);
    let reason = snapshot.get("rateLimitReachedType").and_then(Value::as_str);
    if spend == Some(true)
        || matches!(
            reason,
            Some(
                "workspace_owner_credits_depleted"
                    | "workspace_member_credits_depleted"
                    | "workspace_owner_usage_limit_reached"
                    | "workspace_member_usage_limit_reached"
            )
        )
    {
        Some(true)
    } else {
        spend.or(reason.map(|_| false))
    }
}

/// The legacy assistant error for consumers that still use Claude Code's error categories.
pub(super) const fn legacy_error(kind: FailureKind) -> Option<AssistantError> {
    match kind {
        FailureKind::RateLimit => Some(AssistantError::RateLimit),
        FailureKind::Billing => Some(AssistantError::BillingError),
        FailureKind::ProviderUnavailable => Some(AssistantError::Overloaded),
        FailureKind::Disconnected => Some(AssistantError::Disconnected),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::Event;
    use serde_json::json;

    use super::rate_limits;

    /// Checks the display name, native slot, and limit ID reported for each window.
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
        assert_eq!(primary.extra["limitId"], "codex");
        assert_eq!(primary.extra["window_identity"], "codex:primary");
        assert_eq!(primary.extra["windowDurationMins"], 300);
        assert_eq!(secondary.status, "rejected");
        assert_eq!(secondary.window.as_deref(), Some("seven_day"));
        assert_eq!(secondary.extra["limitId"], "codex");
        assert_eq!(secondary.extra["window_identity"], "codex:secondary");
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
}
