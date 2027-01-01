//! Why a turn, or the work of an agent, failed: how the log keeps it
//! (ADR 0327).

use concierge_core::{CancelledBy, FailureCause, Limit, TurnFailure};
use serde::{Deserialize, Serialize};

/// A [`FailureCause`] beside the sentence an older Concierge shows. The
/// event it is in kept its kind and its text, so that version reads past
/// this.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredFailureCause {
    failure: StoredTurnFailure,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    http_status: Option<u16>,
}

/// A [`TurnFailure`]. A code a newer Concierge wrote reads as
/// [`StoredTurnFailure::Unknown`], which is a failure like any other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum StoredTurnFailure {
    RateLimit {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resets_at: Option<i64>,
    },
    Refusal,
    Crash {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exit: Option<i32>,
    },
    Disconnected,
    Billing,
    Interrupted,
    NotSignedIn,
    Other,
    AccountBlocked,
    ProviderUnavailable,
    InvalidRequest,
    ModelUnavailable,
    ContextFull,
    LimitReached {
        limit: StoredLimit,
    },
    Cancelled {
        by: StoredCancelledBy,
    },
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredLimit {
    Output,
    Turns,
    Spend,
    Attempts,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoredCancelledBy {
    Harness,
    Hook,
    #[serde(other)]
    Unknown,
}

impl StoredFailureCause {
    /// `cause` as the log keeps it.
    pub(super) fn from_cause(cause: &FailureCause) -> Self {
        Self {
            failure: StoredTurnFailure::from_failure(cause.failure),
            detail: cause.detail.clone(),
            http_status: cause.http_status,
        }
    }

    /// The cause this stands for. Another Machine may have written it, so its
    /// detail is bounded and stripped of terminal controls again.
    pub(super) fn to_cause(&self) -> FailureCause {
        let detail = self.detail.as_deref().unwrap_or_default();
        FailureCause::said(self.failure.to_failure(), detail).with_status(self.http_status)
    }
}

impl StoredLimit {
    /// `limit` as the log spells it.
    const fn from_limit(limit: Limit) -> Self {
        match limit {
            Limit::Output => Self::Output,
            Limit::Turns => Self::Turns,
            Limit::Spend => Self::Spend,
            Limit::Attempts => Self::Attempts,
        }
    }

    /// The failure of a turn that reached this limit; one this version doesn't
    /// know is [`TurnFailure::Other`].
    const fn to_failure(self) -> TurnFailure {
        let limit = match self {
            Self::Output => Limit::Output,
            Self::Turns => Limit::Turns,
            Self::Spend => Limit::Spend,
            Self::Attempts => Limit::Attempts,
            Self::Unknown => return TurnFailure::Other,
        };
        TurnFailure::LimitReached { limit }
    }
}

impl StoredCancelledBy {
    /// `by` as the log spells it.
    const fn from_cancelled_by(by: CancelledBy) -> Self {
        match by {
            CancelledBy::Harness => Self::Harness,
            CancelledBy::Hook => Self::Hook,
        }
    }

    /// The failure of a turn this cancelled; what this version doesn't know is
    /// [`TurnFailure::Other`].
    const fn to_failure(self) -> TurnFailure {
        let by = match self {
            Self::Harness => CancelledBy::Harness,
            Self::Hook => CancelledBy::Hook,
            Self::Unknown => return TurnFailure::Other,
        };
        TurnFailure::Cancelled { by }
    }
}

impl StoredTurnFailure {
    /// `failure` as the log spells it.
    const fn from_failure(failure: TurnFailure) -> Self {
        match failure {
            TurnFailure::RateLimit { resets_at } => Self::RateLimit { resets_at },
            TurnFailure::Refusal => Self::Refusal,
            TurnFailure::Crash { exit } => Self::Crash { exit },
            TurnFailure::Disconnected => Self::Disconnected,
            TurnFailure::Billing => Self::Billing,
            TurnFailure::Interrupted => Self::Interrupted,
            TurnFailure::NotSignedIn => Self::NotSignedIn,
            TurnFailure::Other => Self::Other,
            TurnFailure::AccountBlocked => Self::AccountBlocked,
            TurnFailure::ProviderUnavailable => Self::ProviderUnavailable,
            TurnFailure::InvalidRequest => Self::InvalidRequest,
            TurnFailure::ModelUnavailable => Self::ModelUnavailable,
            TurnFailure::ContextFull => Self::ContextFull,
            TurnFailure::LimitReached { limit } => Self::LimitReached {
                limit: StoredLimit::from_limit(limit),
            },
            TurnFailure::Cancelled { by } => Self::Cancelled {
                by: StoredCancelledBy::from_cancelled_by(by),
            },
        }
    }

    /// The failure this stands for; one this version doesn't know is
    /// [`TurnFailure::Other`].
    const fn to_failure(self) -> TurnFailure {
        match self {
            Self::RateLimit { resets_at } => TurnFailure::RateLimit { resets_at },
            Self::Refusal => TurnFailure::Refusal,
            Self::Crash { exit } => TurnFailure::Crash { exit },
            Self::Disconnected => TurnFailure::Disconnected,
            Self::Billing => TurnFailure::Billing,
            Self::Interrupted => TurnFailure::Interrupted,
            Self::NotSignedIn => TurnFailure::NotSignedIn,
            Self::AccountBlocked => TurnFailure::AccountBlocked,
            Self::ProviderUnavailable => TurnFailure::ProviderUnavailable,
            Self::InvalidRequest => TurnFailure::InvalidRequest,
            Self::ModelUnavailable => TurnFailure::ModelUnavailable,
            Self::ContextFull => TurnFailure::ContextFull,
            Self::LimitReached { limit } => limit.to_failure(),
            Self::Cancelled { by } => by.to_failure(),
            Self::Other | Self::Unknown => TurnFailure::Other,
        }
    }
}

#[cfg(test)]
mod tests {
    use concierge_core::{CancelledBy, FailureCause, Limit, TaskId, TurnFailure};
    use uuid::Uuid;

    use crate::codec::{StoredEvent, from_json, to_json};
    use crate::event::{Event, TaskActivity};

    /// The most bytes of a detail that are kept.
    const DETAIL_MAX: usize = 4 * 1024;

    /// A failed turn's notice with `cause`.
    fn notice(cause: Option<FailureCause>) -> Event {
        Event::Activity(TaskActivity::Notice {
            task: TaskId::from_uuid(Uuid::from_u128(1)),
            text: "The turn failed: 401 Unauthorized".to_owned(),
            remedy: None,
            cause,
        })
    }

    /// `event` as the log writes it.
    fn json_of(event: &Event) -> String {
        to_json(&StoredEvent::from_event(event)).unwrap()
    }

    /// The event `json` reads as.
    fn read(json: &str) -> Event {
        from_json::<StoredEvent>(json)
            .unwrap()
            .to_event()
            .unwrap()
            .unwrap()
    }

    #[test]
    fn every_failure_survives_a_round_trip_through_json() {
        let limits = [Limit::Output, Limit::Turns, Limit::Spend, Limit::Attempts]
            .map(|limit| TurnFailure::LimitReached { limit });
        let cancels =
            [CancelledBy::Harness, CancelledBy::Hook].map(|by| TurnFailure::Cancelled { by });
        let failures = [
            TurnFailure::RateLimit {
                resets_at: Some(1_792_000_100_000),
            },
            TurnFailure::RateLimit { resets_at: None },
            TurnFailure::Refusal,
            TurnFailure::Crash { exit: Some(101) },
            TurnFailure::Crash { exit: None },
            TurnFailure::Disconnected,
            TurnFailure::Billing,
            TurnFailure::Interrupted,
            TurnFailure::NotSignedIn,
            TurnFailure::Other,
            TurnFailure::AccountBlocked,
            TurnFailure::ProviderUnavailable,
            TurnFailure::InvalidRequest,
            TurnFailure::ModelUnavailable,
            TurnFailure::ContextFull,
        ];
        for failure in failures.into_iter().chain(limits).chain(cancels) {
            let event = notice(Some(
                FailureCause::said(failure, "what it said").with_status(Some(503)),
            ));

            assert_eq!(read(&json_of(&event)), event);
        }
    }

    #[test]
    fn a_failure_from_a_newer_concierge_is_a_general_one_with_its_words() {
        let known = json_of(&notice(Some(FailureCause::said(
            TurnFailure::LimitReached {
                limit: Limit::Turns,
            },
            "what it said",
        ))));
        for newer in [
            known.replace(r#""code":"limit_reached""#, r#""code":"out_of_luck""#),
            known.replace(r#""limit":"turns""#, r#""limit":"patience""#),
        ] {
            assert_ne!(newer, known);
            assert_eq!(
                read(&newer),
                notice(Some(FailureCause::said(TurnFailure::Other, "what it said")))
            );
        }
    }

    /// Another Machine's event is bounded here too, whatever wrote it.
    #[test]
    fn a_detail_from_another_machine_is_bounded_and_plain_again() {
        let short = json_of(&notice(Some(FailureCause::said(TurnFailure::Other, "it"))));
        let long = format!("\\u001b[31m{}", "x".repeat(2 * DETAIL_MAX));
        let read = read(&short.replace(r#""detail":"it""#, &format!(r#""detail":"{long}""#)));

        assert_eq!(
            read,
            notice(Some(FailureCause::said(
                TurnFailure::Other,
                &"x".repeat(DETAIL_MAX)
            )))
        );
    }

    /// What an older Concierge reads is the event without the cause, which it
    /// skips as a field it doesn't know.
    #[test]
    fn the_cause_is_all_that_a_failures_json_adds() {
        let cause = FailureCause::bare(TurnFailure::NotSignedIn);
        let with = json_of(&notice(Some(cause)));
        let added = r#","cause":{"failure":{"code":"not_signed_in"}}"#;

        assert!(with.contains(added), "{with}");
        assert_eq!(with.replace(added, ""), json_of(&notice(None)));
    }
}
