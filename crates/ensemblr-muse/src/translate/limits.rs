//! Usage windows to rate limit events.

use ensemblr_harness::{Event, RateLimit};
use serde_json::{Map, Value};

use super::Translator;

/// Muse's two usage windows: its key and the name the daemons use.
const WINDOWS: [(&str, &str); 2] = [("window", "five_hour"), ("weekly", "seven_day")];

impl Translator {
    /// One event per window of a usage payload, remembering their resets.
    pub(super) fn rate_limits(&mut self, usage: &Value) -> Vec<Event> {
        let mut windows = Vec::new();
        let events = WINDOWS
            .into_iter()
            .filter_map(|(key, name)| {
                let window = usage.get(key)?.as_object()?;
                let used = window.get("usedPercent").and_then(Value::as_f64);
                let resets_at = window.get("resetsAtMs").and_then(Value::as_i64);
                if let Some(resets_at) = resets_at {
                    windows.push((name, resets_at));
                }
                let status = if used.is_some_and(|used| used >= 100.0) {
                    "rejected"
                } else {
                    "allowed"
                };
                Some(limit(
                    status,
                    name,
                    resets_at,
                    used.map(|used| used / 100.0),
                ))
            })
            .collect();
        if !windows.is_empty() {
            self.windows = windows;
        }
        events
    }

    /// The rejected window a failed turn's `quota` names. Muse names only the
    /// reset, so the window is the one last reported with that reset, or the
    /// five-hour one.
    pub(super) fn quota(&self, params: &Value) -> Option<Event> {
        let quota = params.pointer("/error/quota").filter(|q| !q.is_null())?;
        let resets_at = quota.get("resetsAtMs").and_then(Value::as_i64);
        let name = self
            .windows
            .iter()
            .find(|(_, reset)| Some(*reset) == resets_at)
            .map_or("five_hour", |(name, _)| *name);
        Some(limit("rejected", name, resets_at, None))
    }
}

/// A rate limit event of the window `name`.
fn limit(status: &str, name: &str, resets_at: Option<i64>, utilization: Option<f64>) -> Event {
    let mut extra = Map::new();
    extra.insert("window_identity".to_owned(), name.into());
    Event::RateLimit(RateLimit {
        status: status.to_owned(),
        resets_at,
        window: Some(name.to_owned()),
        utilization,
        extra,
    })
}
