//! The words of a Session's live status (phase 23): the activity strip's
//! status trigger and its popover, and of the composer strip's refused
//! change.

use ensemblr_client::LiveStatus;
use ensemblr_core::HarnessId;

use crate::strings::sidebar::harness;

/// The trigger of a compaction.
pub(crate) const COMPACTING: &str = "Compacting…";

/// The popover's title while the Harness retries.
pub(crate) const RETRYING_TITLE: &str = "Retrying";
/// The popover's title while the Harness compacts.
pub(crate) const COMPACTING_TITLE: &str = "Compacting";
/// The popover's title while the Harness is silent.
pub(crate) const UNRESPONSIVE_TITLE: &str = "Not responding";

/// The retry's next attempt row.
pub(crate) const NEXT_ATTEMPT: &str = "Next attempt";
/// The last error's row.
pub(crate) const LAST_ERROR: &str = "Last error";
/// The row of how long the Harness has been silent.
pub(crate) const SILENT_FOR: &str = "Silent for";

/// The Stop button on the Not responding popover.
pub(crate) const STOP: &str = "Stop";
/// Its tooltip.
pub(crate) const STOP_TIP: &str = "Stop the turn. The Session stays as it is.";

/// The composer strip's button after a refused model change.
pub(crate) const PICK_ANOTHER_MODEL: &str = "Pick another model";
/// Its tooltip.
pub(crate) const PICK_ANOTHER_MODEL_TIP: &str = "Open the model picker.";

/// A count of milliseconds as `m:ss`, never below zero.
pub(crate) fn clock(ms: i64) -> String {
    let seconds = ms.max(0) / 1_000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Whole minutes in `ms`, at least one: "3 min".
pub(crate) fn minutes(ms: i64) -> String {
    format!("{} min", (ms.max(0) / 60_000).max(1))
}

/// "Retrying 2 of 10", "Retrying 2" or "Retrying", by what the Harness
/// told.
pub(crate) fn retrying(attempt: Option<u32>, max_attempts: Option<u32>) -> String {
    match (attempt, max_attempts) {
        (Some(attempt), Some(max)) => format!("Retrying {attempt} of {max}"),
        (Some(attempt), None) => format!("Retrying {attempt}"),
        _ => "Retrying".to_owned(),
    }
}

/// The strip trigger's line for `status` at `now` (milliseconds since the
/// Unix epoch): "Retrying 2 of 10 · 0:08", "Compacting…" or "Not
/// responding · 3 min". `countdown` false drops the part after the dot,
/// which a narrow strip does before the goal truncates.
pub(crate) fn status_label(status: &LiveStatus, now: i64, countdown: bool) -> String {
    let (head, tail) = match status {
        LiveStatus::Retrying {
            attempt,
            max_attempts,
            next_at,
            ..
        } => (
            retrying(*attempt, *max_attempts),
            next_at.map(|at| clock(at - now)),
        ),
        LiveStatus::Compacting => return COMPACTING.to_owned(),
        LiveStatus::Unresponsive { since } => {
            (UNRESPONSIVE_TITLE.to_owned(), Some(minutes(now - since)))
        }
    };
    match tail.filter(|_| countdown) {
        Some(tail) => format!("{head} · {tail}"),
        None => head,
    }
}

/// The trigger's tooltip.
pub(crate) const fn status_tip(status: &LiveStatus) -> &'static str {
    match status {
        LiveStatus::Retrying { .. } => "The Harness is trying the request again by itself.",
        LiveStatus::Compacting => "The Harness is shortening its context to carry on.",
        LiveStatus::Unresponsive { .. } => {
            "The Harness has said nothing for a while. Stop or restart it."
        }
    }
}

/// The popover's explanation of `status`.
pub(crate) const fn status_body(status: &LiveStatus) -> &'static str {
    match status {
        LiveStatus::Retrying { .. } => {
            "The request failed and the Harness is trying again by itself. Nothing is lost."
        }
        LiveStatus::Compacting => {
            "The Harness is summarising the conversation so the turn can carry on."
        }
        LiveStatus::Unresponsive { .. } => {
            "No word from the Harness for three minutes while a turn runs. It may be \
             stuck. Ensemblr won't act by itself."
        }
    }
}

/// The Restart button on the Not responding popover.
pub(crate) fn restart(agent: Option<HarnessId>) -> String {
    agent.map_or_else(
        || "Restart".to_owned(),
        |agent| format!("Restart {}", harness(agent)),
    )
}

/// The Restart button's tooltip.
pub(crate) const RESTART_TIP: &str =
    "End the Harness's process. Your next message starts it again where it left off.";

#[cfg(test)]
mod tests {
    use ensemblr_client::LiveStatus;

    use super::{clock, minutes, status_label};

    #[test]
    fn a_retry_says_its_attempt_and_counts_down_when_there_is_room() {
        let retrying = LiveStatus::Retrying {
            attempt: Some(2),
            max_attempts: Some(10),
            next_at: Some(8_000),
            detail: None,
        };
        assert_eq!(status_label(&retrying, 0, true), "Retrying 2 of 10 · 0:08");
        assert_eq!(status_label(&retrying, 0, false), "Retrying 2 of 10");
    }

    #[test]
    fn a_retry_that_knows_nothing_says_only_retrying() {
        let bare = LiveStatus::Retrying {
            attempt: None,
            max_attempts: None,
            next_at: None,
            detail: None,
        };
        assert_eq!(status_label(&bare, 0, true), "Retrying");
    }

    #[test]
    fn silence_counts_whole_minutes_and_compaction_is_one_word() {
        let silent = LiveStatus::Unresponsive { since: 0 };
        assert_eq!(
            status_label(&silent, 180_000, true),
            "Not responding · 3 min"
        );
        assert_eq!(
            status_label(&LiveStatus::Compacting, 0, true),
            "Compacting…"
        );
        assert_eq!(minutes(10), "1 min");
        assert_eq!(clock(-5), "0:00");
        assert_eq!(clock(65_000), "1:05");
    }
}
