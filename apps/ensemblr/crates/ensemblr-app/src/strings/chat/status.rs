//! The words of a Session's live status (phase 23): the activity strip's
//! status trigger and its popover, and of the composer strip's refused
//! change.

use ensemblr_client::LiveStatus;
use ensemblr_core::HarnessId;
use ensemblr_lang::Msg;

use crate::strings::sidebar::harness;
use crate::strings::{msg, tr, tr_with};

/// The trigger of a compaction.
pub(crate) const COMPACTING: Msg = msg("chat-status-compacting");

/// The popover's title while the Harness retries.
pub(crate) const RETRYING_TITLE: Msg = msg("chat-status-retrying-title");
/// The popover's title while the Harness compacts.
pub(crate) const COMPACTING_TITLE: Msg = msg("chat-status-compacting-title");
/// The popover's title while the Harness is silent.
pub(crate) const UNRESPONSIVE_TITLE: Msg = msg("chat-status-unresponsive-title");

/// The retry's next attempt row.
pub(crate) const NEXT_ATTEMPT: Msg = msg("chat-status-next-attempt");
/// The last error's row.
pub(crate) const LAST_ERROR: Msg = msg("chat-status-last-error");
/// The row of how long the Harness has been silent.
pub(crate) const SILENT_FOR: Msg = msg("chat-status-silent-for");

/// The Stop button on the Not responding popover.
pub(crate) const STOP: Msg = msg("chat-status-stop");
/// The line under Stop: what it does, naming the Session's Harness `agent`
/// ("The Harness" when unknown).
pub(crate) fn stop_line(agent: Option<HarnessId>) -> String {
    tr_with("chat-status-stop-line", &[("agent", named(agent).into())])
}

/// The composer strip's button after a refused model change.
pub(crate) const PICK_ANOTHER_MODEL: Msg = msg("chat-status-pick-another-model");
/// Its tooltip.
pub(crate) const PICK_ANOTHER_MODEL_TIP: Msg = msg("chat-status-pick-another-model-tip");

/// A count of milliseconds as `m:ss`, never below zero.
pub(crate) fn clock(ms: i64) -> String {
    let seconds = ms.max(0) / 1_000;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Whole minutes in `ms`, at least one: "3 min".
pub(crate) fn minutes(ms: i64) -> String {
    tr_with(
        "chat-status-minutes",
        &[("count", (ms.max(0) / 60_000).max(1).into())],
    )
}

/// "Retrying 2 of 10", "Retrying 2" or "Retrying", by what the Harness
/// told.
pub(crate) fn retrying(attempt: Option<u32>, max_attempts: Option<u32>) -> String {
    match (attempt, max_attempts) {
        (Some(attempt), Some(max)) => tr_with(
            "chat-status-retrying-of",
            &[("attempt", attempt.into()), ("max", max.into())],
        ),
        (Some(attempt), None) => tr_with(
            "chat-status-retrying-attempt",
            &[("attempt", attempt.into())],
        ),
        _ => tr("chat-status-retrying-title").to_owned(),
    }
}

/// The strip trigger's line for `status` at `now` (milliseconds since the
/// Unix epoch): "Retrying 2 of 10 · next in 0:08", "Compacting…" or "Not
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
            next_at.map(|at| tr_with("chat-status-next-in", &[("clock", clock(at - now).into())])),
        ),
        LiveStatus::Compacting => return COMPACTING.get().to_owned(),
        LiveStatus::Unresponsive { since } => (
            UNRESPONSIVE_TITLE.get().to_owned(),
            Some(minutes(now - since)),
        ),
    };
    match tail.filter(|_| countdown) {
        Some(tail) => tr_with(
            "chat-status-with-tail",
            &[("head", head.into()), ("tail", tail.into())],
        ),
        None => head,
    }
}

/// The Harness's name for a sentence, "The Harness" when the Session's isn't
/// known.
fn named(agent: Option<HarnessId>) -> String {
    agent
        .map_or(tr("chat-status-the-harness"), harness)
        .to_owned()
}

/// The trigger's tooltip, naming the Session's Harness `agent`.
pub(crate) fn status_tip(status: &LiveStatus, agent: Option<HarnessId>) -> String {
    let name = named(agent);
    match status {
        LiveStatus::Retrying { .. } => {
            tr_with("chat-status-tip-retrying", &[("name", name.into())])
        }
        LiveStatus::Compacting => tr_with("chat-status-tip-compacting", &[("name", name.into())]),
        LiveStatus::Unresponsive { .. } => {
            tr_with("chat-status-tip-unresponsive", &[("name", name.into())])
        }
    }
}

/// The popover's explanation of `status`, naming the Harness `agent`.
pub(crate) fn status_body(status: &LiveStatus, agent: Option<HarnessId>) -> String {
    let name = named(agent);
    match status {
        LiveStatus::Retrying { .. } => {
            tr_with("chat-status-body-retrying", &[("name", name.into())])
        }
        LiveStatus::Compacting => tr_with("chat-status-body-compacting", &[("name", name.into())]),
        LiveStatus::Unresponsive { .. } => {
            tr_with("chat-status-body-unresponsive", &[("name", name.into())])
        }
    }
}

/// The Restart button on the Not responding popover.
pub(crate) fn restart(agent: Option<HarnessId>) -> String {
    agent.map_or_else(
        || tr("chat-status-restart").to_owned(),
        |agent| {
            tr_with(
                "chat-status-restart-named",
                &[("name", harness(agent).into())],
            )
        },
    )
}

/// The line under Restart: what it does.
pub(crate) const RESTART_LINE: Msg = msg("chat-status-restart-line");

#[cfg(test)]
mod tests {
    use ensemblr_client::LiveStatus;

    use ensemblr_core::HarnessId;

    use super::{clock, minutes, status_body, status_label, status_tip};

    #[test]
    fn a_retry_says_its_attempt_and_counts_down_when_there_is_room() {
        let retrying = LiveStatus::Retrying {
            attempt: Some(2),
            max_attempts: Some(10),
            next_at: Some(8_000),
            detail: None,
        };
        assert_eq!(
            status_label(&retrying, 0, true),
            "Retrying 2 of 10 · next in 0:08"
        );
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

    #[test]
    fn the_status_words_name_the_sessions_harness() {
        let retrying = LiveStatus::Retrying {
            attempt: None,
            max_attempts: None,
            next_at: None,
            detail: None,
        };
        assert!(
            status_body(&retrying, Some(HarnessId::ClaudeCode)).contains("Claude Code is trying")
        );
        assert!(status_tip(&retrying, None).starts_with("The Harness is trying"));
    }
}
