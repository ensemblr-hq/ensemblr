//! The time views show, behind one global so snapshots freeze it: "1m
//! ago" on a card reads the same in every run (phase 7 §4.2). Views read
//! time only through [`now_ms`].

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{App, Global};

/// Where [`now_ms`] reads the time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Clock {
    /// The system's clock.
    #[default]
    System,
    /// This instant, in milliseconds since the Unix epoch, for good.
    Frozen(u64),
}

impl Global for Clock {}

/// The time, in milliseconds since the Unix epoch, as the app's [`Clock`]
/// says: the system's unless something froze it.
#[must_use]
pub fn now_ms(cx: &App) -> u64 {
    match cx.try_global::<Clock>() {
        Some(Clock::Frozen(ms)) => *ms,
        Some(Clock::System) | None => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            }),
    }
}

/// Freezes the app's clock at `ms`, and with it the scrollbars' idle
/// (see [`crate::scrollbars`]).
pub fn freeze(ms: u64, cx: &mut App) {
    cx.set_global(Clock::Frozen(ms));
    if cx.has_global::<gpui::base::Theme>() {
        crate::scrollbars::keep_idle(cx);
    }
}
