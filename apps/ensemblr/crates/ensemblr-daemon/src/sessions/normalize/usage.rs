//! What a Session's Harness says about its usage, as the summary's field
//! (spec 9): how full the context window is. Kept in memory only, as
//! Concierge's context meter (ADR 0042): after a restart a Session has no
//! reading until its Harness's next answer.
//!
//! - The context: the tokens the latest main-thread answer read, or what a
//!   compaction left, against the window the answer states (its driver
//!   knows: Codex, Pi, a Claude Code whose settings cap it, ADR 0176) or the
//!   turn's result names for the answer's model, guessed from the model's
//!   name until either says.
//! - A rate-limit report: the last that names a reset is when a
//!   rate-limited turn may try again.

use ensemblr_harness::{AssistantMessage, Compaction, RateLimit, TurnResult, context_window};
use ensemblr_protocol::ContextUsage;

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
        if let Some(window) = message.context_window() {
            self.window = Some(window);
        }
        self.used = Some(used);
        self.report()
    }

    /// A compaction left `compaction`: the new reading, if it moved.
    pub(super) fn compacted(&mut self, compaction: Compaction) -> Option<ContextUsage> {
        self.used = compaction.after;
        self.report()
    }

    /// A turn ended with `result`: the new reading, if it moved.
    pub(super) fn finished(&mut self, result: &TurnResult) -> Option<ContextUsage> {
        if let Some(model) = &self.model
            && let Some(window) = result.context_window(model)
        {
            self.window = Some(window);
        }
        self.report()
    }

    /// A rate-limit report: when a rate-limited turn may try again, if it
    /// says.
    pub(super) fn rate_limit(&mut self, report: &RateLimit) {
        if report.resets_at.is_some() {
            self.resets_at = report.resets_at;
        }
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
}

#[cfg(test)]
mod tests {
    use ensemblr_harness::{AssistantMessage, Compaction, RateLimit};
    use ensemblr_protocol::ContextUsage;
    use serde_json::{Map, json};

    use super::Usage;

    fn answer(model: &str, stated: Option<u64>) -> AssistantMessage {
        let mut answer: AssistantMessage = serde_json::from_value(json!({
            "message": {
                "id": "m1", "model": model, "content": [],
                "usage": {"input_tokens": 90_000},
            },
            "session_id": "s",
        }))
        .unwrap();
        if let Some(window) = stated {
            answer.set_context_window(window);
        }
        answer
    }

    #[test]
    fn an_answer_that_states_its_window_beats_the_guess_from_the_name() {
        let mut usage = Usage::default();

        let guessed = usage.answered(&answer("gpt-5.5", None));
        let stated = usage.answered(&answer("gpt-5.5", Some(258_400)));
        let silent = usage.answered(&answer("gpt-5.5", None));

        let reading = |window| ContextUsage {
            used: 90_000,
            window,
        };
        assert_eq!(guessed, Some(reading(200_000)));
        assert_eq!(stated, Some(reading(258_400)));
        // The window stays what was last said; the reading didn't move.
        assert_eq!(silent, None);
    }

    fn report(window: &str, resets_at: Option<i64>) -> RateLimit {
        RateLimit {
            status: "allowed".to_owned(),
            resets_at,
            window: Some(window.to_owned()),
            utilization: Some(0.5),
            extra: Map::new(),
        }
    }

    #[test]
    fn the_last_report_that_names_a_reset_says_when_to_try_again() {
        let mut usage = Usage::default();

        usage.rate_limit(&report("seven_day", Some(1_791_594_000_000)));
        usage.rate_limit(&report("five_hour", Some(1_791_472_200_000)));
        usage.rate_limit(&report("five_hour", None));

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
