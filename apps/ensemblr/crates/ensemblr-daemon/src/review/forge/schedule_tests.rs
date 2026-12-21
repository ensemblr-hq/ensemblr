//! When a Workspace is due again, on a paused clock: the tiers, the backoff
//! and the extras (plan §6 "done when" #2.2).

use std::time::Duration;

use ensemblr_core::BranchName;
use ensemblr_core::review::CommitId;
use ensemblr_core::review::pr::{
    Check, CheckState, MergeStateStatus, Mergeable, PrRef, PrSnapshot, PrState,
};
use tokio::time::Instant;

use super::monitor::{Extra, Watched};
use super::queue::Queue;

const NOW: i64 = 1_800_000_000_000;

fn watched(state: PrState, check: CheckState) -> Watched {
    let mut watched = Watched::default();
    watched.stored.snapshot = Some(PrSnapshot {
        pr: PrRef {
            number: 7,
            url: "https://github.com/octocat/demo/pull/7".to_owned(),
            head: BranchName::new("octocat/x").unwrap(),
            base: BranchName::new("main").unwrap(),
        },
        state,
        title: "x".to_owned(),
        body: String::new(),
        head: CommitId::from_bytes([1; 20]),
        base_commit: None,
        mergeable: Mergeable::Mergeable,
        merge_state: MergeStateStatus::Clean,
        review_decision: None,
        checks: vec![Check {
            name: "test".to_owned(),
            state: check,
            required: None,
            link: None,
            workflow: None,
        }],
        comments: 0,
        updated_at: 0,
        merge_detail: None,
        approvals: None,
    });
    watched
}

fn next(watched: &Watched, queue: &Queue) -> Option<Duration> {
    let now = Instant::now();
    let facts = watched.tier_facts((true, true, false), NOW);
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
    let mut pushed = Watched::default();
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
    let facts = pushed.tier_facts((true, false, false), NOW);
    assert_eq!(
        pushed.next(&facts, &queue, now + Duration::from_secs(11)),
        Some(now + Duration::from_secs(30)),
        "with no upstream there is no tier, only the extras"
    );
}
