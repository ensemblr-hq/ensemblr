//! Why a turn, or the work of an agent, failed: the sentence every reader of
//! the history gets, and beside it the cause that tells a client what helps
//! (ADR 0327).

use concierge_core::{FailureCause, TurnFailure};
use concierge_event::TaskActivity;
use ensemblr_harness::{
    AssistantMessage, FailureKind, HarnessFailure, LimitKind, ResultSubtype, TurnResult, plain_text,
};

/// A failure as it goes into the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failed {
    /// What went wrong, for whoever reads text: the agent that started an
    /// agent, the `concierge` CLI, a Published copy, an older Concierge.
    pub(crate) message: String,
    /// What went wrong as a code, and what the Harness said of it.
    pub(crate) cause: FailureCause,
}

impl Failed {
    /// A failure the Harness said `message` of, sorted as `failure`.
    pub(crate) fn said(failure: TurnFailure, message: String) -> Self {
        Self {
            cause: FailureCause::said(failure, &message),
            message,
        }
    }
}

impl From<String> for Failed {
    /// A failure Concierge words itself: `message` says what to do, so it has
    /// no detail and a client shows the message as it is.
    fn from(message: String) -> Self {
        Self {
            message,
            cause: FailureCause::bare(TurnFailure::Other),
        }
    }
}

/// The stop reason of a message that says the model refused.
const REFUSAL: &str = "refusal";

/// What a Harness said of why its turn is failing, kept until it goes on or the
/// turn's result says whether it failed.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// The failure its driver sorted.
    failure: Option<HarnessFailure>,
    /// What its messages that stand in for an answer said. The failure says
    /// the same, so history gets them only when the turn didn't fail.
    instead_of_answers: Vec<TaskActivity>,
    /// Whether it did any of the turn's work.
    worked: bool,
}

impl Heard {
    /// Takes in `failure`. The first one holds, and a later one can only add
    /// the words and the HTTP status the first came without. An account limit that came after
    /// work is the exception: a later failure that says more takes its place, as
    /// a full context window does, which continuing wouldn't get past.
    pub(crate) fn failure(&mut self, failure: HarnessFailure) {
        match &mut self.failure {
            Some(first)
                if self.worked
                    && is_account_limit(first.kind)
                    && failure.kind != FailureKind::Other
                    && !is_account_limit(failure.kind) =>
            {
                *first = failure;
            }
            Some(first) => {
                first.http_status = first.http_status.or(failure.http_status);
                first.text = first.text.take().or(failure.text);
            }
            None => self.failure = Some(failure),
        }
    }

    /// Takes in `message`, the Harness's own and not a Subagent's, which the
    /// history would get as `activities`. Returns what it gets now.
    ///
    /// A message that says what went wrong in an answer's place waits. Any other
    /// shows that the Harness got past what it said before, so that goes in
    /// first and no longer says why the turn failed. One in which the model
    /// refuses is the failure's own words, so the failure holds.
    pub(crate) fn wrote(
        &mut self,
        message: &AssistantMessage,
        activities: Vec<TaskActivity>,
    ) -> Vec<TaskActivity> {
        if message.error.is_some() {
            self.instead_of_answers.extend(activities);
            return Vec::new();
        }
        if message.message.stop_reason.as_deref() == Some(REFUSAL) {
            return activities;
        }
        self.worked = true;
        self.failure = None;
        std::mem::take(&mut self.instead_of_answers)
            .into_iter()
            .chain(activities)
            .collect()
    }

    /// How the turn of `agent` ended, by its `result`: what its messages said
    /// that the history still lacks.
    ///
    /// # Errors
    ///
    /// Why it failed. The result needn't call itself an error for that: Claude
    /// Code ends a turn whose context window is full, or that a hook stopped,
    /// like one that went well, and only the driver's failure tells them apart.
    pub(crate) fn finish(
        &mut self,
        result: &TurnResult,
        agent: &str,
    ) -> Result<Vec<TaskActivity>, Failed> {
        let is_error = result.is_error || result.subtype.is_error();
        if self.failure.is_none() && !is_error {
            return Ok(self.recovered());
        }
        let is_answered = self.came_after_an_answer(result);
        if is_answered
            && let Some(failure) = &mut self.failure
            && failure.text == result.result
        {
            failure.text = None;
        }
        let words = self
            .failure
            .as_ref()
            .and_then(|failure| failure.text.as_deref());
        let message = match words {
            Some(words) if is_answered || !is_error || !says_why(result) => plain_text(words),
            _ if is_error && !is_answered => describe_result(result, agent),
            _ => format!("{agent} ended the turn early."),
        };
        let otherwise = FailureCause::said(TurnFailure::Other, &message);
        Err(self.settle(message, otherwise))
    }

    /// Whether the turn was cut short after the answer in `result`, which the
    /// history has: that text then isn't why it failed. An answer cut off at the
    /// output limit has the error in its place, as does one whose error message
    /// waits here.
    fn came_after_an_answer(&self, result: &TurnResult) -> bool {
        let is_cut_short = self.failure.as_ref().is_some_and(|failure| {
            matches!(
                failure.kind,
                FailureKind::Cancelled { .. }
                    | FailureKind::Limit(LimitKind::Turns | LimitKind::Spend | LimitKind::Attempts)
            )
        });
        is_cut_short
            && self.instead_of_answers.is_empty()
            && result.errors.is_empty()
            && says_why(result)
    }

    /// The turn didn't fail after all. Returns what its messages said, for the
    /// history.
    pub(crate) fn recovered(&mut self) -> Vec<TaskActivity> {
        std::mem::take(self).instead_of_answers
    }

    /// The turn failed, which `message` says: as the driver sorted it, or as
    /// `otherwise` when the driver didn't.
    pub(crate) fn settle(&mut self, message: String, otherwise: FailureCause) -> Failed {
        let cause = match std::mem::take(self).failure {
            Some(failure) => FailureCause::said(
                failure.kind.into(),
                failure.text.as_deref().unwrap_or_default(),
            )
            .with_status(failure.http_status),
            None => otherwise,
        };
        Failed { message, cause }
    }
}

/// Why `agent`'s turn failed, as its result says.
fn describe_result(result: &TurnResult, agent: &str) -> String {
    if !result.errors.is_empty() {
        return plain_text(&result.errors.join("; "));
    }
    match (result.result.as_deref(), &result.subtype) {
        (Some(text), _) if !text.trim().is_empty() => plain_text(text),
        (_, ResultSubtype::ErrorMaxTurns) => format!("{agent} took as many steps as it may."),
        (_, ResultSubtype::ErrorMaxBudgetUsd) => format!("{agent} reached its spending limit."),
        _ => format!("{agent} stopped with an error. Send a message to try again."),
    }
}

/// Whether `kind` is a limit of the account, which leaves the turn's work as it
/// is.
const fn is_account_limit(kind: FailureKind) -> bool {
    matches!(kind, FailureKind::RateLimit | FailureKind::Billing)
}

/// Whether `result` has words of its own, an error's or an answer's.
fn says_why(result: &TurnResult) -> bool {
    !result.errors.is_empty()
        || result
            .result
            .as_deref()
            .is_some_and(|text| !text.trim().is_empty())
}

/// The answer in `result` that the message of `failed` doesn't give: a turn cut
/// short after its answer still has one for whoever started the agent.
pub(crate) fn answer_beside(failed: &Failed, result: &TurnResult) -> Option<String> {
    result
        .result
        .clone()
        .filter(|answer| result.errors.is_empty() && !answer.trim().is_empty())
        .filter(|answer| plain_text(answer) != plain_text(&failed.message))
}

#[cfg(test)]
mod tests {
    use concierge_core::{FailureCause, TaskId, TurnFailure};
    use concierge_event::TaskActivity;
    use ensemblr_harness::{AssistantMessage, FailureKind, HarnessFailure, LimitKind, TurnResult};
    use serde_json::{Value, json};
    use uuid::Uuid;

    use super::{Failed, Heard, answer_beside};

    /// A failure of `kind` that said `text`, with the HTTP status `status`.
    fn failure(kind: FailureKind, text: &str, status: Option<u16>) -> HarnessFailure {
        HarnessFailure {
            kind,
            text: Some(text.to_owned()),
            http_status: status,
        }
    }

    /// The Harness's own message `text`, with the fields of `more`.
    fn message(text: &str, more: &Value) -> AssistantMessage {
        let mut frame = json!({
            "message": {"id": "m1", "model": "opus", "content": [{"type": "text", "text": text}]},
            "session_id": "s1",
        });
        for (key, value) in more.as_object().unwrap() {
            if key == "stop_reason" {
                frame["message"][key] = value.clone();
            } else {
                frame[key] = value.clone();
            }
        }
        serde_json::from_value(frame).unwrap()
    }

    /// What the history gets of a message that says `text`.
    fn said(text: &str) -> Vec<TaskActivity> {
        vec![TaskActivity::Notice {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
            text: text.to_owned(),
            remedy: None,
            cause: None,
        }]
    }

    /// A result that calls itself a success and says `text`.
    fn went_well(text: &str) -> TurnResult {
        serde_json::from_value(json!({
            "subtype": "success", "is_error": false, "result": text, "session_id": "s1",
        }))
        .unwrap()
    }

    #[test]
    fn a_harness_that_goes_on_got_past_its_failure_and_what_it_said_comes_first() {
        let mut heard = Heard::default();
        heard.failure(failure(FailureKind::RateLimit, "429", None));
        let error = message("Rate limited", &json!({"error": "rate_limit"}));
        assert_eq!(heard.wrote(&error, said("Rate limited")), []);

        let recorded = heard.wrote(&message("Here it is.", &json!({})), said("Here it is."));

        assert_eq!(
            recorded,
            [said("Rate limited"), said("Here it is.")].concat()
        );
        let crash = FailureCause::bare(TurnFailure::Crash { exit: Some(1) });
        assert_eq!(
            heard.settle("it stopped".to_owned(), crash.clone()).cause,
            crash
        );
    }

    #[test]
    fn a_refusal_holds_through_the_message_that_says_it() {
        let mut heard = Heard::default();
        heard.failure(failure(
            FailureKind::Refusal,
            "I can't help with that.",
            None,
        ));
        let refusal = message(
            "I can't help with that.",
            &json!({"stop_reason": "refusal"}),
        );

        let recorded = heard.wrote(&refusal, said("I can't help with that."));
        let ended = heard.finish(&went_well("I can't help with that."), "Claude Code");

        assert_eq!(recorded, said("I can't help with that."));
        assert_eq!(ended.unwrap_err().cause.failure, TurnFailure::Refusal);
    }

    #[test]
    fn a_full_context_window_takes_the_place_of_a_limit_that_came_after_work() {
        let limit = || failure(FailureKind::RateLimit, "429", None);
        let full = || failure(FailureKind::ContextFull, "Prompt is too long", None);
        let result = went_well("Prompt is too long");

        let mut worked = Heard::default();
        worked.wrote(&message("Half of it", &json!({})), Vec::new());
        worked.failure(limit());
        worked.failure(full());
        let mut idle = Heard::default();
        idle.failure(limit());
        idle.failure(full());

        let after_work = worked.finish(&result, "Claude Code").unwrap_err();
        let at_once = idle.finish(&result, "Claude Code").unwrap_err();
        assert_eq!(after_work.cause.failure, TurnFailure::ContextFull);
        assert_eq!(
            at_once.cause.failure,
            TurnFailure::RateLimit { resets_at: None }
        );
    }

    #[test]
    fn a_turn_a_hook_stopped_after_its_answer_does_not_give_the_answer_as_the_reason() {
        let mut heard = Heard::default();
        let stopped = FailureKind::Cancelled { by_hook: true };
        heard.failure(failure(stopped, "All done.", None));

        let failed = heard
            .finish(&went_well("All done."), "Claude Code")
            .unwrap_err();

        assert_eq!(failed.message, "Claude Code ended the turn early.");
        assert_eq!(failed.cause, FailureCause::bare(stopped.into()));
    }

    #[test]
    fn a_harness_that_cancels_after_its_answer_still_gives_the_answer() {
        let mut heard = Heard::default();
        heard.failure(HarnessFailure {
            kind: FailureKind::Cancelled { by_hook: false },
            text: None,
            http_status: None,
        });
        let result = TurnResult {
            is_error: true,
            ..went_well("Half of it.")
        };

        let failed = heard.finish(&result, "Codex").unwrap_err();

        assert_eq!(failed.message, "Codex ended the turn early.");
        assert_eq!(
            answer_beside(&failed, &result).as_deref(),
            Some("Half of it.")
        );
    }

    #[test]
    fn an_answer_cut_off_at_the_output_limit_keeps_the_error_in_its_place() {
        let words = "API Error: the response exceeded the output token maximum.";
        let mut heard = Heard::default();
        heard.failure(failure(FailureKind::Limit(LimitKind::Output), words, None));
        heard.wrote(
            &message(words, &json!({"error": "max_output_tokens"})),
            said(words),
        );
        let result = TurnResult {
            is_error: true,
            ..went_well(words)
        };

        let failed = heard.finish(&result, "Claude Code").unwrap_err();

        assert_eq!(failed.message, words);
        assert_eq!(failed.cause.detail.as_deref(), Some(words));
        assert_eq!(answer_beside(&failed, &result), None);
    }

    #[test]
    fn a_result_without_words_leaves_them_to_what_came_before() {
        let mut heard = Heard::default();
        heard.failure(failure(FailureKind::NotSignedIn, "Login expired", None));
        let result = TurnResult {
            is_error: true,
            ..went_well("")
        };

        let failed = heard.finish(&result, "Claude Code").unwrap_err();

        assert_eq!(failed.message, "Login expired");
        assert_eq!(
            failed.cause,
            FailureCause::said(TurnFailure::NotSignedIn, "Login expired")
        );
    }

    #[test]
    fn a_later_failure_says_what_the_first_one_left_out() {
        let mut heard = Heard::default();
        heard.failure(HarnessFailure {
            kind: FailureKind::NotSignedIn,
            text: None,
            http_status: None,
        });
        heard.failure(failure(FailureKind::Other, "token expired", Some(401)));

        let failed = heard.settle(
            "token expired".to_owned(),
            FailureCause::bare(TurnFailure::Other),
        );

        assert_eq!(
            failed.cause,
            FailureCause::said(TurnFailure::NotSignedIn, "token expired").with_status(Some(401))
        );
    }

    #[test]
    fn the_first_failure_holds_and_a_later_one_adds_its_status() {
        let mut heard = Heard::default();
        heard.failure(failure(FailureKind::NotSignedIn, "invalid_grant", None));
        heard.failure(failure(FailureKind::Other, "it ended", Some(400)));

        let failed = heard.settle(
            "it ended".to_owned(),
            FailureCause::bare(TurnFailure::Other),
        );

        assert_eq!(failed.message, "it ended");
        assert_eq!(
            failed.cause,
            FailureCause::said(TurnFailure::NotSignedIn, "invalid_grant").with_status(Some(400))
        );
    }

    #[test]
    fn a_failure_of_one_turn_is_not_the_next_ones() {
        let mut heard = Heard::default();
        heard.failure(failure(FailureKind::RateLimit, "429", None));
        assert_eq!(heard.recovered(), []);

        let otherwise = FailureCause::said(TurnFailure::Other, "it broke");
        let failed = heard.settle("it broke".to_owned(), otherwise.clone());

        assert_eq!(failed.cause, otherwise);
    }

    #[test]
    fn a_sentence_of_concierges_own_is_no_detail() {
        let failed = Failed::from("Install Codex, then restart Concierge.".to_owned());

        assert_eq!(failed.cause, FailureCause::bare(TurnFailure::Other));
    }
}
