//! How full the Task's context window is (ADR 0042).
//!
//! Every answer from the Task's own `claude` says how many tokens the
//! conversation takes, every turn's result how large the model's window
//! is, and a compaction how much it left. The daemon keeps the latest in
//! memory only: it isn't history, and recording it would grow the log
//! every Machine syncs with an event per answer. After a restart the Task
//! has no reading until Claude's next answer.

use concierge_harness::{AssistantMessage, Compaction, SystemMessage, TurnResult, context_window};
use concierge_protocol::{ContextWindowUsage, Update};

use super::Actor;

/// What the Task's `claude` last said about its context window.
#[derive(Debug, Default)]
pub(super) struct ContextWindowMeter {
    /// The model of the latest answer, whose window [`Self::window`] is.
    model: Option<String>,
    /// The tokens the conversation takes, `None` until an answer says, or
    /// after a compaction that didn't.
    used: Option<u64>,
    /// The tokens the model's window holds: from the latest result, or
    /// from the model's name until one comes.
    window: Option<u64>,
}

impl ContextWindowMeter {
    /// How full the window is, once both numbers are known.
    pub(super) fn usage(&self) -> Option<ContextWindowUsage> {
        Some(ContextWindowUsage {
            used: self.used?,
            window: self.window?,
        })
    }

    /// Claude answered on `model`, with the conversation at `used` tokens.
    /// A model other than the last one's has its window guessed from its
    /// name until the turn's result says.
    fn answered(&mut self, model: &str, used: u64) {
        if self.model.as_deref() != Some(model) {
            self.window = Some(context_window(model));
            self.model = Some(model.to_owned());
        }
        self.used = Some(used);
    }

    /// A turn ended, and its result says what window Claude Code works
    /// with for the model that answered.
    fn finished(&mut self, result: &TurnResult) {
        if let Some(model) = &self.model
            && let Some(window) = result.context_window(model)
        {
            self.window = Some(window);
        }
    }

    /// Claude Code compacted the conversation down to what `compaction`
    /// says is left.
    fn compacted(&mut self, compaction: Compaction) {
        self.used = compaction.after;
    }
}

impl Actor {
    /// Claude answered: the answer says how much of the window the
    /// conversation takes now. Only the Task's own answers count, not a
    /// subagent's, whose conversation is its own.
    pub(super) fn measure_answer(&mut self, message: &AssistantMessage) {
        if message.parent_tool_use_id.is_some() {
            return;
        }
        let Some(used) = message.context_window_used() else {
            return;
        };
        self.measure(|meter| meter.answered(&message.message.model, used));
    }

    /// A turn ended: its result says how large the window is.
    pub(super) fn measure_result(&mut self, result: &TurnResult) {
        self.measure(|meter| meter.finished(result));
    }

    /// A compaction ended: the conversation takes what it left.
    pub(super) fn measure_compaction(&mut self, message: &SystemMessage) {
        if let Some(compaction) = message.compaction() {
            self.measure(|meter| meter.compacted(compaction));
        }
    }

    /// Changes the reading and tells the Task's subscribers if it moved.
    fn measure(&mut self, change: impl FnOnce(&mut ContextWindowMeter)) {
        let before = self.context_window.usage();
        change(&mut self.context_window);
        let context_window = self.context_window.usage();
        if context_window != before {
            self.broadcast(&Update::ContextWindowChanged { context_window });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Compaction, ContextWindowMeter, ContextWindowUsage};

    #[test]
    fn a_meter_has_no_reading_until_claude_answers() {
        assert_eq!(ContextWindowMeter::default().usage(), None);
    }

    #[test]
    fn an_answer_reads_against_the_window_its_model_is_known_by() {
        let mut meter = ContextWindowMeter::default();

        meter.answered("claude-opus-5-5", 714_800);

        assert_eq!(
            meter.usage(),
            Some(ContextWindowUsage {
                used: 714_800,
                window: 1_000_000,
            })
        );
    }

    #[test]
    fn a_compaction_drops_the_reading_to_what_it_left() {
        let mut meter = ContextWindowMeter::default();
        meter.answered("claude-haiku-4-5-20251001", 48_396);

        meter.compacted(Compaction {
            before: Some(48_396),
            after: Some(19_848),
        });

        assert_eq!(
            meter.usage(),
            Some(ContextWindowUsage {
                used: 19_848,
                window: 200_000,
            })
        );
    }

    #[test]
    fn a_compaction_that_says_nothing_leaves_no_reading_until_the_next_answer() {
        let mut meter = ContextWindowMeter::default();
        meter.answered("claude-haiku-4-5-20251001", 48_396);

        meter.compacted(Compaction {
            before: None,
            after: None,
        });
        assert_eq!(meter.usage(), None);

        meter.answered("claude-haiku-4-5-20251001", 21_000);
        assert_eq!(meter.usage().map(|usage| usage.used), Some(21_000));
    }

    #[test]
    fn switching_models_reads_against_the_new_models_window() {
        let mut meter = ContextWindowMeter::default();
        meter.answered("claude-haiku-4-5-20251001", 30_000);

        meter.answered("claude-opus-5-5", 31_000);

        assert_eq!(meter.usage().map(|usage| usage.window), Some(1_000_000));
    }
}
