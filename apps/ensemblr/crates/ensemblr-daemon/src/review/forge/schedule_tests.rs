//! When a Workspace is due again, on a paused clock: the tiers, the backoff
//! and the extras (plan §6 "done when" #2.2).

use std::time::Duration;

use ensemblr_core::review::pr::{CheckState, PrState};
use tokio::time::Instant;

use super::fixture;
use super::monitor::{Extra, Watched};
use super::queue::Queue;

const NOW: i64 = 1_800_000_000_000;

/// A Workspace watched with its own pull request in `state`, checked `check`.
fn watched(state: PrState, check: CheckState) -> Watched {
    fixture::watched(state, check, Some(fixture::demo()))
}

/// How long from now `watched` is due again.
fn next(watched: &Watched, queue: &Queue) -> Option<Duration> {
    let now = Instant::now();
    let facts = watched.tier_facts(NOW);
    watched
        .next(&facts, queue, now)
        .map(|at| at.duration_since(now))
}

#[tokio::test(start_paused = true)]
async fn pending_checks_come_back_in_30_seconds_and_settled_ones_in_120() {
    let queue = Queue::new();

    assert_eq!(
        next(&watched(PrState::Open, CheckState::Pending), &queue),
        Some(Duration::from_secs(30))
    );
    assert_eq!(
        next(&watched(PrState::Open, CheckState::Pass), &queue),
        Some(Duration::from_secs(120))
    );
    let mut pushed = watched(PrState::Draft, CheckState::Pass);
    pushed.pushed_at = Some(NOW - 60_000);
    assert_eq!(next(&pushed, &queue), Some(Duration::from_secs(30)));
    assert_eq!(
        next(
            &watched(PrState::Merged { at: 1 }, CheckState::Pending),
            &queue
        ),
        None
    );
    assert_eq!(
        next(&watched(PrState::Closed, CheckState::Pass), &queue),
        None
    );
}

#[tokio::test(start_paused = true)]
async fn failures_back_off_twice_as_long_each_time_up_to_ten_minutes_or_what_github_asked() {
    let queue = Queue::new();
    let mut failing = watched(PrState::Open, CheckState::Pending);

    failing.failures = 1;
    assert_eq!(next(&failing, &queue), Some(Duration::from_secs(60)));
    failing.failures = 2;
    assert_eq!(next(&failing, &queue), Some(Duration::from_secs(120)));
    failing.failures = 6;
    assert_eq!(next(&failing, &queue), Some(Duration::from_secs(600)));
    failing.retry_after = Some(Duration::from_mins(15));
    assert_eq!(next(&failing, &queue), Some(Duration::from_mins(15)));
}

#[tokio::test(start_paused = true)]
async fn an_extra_refresh_ahead_comes_before_the_tier() {
    let queue = Queue::new();
    let mut pushed = watched(PrState::Open, CheckState::Pass);
    pushed.stored.snapshot = None;
    let now = Instant::now();
    pushed
        .extras
        .insert(now + Duration::from_secs(10), Extra::Push);
    pushed
        .extras
        .insert(now + Duration::from_secs(30), Extra::Push);

    // A pushed branch with no pull request yet: 120 s, but the push's
    // first retry comes sooner, unrounded.
    assert_eq!(next(&pushed, &queue), Some(Duration::from_secs(10)));
    pushed.scope.as_mut().unwrap().tip = None;
    let facts = pushed.tier_facts(NOW);
    assert_eq!(
        pushed.next(&facts, &queue, now + Duration::from_secs(11)),
        Some(now + Duration::from_secs(30)),
        "with no upstream there is no tier, only the extras"
    );
}

/// A read of the remote that began before another never replaces what the later
/// one found, whichever ends first.
#[test]
fn the_read_that_began_last_says_where_the_remote_is() {
    let project = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5e00".parse().unwrap();
    let mut watched = watched(PrState::Open, CheckState::Pass);
    let (older, newer) = (watched.begin_read(), watched.begin_read());
    watched.keep_scope(newer, fixture::scope(project, Some(fixture::demo())));
    watched.keep_scope(older, fixture::scope(project, None));
    assert!(watched.current().is_some());
}
