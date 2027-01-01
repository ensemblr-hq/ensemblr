//! Why a turn, or the work of an agent, failed: the sentence every reader of
//! the history gets, and beside it the cause that tells a client what helps
//! (ADR 0327).

use concierge_core::{FailureCause, TurnFailure};
use concierge_event::TaskActivity;
use ensemblr_harness::HarnessFailure;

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

/// What a Harness said of why its turn is failing, kept until the turn's
/// result says whether it did.
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// The first failure its driver sorted.
    failure: Option<HarnessFailure>,
    /// What its messages that stand in for an answer said. The failure says
    /// the same, so history gets them only when the turn didn't fail.
    instead_of_answers: Vec<TaskActivity>,
}

impl Heard {
    /// Takes in `failure`. The first one holds; a later one can only add the
    /// HTTP status the first came without.
    pub(crate) fn failure(&mut self, failure: HarnessFailure) {
        match &mut self.failure {
            Some(first) => first.http_status = first.http_status.or(failure.http_status),
            None => self.failure = Some(failure),
        }
    }

    /// Keeps `activities`, a message that says what went wrong in an answer's
    /// place, out of the history for now.
    pub(crate) fn instead_of_answer(&mut self, activities: Vec<TaskActivity>) {
        self.instead_of_answers.extend(activities);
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
                failure.text.as_deref().unwrap_or(&message),
            )
            .with_status(failure.http_status),
            None => otherwise,
        };
        Failed { message, cause }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{FailureCause, TurnFailure};
    use ensemblr_harness::{FailureKind, HarnessFailure};

    use super::{Failed, Heard};

    /// A failure of `kind` that said `text`, with the HTTP status `status`.
    fn failure(kind: FailureKind, text: &str, status: Option<u16>) -> HarnessFailure {
        HarnessFailure {
            kind,
            text: Some(text.to_owned()),
            http_status: status,
        }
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
