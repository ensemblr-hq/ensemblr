use ensemblr_core::queue::JobId;
use gpui::{Bounds, Edges, point, px, size};

use super::{Fact, Tone, Value, groups, place, width_in};
use crate::model::agent::job_card::{Card, Detail, Fetch, History, Outcome, PastRun, Usage};
use crate::model::agent::modes::{QueueRow, QueuedBy, Waiting};
use crate::model::workspaces::testing::workspace_id;

/// The row of a job queued at 1 000 ms, in `waiting`.
fn row(waiting: Waiting) -> QueueRow {
    QueueRow {
        id: JobId::from_uuid(uuid::Uuid::from_u128(1)),
        workspace: workspace_id(1),
        label: "cargo nextest run".to_owned(),
        command: "cargo nextest run".to_owned(),
        place: "Telemann".to_owned(),
        waiting,
        log: ".context/compute-queue/1.log".to_owned(),
        queued_by: QueuedBy::You,
        queued_at: 1_000,
    }
}

/// Every label the card shows for `card`, in order.
fn labels(card: &Card) -> Vec<&'static str> {
    groups(card)
        .into_iter()
        .flatten()
        .map(|fact| fact.label)
        .collect()
}

/// The fact of `card` labelled `label`.
fn fact_of(card: &Card, label: &str) -> Fact {
    groups(card)
        .into_iter()
        .flatten()
        .find(|fact| fact.label == label)
        .unwrap_or_else(|| panic!("the card has no {label:?}"))
}

/// A detail with every fact.
fn full() -> Detail {
    Detail {
        worktree: Some("cq-card".to_owned()),
        dir: Some("apps/ensemblr".to_owned()),
        history: History {
            runs: 4,
            typical_ms: Some(100_000),
            last: Some(PastRun {
                outcome: Outcome::Exited(Some(0)),
                duration_ms: 98_000,
                ended_at: 0,
            }),
        },
        usage: Some(Usage {
            cpu_percent: Some(42.),
            rss_bytes: 3 << 29,
            processes: 4,
        }),
    }
}

#[test]
fn a_running_job_with_a_full_detail_shows_every_fact() {
    let card = Card::of(
        &row(Waiting::Running(13_000)),
        &Fetch::Ready(full()),
        55_000,
    );

    assert_eq!(
        labels(&card),
        [
            "Queued by",
            "Queued",
            "Running for",
            "Workspace",
            "Runs in",
            "Log",
            "Typical",
            "Last run",
            "Usage"
        ]
    );
    assert_eq!(
        fact_of(&card, "Running for").value,
        Value::Text("0:42".into())
    );
    assert_eq!(
        fact_of(&card, "Runs in").value,
        Value::Text("apps/ensemblr in cq-card".into())
    );
    assert_eq!(
        fact_of(&card, "Usage").value,
        Value::Text("42% CPU \u{b7} 1.5 GB \u{b7} 4 processes".into())
    );
}

#[test]
fn a_queued_job_says_its_place_and_leaves_out_log_and_usage() {
    let card = Card::of(&row(Waiting::Queued(2)), &Fetch::Ready(full()), 55_000);

    let shown = labels(&card);

    assert!(shown.contains(&"In line"));
    assert!(!shown.contains(&"Running for"));
    assert!(!shown.contains(&"Log"));
    assert!(!shown.contains(&"Usage"));
    assert_eq!(fact_of(&card, "In line").value, Value::Text("#2".into()));
}

#[test]
fn what_is_on_its_way_holds_its_place_as_a_bar() {
    let card = Card::of(&row(Waiting::Running(13_000)), &Fetch::Pending, 55_000);

    for label in ["Typical", "Last run", "Usage"] {
        assert!(
            matches!(fact_of(&card, label).value, Value::Waiting(_)),
            "{label} waits"
        );
    }
    let queued = Card::of(&row(Waiting::Queued(1)), &Fetch::Pending, 55_000);
    assert!(!labels(&queued).contains(&"Usage"));
}

#[test]
fn a_detail_that_never_came_leaves_only_what_the_row_knows() {
    let card = Card::of(&row(Waiting::Running(13_000)), &Fetch::Missing, 55_000);

    assert_eq!(
        labels(&card),
        ["Queued by", "Queued", "Running for", "Workspace", "Log"]
    );
}

#[test]
fn a_job_with_no_cpu_reading_yet_still_shows_memory_and_processes() {
    let detail = Detail {
        usage: Some(Usage {
            cpu_percent: None,
            rss_bytes: 1 << 20,
            processes: 1,
        }),
        ..Detail::default()
    };
    let card = Card::of(
        &row(Waiting::Running(13_000)),
        &Fetch::Ready(detail),
        55_000,
    );

    assert_eq!(
        fact_of(&card, "Usage").value,
        Value::Text("1.0 MB \u{b7} 1 process".into())
    );
}

#[test]
fn a_run_past_the_typical_duration_says_by_how_much() {
    let card = Card::of(&row(Waiting::Running(0)), &Fetch::Ready(full()), 160_000);

    assert_eq!(
        fact_of(&card, "Typical").value,
        Value::Typical {
            text: "1:40 \u{b7} 1:00 over".into(),
            progress: Some(1.),
            over: true,
        }
    );
}

#[test]
fn a_queued_job_shows_the_typical_duration_without_a_bar() {
    let card = Card::of(&row(Waiting::Queued(1)), &Fetch::Ready(full()), 5_000);

    assert_eq!(
        fact_of(&card, "Typical").value,
        Value::Typical {
            text: "1:40".into(),
            progress: None,
            over: false,
        }
    );
}

#[test]
fn the_last_run_tells_how_it_ended() {
    let ended = |outcome| {
        let detail = Detail {
            history: History {
                runs: 1,
                typical_ms: None,
                last: Some(PastRun {
                    outcome,
                    duration_ms: 182_000,
                    ended_at: 0,
                }),
            },
            ..Detail::default()
        };
        let card = Card::of(&row(Waiting::Queued(1)), &Fetch::Ready(detail), 4 * 60_000);
        fact_of(&card, "Last run").value
    };

    assert_eq!(
        ended(Outcome::Exited(Some(0))),
        Value::Ended {
            text: "Passed in 3:02 \u{b7} 4 min ago".into(),
            tone: Tone::Passed
        }
    );
    assert_eq!(
        ended(Outcome::Exited(Some(101))),
        Value::Ended {
            text: "Failed after 3:02 (exit 101) \u{b7} 4 min ago".into(),
            tone: Tone::Failed
        }
    );
    assert_eq!(
        ended(Outcome::Cancelled),
        Value::Ended {
            text: "Cancelled after 3:02 \u{b7} 4 min ago".into(),
            tone: Tone::Quiet
        }
    );
    assert_eq!(
        ended(Outcome::Exited(None)),
        Value::Ended {
            text: "Stopped by a signal after 3:02 \u{b7} 4 min ago".into(),
            tone: Tone::Quiet
        }
    );
}

#[test]
fn a_session_that_queued_the_job_is_named_and_an_unnamed_one_is_a_new_chat() {
    let by = |queued_by| {
        let card = Card::of(
            &QueueRow {
                queued_by,
                ..row(Waiting::Queued(1))
            },
            &Fetch::Missing,
            5_000,
        );
        fact_of(&card, "Queued by").value
    };

    assert_eq!(by(QueuedBy::You), Value::Line("You".into()));
    assert_eq!(
        by(QueuedBy::Session(Some("Fix the redirect".into()))),
        Value::Line("Fix the redirect".into())
    );
    assert_eq!(by(QueuedBy::Session(None)), Value::Line("New chat".into()));
}

#[test]
fn a_job_that_waited_says_how_long_beside_when_it_was_queued() {
    let card = Card::of(&row(Waiting::Running(13_000)), &Fetch::Missing, 55_000);

    let Value::Text(queued) = fact_of(&card, "Queued").value else {
        panic!("queued is text");
    };

    assert!(queued.ends_with(" \u{b7} waited 0:12"), "{queued}");
}

/// A window of 1440 by 900 that keeps 8 px clear of its edges.
fn window() -> (gpui::Size<gpui::Pixels>, Edges<gpui::Pixels>) {
    (size(px(1440.), px(900.)), Edges::all(px(8.)))
}

/// A row 264 by 44 at (8, `top`).
fn row_at(top: f32) -> Bounds<gpui::Pixels> {
    Bounds::new(point(px(8.), px(top)), size(px(264.), px(44.)))
}

#[test]
fn the_card_goes_beside_the_row_top_aligned() {
    let (viewport, clear) = window();

    let at = place(row_at(300.), size(px(360.), px(240.)), viewport, clear);

    assert_eq!(at, point(px(280.), px(300.)));
}

#[test]
fn the_card_near_the_bottom_lines_up_with_the_rows_bottom() {
    let (viewport, clear) = window();

    let at = place(row_at(800.), size(px(360.), px(240.)), viewport, clear);

    assert_eq!(at, point(px(280.), px(604.)));
}

#[test]
fn a_card_with_no_room_beside_goes_under_the_row() {
    let viewport = size(px(600.), px(900.));
    let clear = Edges::all(px(8.));

    let at = place(row_at(300.), size(px(360.), px(240.)), viewport, clear);

    assert_eq!(at, point(px(8.), px(352.)));
}

#[test]
fn a_card_with_no_room_beside_or_below_goes_over_the_row() {
    let viewport = size(px(600.), px(600.));
    let clear = Edges::all(px(8.));

    let at = place(row_at(500.), size(px(360.), px(240.)), viewport, clear);

    assert_eq!(at, point(px(8.), px(252.)));
}

#[test]
fn the_card_is_as_wide_as_the_window_leaves_room_for() {
    let clear = Edges::all(px(8.));

    assert_eq!(width_in(size(px(1440.), px(900.)), clear), px(360.));
    assert_eq!(width_in(size(px(300.), px(900.)), clear), px(268.));
}
