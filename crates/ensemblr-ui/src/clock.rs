//! The time views show, behind one global so snapshots freeze it: "1m
//! ago" on a card reads the same in every run (phase 7 §4.2). Views read
//! time only through [`now_ms`].
//!
//! GPUI doesn't track the time, and gpui-fast draws a view again only when
//! something it read changed, so a view that reads the time also reads a
//! small entity that [`tick`] notifies every [`TICK`]: "1m ago" moves on
//! while nothing else in its window draws.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{App, AppContext as _, Context, Entity, Global, Task};

mod dates;

pub use dates::{date, date_time, day_of, time, time_with_seconds};

/// How often the views that read the time are drawn again.
pub const TICK: Duration = Duration::from_secs(10);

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

/// What the views that read the time depend on; [`tick`] notifies it.
struct Ticks;

/// The app's [`Ticks`], once [`tick`] has started them.
struct Ticker(Entity<Ticks>);

impl Global for Ticker {}

/// Draws `view` again in a second while `counting` says something on it
/// counts and the clock isn't frozen, and lets go of the timer otherwise.
/// `slot` is where `view` keeps the timer, so that one runs at a time; `cx`
/// is the view's context.
pub fn every_second<V: 'static>(
    view: &mut V,
    slot: fn(&mut V) -> &mut Option<Task<()>>,
    counting: bool,
    cx: &mut Context<'_, V>,
) {
    let frozen = matches!(cx.try_global::<Clock>(), Some(Clock::Frozen(_)));
    let tick = slot(view);
    if !counting || frozen {
        *tick = None;
    } else if tick.is_none() {
        *tick = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(1))
                .await;
            let _gone = this.update(cx, |this, cx| {
                *slot(this) = None;
                cx.notify();
            });
        }));
    }
}

/// The time, in milliseconds since the Unix epoch, as the app's [`Clock`]
/// says: the system's unless something froze it. A view that calls it is
/// drawn again every [`TICK`] once [`tick`] runs.
#[must_use]
pub fn now_ms(cx: &App) -> u64 {
    watch(cx);
    match cx.try_global::<Clock>() {
        Some(Clock::Frozen(ms)) => *ms,
        Some(Clock::System) | None => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            }),
    }
}

/// The local time of day of `ms`, in milliseconds since the Unix epoch, as
/// the system writes a time: what a view says about a moment later today.
/// An instant chrono can't place reads "--:--".
#[must_use]
pub fn time_of_day(ms: u64) -> String {
    i64::try_from(ms)
        .ok()
        .and_then(chrono::DateTime::from_timestamp_millis)
        .map_or_else(
            || "--:--".to_owned(),
            |at| time(at.with_timezone(&chrono::Local).naive_local()),
        )
}

/// Makes the view being drawn depend on the clock's tick, as [`now_ms`]
/// does, for a view that reads the time some other way.
pub fn watch(cx: &App) {
    if let Some(Ticker(ticks)) = cx.try_global::<Ticker>() {
        let _: &Ticks = ticks.read(cx);
    }
}

/// Starts notifying the views that read the time every [`TICK`], while the
/// clock isn't frozen. Each app calls it once at start; a second call does
/// nothing.
pub fn tick(cx: &mut App) {
    if cx.has_global::<Ticker>() {
        return;
    }
    let ticks = cx.new(|_| Ticks);
    cx.set_global(Ticker(ticks.clone()));
    let ticks = ticks.downgrade();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            let ticked = ticks.update(cx, |_, cx| {
                if !matches!(cx.try_global::<Clock>(), Some(Clock::Frozen(_))) {
                    cx.notify();
                }
            });
            if ticked.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Freezes the app's clock at `ms`, and with it the scrollbars' idle
/// (see [`crate::scrollbars`]).
pub fn freeze(ms: u64, cx: &mut App) {
    cx.set_global(Clock::Frozen(ms));
    if cx.has_global::<gpui::base::Theme>() {
        crate::scrollbars::keep_idle(cx);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::TestAppContext;

    use super::{TICK, Ticker, freeze, now_ms, tick};

    /// How many times the clock's entity was notified.
    fn notified(cx: &mut TestAppContext) -> Rc<Cell<usize>> {
        let count = Rc::new(Cell::new(0));
        let seen = count.clone();
        cx.update(|cx| {
            let ticks = cx.global::<Ticker>().0.clone();
            cx.observe(&ticks, move |_, _| seen.set(seen.get() + 1))
                .detach();
        });
        count
    }

    #[gpui::test]
    fn the_tick_notifies_what_reads_the_time_until_the_clock_freezes(cx: &mut TestAppContext) {
        cx.update(tick);
        let count = notified(cx);
        cx.executor().advance_clock(TICK * 3);
        cx.run_until_parked();
        assert_eq!(count.get(), 3);
        cx.update(|cx| freeze(1_000, cx));
        cx.executor().advance_clock(TICK * 3);
        cx.run_until_parked();
        assert_eq!(count.get(), 3);
        assert_eq!(cx.update(|cx| now_ms(cx)), 1_000);
    }
}
