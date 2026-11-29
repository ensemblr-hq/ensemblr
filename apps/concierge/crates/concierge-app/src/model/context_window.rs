//! How full a Task's context window is, in the words and numbers the
//! composer's meter shows: a fraction for the ring and the bar, the
//! percentage, and the tokens as `714.8k/1.0M` (ADR 0042).

use concierge_client::ContextWindowUsage;
use concierge_core::Harness;

use crate::words::tr_with;

/// How much of the window the conversation takes, from 0 to 1.
#[must_use]
pub(crate) fn fraction(usage: ContextWindowUsage) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a share between 0 and 1 fits an f32"
    )]
    let share = share(usage) as f32;
    share
}

/// The share of the window used, in whole percent, rounded down so that
/// 100% means full.
#[must_use]
pub(crate) fn percent(usage: ContextWindowUsage) -> u32 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share between 0 and 1, times 100, fits a u32"
    )]
    let percent = (share(usage) * 100.).floor() as u32;
    percent
}

/// Whether the window is mostly full: past 80%, where the shared ring
/// (`ensemblr_ui::context_ring`) changes colour.
#[must_use]
pub(crate) fn is_mostly_full(usage: ContextWindowUsage) -> bool {
    ensemblr_ui::context_ring::is_mostly_full(share(usage))
}

/// The tokens used and the window, as `714.8k/1.0M`.
#[must_use]
pub(crate) fn tokens(usage: ContextWindowUsage) -> String {
    format!("{}/{}", count(usage.used), count(usage.window))
}

/// What the meter says to a screen reader and in its tooltip.
#[must_use]
pub(crate) fn summary(usage: ContextWindowUsage) -> String {
    tr_with(
        "main-window-context-window-full",
        &[("percent", percent(usage).into())],
    )
}

/// `used` over `window`, kept between 0 and 1: a window of 0 is empty, and
/// a conversation over its window is full.
#[must_use]
pub(crate) fn share(usage: ContextWindowUsage) -> f64 {
    if usage.window == 0 {
        return 0.;
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "token counts are far below where an f64 loses whole numbers"
    )]
    let share = usage.used as f64 / usage.window as f64;
    share.clamp(0., 1.)
}

/// A token count in a few characters: `950`, `38.7k`, `1.0M`.
fn count(tokens: u64) -> String {
    if tokens < 1_000 {
        return tokens.to_string();
    }
    #[expect(
        clippy::cast_precision_loss,
        reason = "token counts are far below where an f64 loses whole numbers"
    )]
    let tokens = tokens as f64;
    let thousands = round_tenth(tokens / 1_000.);
    if thousands < 1_000. {
        return format!("{}k", ensemblr_lang::decimal(thousands, 1));
    }
    format!(
        "{}M",
        ensemblr_lang::decimal(round_tenth(tokens / 1_000_000.), 1)
    )
}

/// `value` to one decimal, so the unit is picked on what is shown:
/// What the panel says once the window is mostly full: the Harness
/// compacts the conversation by itself.
pub(crate) fn nearly_full(harness: Harness) -> String {
    tr_with(
        "main-window-context-window-compacts",
        &[("harness", harness.to_string().into())],
    )
}

/// 999,960 reads as `1.0M`, not `1000.0k`.
fn round_tenth(value: f64) -> f64 {
    (value * 10.).round() / 10.
}

#[cfg(test)]
mod tests {
    use concierge_client::ContextWindowUsage;
    use concierge_core::Harness;

    use super::{fraction, is_mostly_full, nearly_full, percent, summary, tokens};

    fn usage(used: u64, window: u64) -> ContextWindowUsage {
        ContextWindowUsage { used, window }
    }

    #[test]
    fn a_nearly_full_window_names_the_harness_that_compacts_it() {
        assert_eq!(
            nearly_full(Harness::ClaudeCode),
            "Claude Code compacts the conversation when the window fills up."
        );
        assert_eq!(
            nearly_full(Harness::Codex),
            "Codex compacts the conversation when the window fills up."
        );
    }

    #[test]
    fn the_tokens_read_in_thousands_and_millions_with_one_decimal() {
        assert_eq!(tokens(usage(714_800, 1_000_000)), "714.8k/1.0M");
        assert_eq!(tokens(usage(38_748, 200_000)), "38.7k/200.0k");
        assert_eq!(tokens(usage(950, 200_000)), "950/200.0k");
        assert_eq!(tokens(usage(0, 1_000_000)), "0/1.0M");
    }

    #[test]
    fn a_count_that_rounds_up_to_a_thousand_thousands_reads_in_millions() {
        assert_eq!(tokens(usage(999_960, 1_000_000)), "1.0M/1.0M");
        assert_eq!(tokens(usage(999, 1_000_000)), "999/1.0M");
    }

    #[test]
    fn the_percentage_rounds_down_so_full_means_full() {
        assert_eq!(percent(usage(714_800, 1_000_000)), 71);
        assert_eq!(percent(usage(199_999, 200_000)), 99);
        assert_eq!(percent(usage(200_000, 200_000)), 100);
    }

    #[test]
    fn the_fraction_stays_between_empty_and_full() {
        assert!((fraction(usage(50_000, 200_000)) - 0.25).abs() < f32::EPSILON);
        assert!((fraction(usage(300_000, 200_000)) - 1.).abs() < f32::EPSILON);
        assert!(fraction(usage(5, 0)).abs() < f32::EPSILON);
        assert_eq!(percent(usage(300_000, 200_000)), 100);
    }

    #[test]
    fn past_eighty_percent_the_window_is_mostly_full() {
        assert!(!is_mostly_full(usage(160_000, 200_000)));
        assert!(is_mostly_full(usage(160_001, 200_000)));
        assert!(is_mostly_full(usage(950_000, 1_000_000)));
    }

    #[test]
    fn the_summary_says_how_full_in_percent() {
        assert_eq!(
            summary(usage(714_800, 1_000_000)),
            "Context window 71% full"
        );
    }
}
