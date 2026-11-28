//! The Continue at reset switch of a rate-limit row (phase 23): whether it
//! shows, whether it is on and who armed it. The daemon owns the arming;
//! this reads `SessionSummary.continue_at`.

use ensemblr_client::ContinueAt;
use ensemblr_core::failure::ContinueBy;
use ensemblr_core::timeline::TurnFailure;

/// What a rate-limit row's Continue at reset switch shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ContinueRow {
    /// The reset is known, so the switch shows.
    pub(crate) shown: bool,
    /// A continue is armed: the switch is on.
    pub(crate) on: bool,
    /// Who armed it, for the line under the countdown.
    pub(crate) by: Option<ContinueBy>,
    /// When it sends, in milliseconds since the Unix epoch.
    pub(crate) at: Option<i64>,
}

/// The switch for the row of `failure`, `armed` the Session's armed
/// continue. Only a rate limit with a known reset has one.
pub(crate) const fn continue_row(failure: TurnFailure, armed: Option<ContinueAt>) -> ContinueRow {
    let shown = matches!(failure, TurnFailure::RateLimit { resets_at: Some(_) });
    match (shown, armed) {
        (true, Some(armed)) => ContinueRow {
            shown,
            on: true,
            by: Some(armed.by),
            at: Some(armed.at),
        },
        _ => ContinueRow {
            shown,
            on: false,
            by: None,
            at: None,
        },
    }
}

/// The tail of the countdown line while a continue is armed, `time` the
/// clock time it sends at; `None` while it isn't.
pub(crate) fn armed_line(row: ContinueRow, time: &str) -> Option<String> {
    use crate::strings::chat::problems::{afk_continues_at, continues_at};
    match row.by? {
        ContinueBy::User => Some(continues_at(time)),
        ContinueBy::Afk => Some(afk_continues_at(time)),
    }
}

/// The words under a prompt the daemon sent at the reset, by who armed it.
pub(crate) const fn sent_note(by: ContinueBy) -> &'static str {
    match by {
        ContinueBy::User => crate::strings::chat::problems::SENT_AT_RESET,
        ContinueBy::Afk => crate::strings::chat::problems::SENT_BY_AFK,
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::ContinueAt;
    use ensemblr_core::failure::{ContinueBy, Limit};
    use ensemblr_core::timeline::TurnFailure;

    use super::{armed_line, continue_row, sent_note};

    const KNOWN: TurnFailure = TurnFailure::RateLimit {
        resets_at: Some(1_792_000_100_000),
    };

    #[test]
    fn only_a_rate_limit_with_a_known_reset_has_the_switch() {
        assert!(continue_row(KNOWN, None).shown);
        for failure in [
            TurnFailure::RateLimit { resets_at: None },
            TurnFailure::Billing,
            TurnFailure::LimitReached {
                limit: Limit::Turns,
            },
            TurnFailure::Other,
        ] {
            assert!(!continue_row(failure, None).shown, "{failure:?}");
        }
    }

    #[test]
    fn an_armed_continue_turns_the_switch_on_and_says_who() {
        let off = continue_row(KNOWN, None);
        assert!(!off.on);
        assert_eq!(armed_line(off, "14:05"), None);
        for (by, line) in [
            (ContinueBy::User, "continues at 14:05"),
            (ContinueBy::Afk, "AFK continues at 14:05"),
        ] {
            let row = continue_row(KNOWN, Some(ContinueAt { at: 5, by }));
            assert!(row.on);
            assert_eq!(row.at, Some(5));
            assert_eq!(armed_line(row, "14:05").as_deref(), Some(line));
        }
    }

    #[test]
    fn a_sent_prompt_says_who_armed_it() {
        assert_eq!(sent_note(ContinueBy::User), "Sent at the reset");
        assert_eq!(sent_note(ContinueBy::Afk), "Sent by AFK at the reset");
    }
}
