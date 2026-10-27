//! What a Session's Harness says about its usage, as the summary's fields
//! (spec 9): how full the context window is, what the turns cost, and the
//! account's plan windows. Kept in memory only, as Concierge's context
//! meter (ADR 0042): after a restart a Session has no reading until its
//! Harness's next answer.
//!
//! - The context: the tokens the latest main-thread answer read, or what a
//!   compaction left, against the window the turn's result names for the
//!   answer's model, guessed from the model's name until a result says.
//! - The cost: Harnesses report a running total for the conversation
//!   (Claude Code's `total_cost_usd`, which survives a resume); each turn
//!   adds what it moved. A zero, as a crashed turn's, adds nothing.
//! - The plan: each rate-limit report updates its window; the last report
//!   that names a reset is when a rate-limited turn may try again.

use ensemblr_harness::{AssistantMessage, Compaction, RateLimit, TurnResult, context_window};
use ensemblr_protocol::{ContextUsage, PlanUsage, PlanWindow};

/// What the Harness last said about its usage.
#[derive(Debug, Default)]
pub(super) struct Usage {
    /// The model of the latest answer, whose window `window` is.
    model: Option<String>,
    /// The tokens the conversation takes, once an answer said.
    used: Option<u64>,
    /// The tokens the model's window holds.
    window: Option<u64>,
    /// The reading last reported.
    reported: Option<ContextUsage>,
    /// The running total the Harness last reported, in millionths of a
    /// US dollar.
    total: u64,
    /// Each plan window, as last reported.
    windows: Vec<PlanWindow>,
    /// When the last report that said so resets its window.
    resets_at: Option<i64>,
}

impl Usage {
    /// A main-thread answer: the new reading, if it moved.
    pub(super) fn answered(&mut self, message: &AssistantMessage) -> Option<ContextUsage> {
        let used = message.context_window_used()?;
        let model = &message.message.model;
        if self.model.as_ref() != Some(model) {
            self.window = Some(context_window(model));
            self.model = Some(model.clone());
        }
        self.used = Some(used);
        self.report()
    }

    /// A compaction left `compaction`: the new reading, if it moved.
    pub(super) fn compacted(&mut self, compaction: Compaction) -> Option<ContextUsage> {
        self.used = compaction.after;
        self.report()
    }

    /// A turn ended with `result`: the new reading if it moved, and what
    /// the turn cost if it said.
    pub(super) fn finished(&mut self, result: &TurnResult) -> (Option<ContextUsage>, Option<u64>) {
        if let Some(model) = &self.model
            && let Some(window) = result.context_window(model)
        {
            self.window = Some(window);
        }
        (self.report(), self.cost(result.total_cost_usd))
    }

    /// A rate-limit report: the plan, if it moved.
    pub(super) fn rate_limit(&mut self, report: RateLimit) -> Option<PlanUsage> {
        if report.resets_at.is_some() {
            self.resets_at = report.resets_at;
        }
        let window = PlanWindow {
            window: report.window?,
            percent: report.utilization.map(percent),
            resets_at: report.resets_at,
        };
        match self
            .windows
            .iter_mut()
            .find(|known| known.window == window.window)
        {
            Some(known) if *known == window => return None,
            Some(known) => *known = window,
            None => self.windows.push(window),
        }
        Some(PlanUsage {
            windows: self.windows.clone(),
        })
    }

    /// When the last report that named a reset said its window resets.
    pub(super) const fn resets_at(&self) -> Option<i64> {
        self.resets_at
    }

    /// The reading, if both numbers are known and it moved since the last
    /// one reported.
    fn report(&mut self) -> Option<ContextUsage> {
        let now = ContextUsage {
            used: self.used?,
            window: self.window?,
        };
        (self.reported != Some(now)).then(|| {
            self.reported = Some(now);
            now
        })
    }

    /// What a turn whose result reports the running total `usd` added.
    /// A total below the last is a new count: all of it is new.
    fn cost(&mut self, usd: f64) -> Option<u64> {
        let total = micros(usd);
        if total == 0 {
            return None;
        }
        let added = total.checked_sub(self.total).unwrap_or(total);
        self.total = total;
        (added > 0).then_some(added)
    }
}

/// `usd` in millionths, 0 for nothing, a negative or a non-number.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "positive and finite, and a cost past u64 saturates"
)]
fn micros(usd: f64) -> u64 {
    if usd.is_finite() && usd > 0.0 {
        (usd * 1_000_000.0).round() as u64
    } else {
        0
    }
}

/// A utilization from 0 to 1 in whole percent, clamped.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=100 first; a non-number casts to 0"
)]
fn percent(utilization: f64) -> u8 {
    (utilization * 100.0).round().clamp(0.0, 100.0) as u8
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::{Compaction, RateLimit};
    use ensemblr_protocol::{PlanUsage, PlanWindow};
    use serde_json::Map;

    use super::{Usage, micros, percent};

    fn report(window: &str, utilization: f64, resets_at: Option<i64>) -> RateLimit {
        RateLimit {
            status: "allowed".to_owned(),
            resets_at,
            window: Some(window.to_owned()),
            utilization: Some(utilization),
            extra: Map::new(),
        }
    }

    #[test]
    fn costs_and_percents_are_whole_numbers_of_their_unit() {
        assert_eq!(micros(0.083_351_2), 83_351);
        assert_eq!((micros(0.0), micros(-1.0), micros(f64::NAN)), (0, 0, 0));
        assert_eq!((percent(0.88), percent(1.7), percent(-0.2)), (88, 100, 0));
    }

    #[test]
    fn each_turn_adds_what_the_running_total_moved_and_a_zero_adds_nothing() {
        let mut usage = Usage::default();

        assert_eq!(usage.cost(0.083_351_2), Some(83_351));
        assert_eq!(usage.cost(0.100_787_9), Some(17_437));
        assert_eq!(usage.cost(0.0), None);
        assert_eq!(usage.cost(0.100_787_9), None);
    }

    #[test]
    fn a_report_updates_its_own_window_and_a_repeat_says_nothing() {
        let mut usage = Usage::default();

        usage.rate_limit(report("seven_day", 0.88, Some(1_791_594_000_000)));
        let plan = usage.rate_limit(report("five_hour", 0.05, Some(1_791_472_200_000)));
        let again = usage.rate_limit(report("five_hour", 0.05, Some(1_791_472_200_000)));

        let window = |window: &str, percent, resets_at| PlanWindow {
            window: window.to_owned(),
            percent: Some(percent),
            resets_at: Some(resets_at),
        };
        assert_eq!(
            plan,
            Some(PlanUsage {
                windows: vec![
                    window("seven_day", 88, 1_791_594_000_000),
                    window("five_hour", 5, 1_791_472_200_000),
                ]
            })
        );
        assert_eq!(again, None);
        assert_eq!(usage.resets_at(), Some(1_791_472_200_000));
    }

    #[test]
    fn a_compaction_that_says_nothing_left_leaves_no_reading_to_report() {
        let mut usage = Usage {
            window: Some(200_000),
            ..Usage::default()
        };

        let said = usage.compacted(Compaction {
            before: Some(48_396),
            after: Some(19_848),
        });
        let silent = usage.compacted(Compaction {
            before: None,
            after: None,
        });

        assert_eq!(said.map(|context| context.used), Some(19_848));
        assert_eq!(silent, None);
    }
}
