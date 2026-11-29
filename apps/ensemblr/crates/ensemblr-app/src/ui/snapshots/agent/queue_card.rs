//! The compute queue's job cards (`ui::agent::modes::queue::card`), hovered
//! for real: the pointer moves onto a row, the simulated clock passes the
//! tip delay, and the facts the daemon would send arrive through the card's
//! seam (`JobCard::set_detail`).

use ensemblr_client::{JobState, JobView};
use ensemblr_core::queue::JobId;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::super::Chromes;
use super::super::chat::fixtures;
use super::super::fixtures::SELECTED;
use super::super::surface::{Driver, Surface};
use super::modes::{queue_job, queue_shown};
use crate::model::agent::job_card::{Detail, History, Outcome, PastRun, Usage};
use crate::state::agent::job_card::JobCard;

/// How long the pointer rests: the card opens, and a tip shows, half a
/// second after it stops.
const REST: u64 = 600;

/// A window narrower than the minimum's card has room beside the sidebar
/// for: the card goes under the row.
const NARROW: [(&str, f32, f32); 1] = [("narrow", 620., 600.)];

/// The id of job `n` of the scenes' queue.
fn job_id(n: u128) -> JobId {
    queue_job(n, SELECTED, "", "", JobState::Cancelled).id
}

/// The queue the cards open on: a test run a Session queued, running for
/// 1:42; a long chain the user queued first in line; a two-line command
/// the user queued second.
fn jobs() -> Vec<JobView> {
    let running = queue_job(
        1,
        SELECTED,
        "cargo nextest run",
        "cargo nextest run -p ensemblr-app",
        JobState::Running {
            started_at: fixtures::NOW - 102_000,
        },
    );
    vec![
        JobView {
            session: Some(fixtures::session()),
            ..running
        },
        queue_job(
            2,
            2,
            "just check",
            "nix develop -c just check && cargo nextest run --workspace --no-fail-fast \
             -E 'not test(/live/)' &&\n  cargo clippy --workspace --all-targets -- -D warnings \
             && cargo doc --workspace --no-deps --document-private-items &&\n  \
             cargo deny check advisories licenses bans sources && just boundaries && \
             just flake-check && cargo run -p ensemblr-bench -- --budget-file \
             target/bench/budgets.json --report target/bench/report.json --format markdown",
            JobState::Queued { position: 1 },
        ),
        queue_job(
            3,
            3,
            "nix build .#ensemblr",
            "cd apps/ensemblr &&\n  nix build .#ensemblr --print-build-logs",
            JobState::Queued { position: 2 },
        ),
    ]
}

/// The window with the cards' queue in the sidebar.
fn build(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    queue_shown(jobs(), chrome, window, cx)
}

/// What the daemon says of a command that usually takes `typical_ms` and
/// last `ended` as `last` after `duration_ms`.
fn history(typical_ms: i64, last: Outcome, duration_ms: i64, ended: i64) -> History {
    History {
        runs: 9,
        typical_ms: Some(typical_ms),
        last: Some(PastRun {
            outcome: last,
            duration_ms,
            ended_at: fixtures::NOW - ended,
        }),
    }
}

/// Everything the daemon knows: a Child worktree and a folder in it, a
/// typical duration of 3:30 and a last run that passed, and a busy job.
fn full() -> Detail {
    Detail {
        worktree: Some("cq-card".to_owned()),
        dir: Some("apps/ensemblr".to_owned()),
        history: history(210_000, Outcome::Exited(Some(0)), 204_000, 47 * 60_000),
        usage: Some(Usage {
            cpu_percent: Some(386.),
            rss_bytes: 3 << 29,
            processes: 7,
        }),
    }
}

/// Past a typical duration of 1:05, after a last run that failed.
fn over() -> Detail {
    Detail {
        history: history(65_000, Outcome::Exited(Some(101)), 71_000, 3 * 3_600_000),
        usage: Some(Usage {
            cpu_percent: Some(12.),
            rss_bytes: 640 << 20,
            processes: 3,
        }),
        ..Detail::default()
    }
}

/// A command that never ran before, with no CPU reading yet.
fn first_run() -> Detail {
    Detail {
        usage: Some(Usage {
            cpu_percent: None,
            rss_bytes: 96 << 20,
            processes: 1,
        }),
        ..Detail::default()
    }
}

/// A queued command whose last run was cancelled.
fn cancelled() -> Detail {
    Detail {
        worktree: Some("cq-card".to_owned()),
        history: history(48_000, Outcome::Cancelled, 9_000, 26 * 3_600_000),
        ..Detail::default()
    }
}

/// The daemon's answer for job `n` arrives.
fn arrive(d: &mut Driver<'_>, n: u128, detail: Detail) {
    d.in_window("the daemon's detail arrives", move |_, cx| {
        JobCard::of(cx).update(cx, |card, cx| card.set_detail(job_id(n), detail, cx));
    });
}

/// Every scene that hovers a row of the queue.
pub(super) fn surfaces() -> Vec<Surface> {
    let scene = |name, act: fn(&mut Driver<'_>)| Surface {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
        act: Some(act),
    };
    vec![
        scene("queue-card-running", |d| {
            d.hover("compute-job-0");
            d.wait(REST);
            arrive(d, 1, full());
        }),
        scene("queue-card-over", |d| {
            d.hover("compute-job-0");
            d.wait(REST);
            arrive(d, 1, over());
        }),
        scene("queue-card-first-run", |d| {
            d.hover("compute-job-0");
            d.wait(REST);
            arrive(d, 1, first_run());
        }),
        scene("queue-card-pending", |d| {
            d.hover("compute-job-0");
            d.wait(REST);
        }),
        scene("queue-card-queued", |d| {
            d.hover("compute-job-2");
            d.wait(REST);
            arrive(d, 3, cancelled());
        }),
        scene("queue-card-long", |d| {
            d.hover("compute-job-1");
            d.wait(REST);
            arrive(d, 2, cancelled());
        }),
        scene("queue-card-on-card", |d| {
            d.hover("compute-job-0");
            d.wait(REST);
            arrive(d, 1, full());
            d.move_onto("compute-job-card");
        }),
        scene("queue-card-action", |d| {
            d.hover("compute-job-0");
            d.wait(REST);
            arrive(d, 1, full());
            d.hover("compute-job-0-cancel");
            d.wait(REST);
        }),
        Surface {
            name: "queue-card-narrow",
            sizes: &NARROW,
            chromes: Chromes::Both,
            build,
            act: Some(|d| {
                d.hover("compute-job-0");
                d.wait(REST);
                arrive(d, 1, full());
            }),
        },
    ]
}
