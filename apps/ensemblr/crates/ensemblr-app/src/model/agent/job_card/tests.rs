use ensemblr_core::queue::JobId;

use super::{
    CLOSE_GRACE, Card, Detail, Fetch, History, Hover, OPEN_DELAY, Outcome, PastRun, Step, Target,
    Timing, Typical, Usage,
};
use crate::model::agent::modes::{QueueRow, QueuedBy, Waiting};
use crate::model::workspaces::testing::workspace_id;

/// The target of job `n`, in Workspace 1.
fn target(n: u128) -> Target {
    Target {
        job: JobId::from_uuid(uuid::Uuid::from_u128(n)),
        owner: ensemblr_core::queue::JobOwner::Workspace {
            workspace: workspace_id(1),
        },
    }
}

/// The row of job `n` in `waiting`, queued at 1 000 ms.
fn row(n: u128, waiting: Waiting) -> QueueRow {
    QueueRow {
        id: target(n).job,
        owner: ensemblr_core::queue::JobOwner::Workspace {
            workspace: workspace_id(1),
        },
        label: "cargo nextest run".to_owned(),
        command: "cargo nextest run -p ensemblr-app".to_owned(),
        command_line: "cargo nextest run -p ensemblr-app".to_owned(),
        place: "Telemann".to_owned(),
        waiting,
        log: format!(".context/compute-queue/{n}.log"),
        queued_by: QueuedBy::You,
        queued_at: 1_000,
    }
}

/// A detail with every fact, for a command that typically takes 100 s.
fn detail() -> Detail {
    Detail {
        worktree: Some("cq-card".to_owned()),
        dir: Some("apps/ensemblr".to_owned()),
        history: History {
            runs: 7,
            typical_ms: Some(100_000),
            last: Some(PastRun {
                outcome: Outcome::Exited(Some(0)),
                duration_ms: 98_000,
                ended_at: 500,
            }),
        },
        usage: Some(Usage {
            cpu_percent: Some(310.),
            rss_bytes: 1 << 30,
            processes: 6,
        }),
    }
}

#[test]
fn a_card_opens_after_the_pointer_rested_on_a_row() {
    let mut hover = Hover::default();

    hover.row(target(1), true);

    assert_eq!(hover.step(), Step::OpenAfter(target(1), OPEN_DELAY));
}

#[test]
fn leaving_a_row_before_the_delay_opens_nothing() {
    let mut hover = Hover::default();
    hover.row(target(1), true);

    hover.row(target(1), false);

    assert_eq!(hover.step(), Step::Keep);
}

#[test]
fn an_open_card_stays_while_the_pointer_is_on_its_row_or_on_it() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));
    hover.row(target(1), true);
    assert_eq!(hover.step(), Step::Keep);

    hover.row(target(1), false);
    hover.card(true);
    assert_eq!(hover.step(), Step::Keep);
}

#[test]
fn an_open_card_closes_after_a_grace_once_the_pointer_left_both() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));
    hover.row(target(1), true);
    hover.row(target(1), false);

    assert_eq!(hover.step(), Step::CloseAfter(CLOSE_GRACE));

    hover.card(true);
    assert_eq!(hover.step(), Step::Keep);
    hover.card(false);
    assert_eq!(hover.step(), Step::CloseAfter(CLOSE_GRACE));
}

#[test]
fn the_pointer_going_to_another_row_moves_the_card_at_once() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));
    hover.row(target(1), true);

    hover.row(target(1), false);
    hover.row(target(2), true);

    assert_eq!(hover.step(), Step::OpenNow(target(2)));
}

#[test]
fn a_bridged_card_is_not_moved_by_the_rows_the_pointer_crosses_to_it() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(3)));
    hover.set_bridged(true);
    hover.row(target(3), true);

    hover.row(target(3), false);
    hover.row(target(2), true);

    assert_eq!(hover.step(), Step::OpenAfter(target(2), OPEN_DELAY));
    hover.row(target(2), false);
    hover.row(target(1), true);
    assert_eq!(hover.step(), Step::OpenAfter(target(1), OPEN_DELAY));
    hover.row(target(1), false);
    hover.card(true);
    assert_eq!(hover.step(), Step::Keep);
}

#[test]
fn a_reset_forgets_the_pointer_and_the_card() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));
    hover.row(target(1), true);
    hover.set_bridged(true);

    hover.reset();

    assert_eq!(hover, Hover::default());
}

#[test]
fn a_late_leave_of_the_old_row_does_not_forget_the_new_one() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));

    hover.row(target(2), true);
    hover.row(target(1), false);

    assert_eq!(hover.step(), Step::OpenNow(target(2)));
}

#[test]
fn an_action_gets_its_own_tip_alone() {
    let mut hover = Hover::default();
    hover.row(target(1), true);
    hover.action(target(1).job, true);
    assert_eq!(hover.step(), Step::Keep);

    hover.set_open(Some(target(1)));
    assert_eq!(hover.step(), Step::CloseAfter(OPEN_DELAY));

    hover.action(target(1).job, false);
    assert_eq!(hover.step(), Step::Keep);
}

#[test]
fn resting_on_another_rows_action_while_bridged_closes_the_open_card() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));
    hover.set_bridged(true);
    hover.row(target(2), true);
    assert_eq!(hover.step(), Step::OpenAfter(target(2), OPEN_DELAY));

    hover.action(target(2).job, true);
    assert_eq!(hover.step(), Step::CloseAfter(OPEN_DELAY));
}

#[test]
fn a_job_that_left_takes_its_card_and_hover_with_it() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));
    hover.row(target(1), true);
    hover.card(true);

    let gone = hover.retain(|job| job != target(1).job);

    assert!(gone);
    assert_eq!(hover.open(), None);
    assert_eq!(hover.step(), Step::Keep);
}

#[test]
fn retaining_keeps_the_card_of_a_job_still_there() {
    let mut hover = Hover::default();
    hover.set_open(Some(target(1)));

    assert!(!hover.retain(|_| true));
    assert_eq!(hover.open(), Some(target(1)));
}

#[test]
fn a_queued_job_shows_its_place_and_no_log_or_usage() {
    let queued = row(1, Waiting::Queued(2));

    let card = Card::of(&queued, &Fetch::Ready(detail()), 50_000);

    assert_eq!(
        card.timing,
        Timing::Queued {
            position: 2,
            waiting_ms: 49_000
        }
    );
    assert_eq!(card.log, None);
    assert_eq!(card.usage, None);
    assert_eq!(card.worktree.as_deref(), Some("cq-card"));
    assert_eq!(card.folder.as_deref(), Some("apps/ensemblr"));
    assert_eq!(
        card.typical,
        Some(Typical {
            typical_ms: 100_000,
            running_ms: None
        })
    );
}

#[test]
fn a_running_job_shows_how_long_it_waited_and_has_run() {
    let running = row(1, Waiting::Running(13_000));

    let card = Card::of(&running, &Fetch::Missing, 55_000);

    assert_eq!(
        card.timing,
        Timing::Running {
            waited_ms: 12_000,
            running_ms: 42_000
        }
    );
    assert_eq!(card.log.as_deref(), Some(".context/compute-queue/1.log"));
}

#[test]
fn what_has_not_come_is_held_room_for_only_while_pending() {
    let running = row(1, Waiting::Running(13_000));
    let queued = row(2, Waiting::Queued(1));

    let pending = Card::of(&running, &Fetch::Pending, 20_000).room;
    assert!(pending.history && pending.usage);
    let waiting = Card::of(&queued, &Fetch::Pending, 20_000).room;
    assert!(waiting.history && !waiting.usage);
    let missing = Card::of(&running, &Fetch::Missing, 20_000).room;
    assert!(!missing.history && !missing.usage);
    let ready = Card::of(&running, &Fetch::Ready(detail()), 20_000).room;
    assert!(!ready.history && !ready.usage);
}

#[test]
fn a_detail_with_nothing_to_say_leaves_the_card_with_the_row() {
    let running = row(1, Waiting::Running(13_000));
    let bare = Detail {
        worktree: Some("  ".to_owned()),
        dir: Some(String::new()),
        ..Detail::default()
    };

    let card = Card::of(&running, &Fetch::Ready(bare), 20_000);

    assert_eq!(card.worktree, None);
    assert_eq!(card.folder, None);
    assert_eq!(card.typical, None);
    assert_eq!(card.last, None);
    assert_eq!(card.usage, None);
}

#[test]
fn a_typical_duration_of_nothing_is_not_one() {
    let running = row(1, Waiting::Running(13_000));
    let zero = Detail {
        history: History {
            typical_ms: Some(0),
            ..History::default()
        },
        ..Detail::default()
    };

    assert_eq!(
        Card::of(&running, &Fetch::Ready(zero), 20_000).typical,
        None
    );
}

#[test]
fn a_run_goes_through_the_typical_duration_and_then_past_it() {
    let at = |running_ms| Typical {
        typical_ms: 100_000,
        running_ms,
    };

    assert_eq!(at(None).progress(), None);
    assert_eq!(at(Some(25_000)).progress(), Some(0.25));
    assert_eq!(at(Some(25_000)).over_ms(), None);
    assert_eq!(at(Some(100_000)).over_ms(), None);
    assert_eq!(at(Some(160_000)).progress(), Some(1.));
    assert_eq!(at(Some(160_000)).over_ms(), Some(60_000));
}

#[test]
fn a_card_carries_who_queued_the_job_and_when() {
    let by_session = QueueRow {
        queued_by: QueuedBy::Session(Some("Fix the redirect".to_owned())),
        ..row(1, Waiting::Queued(1))
    };

    let card = Card::of(&by_session, &Fetch::Pending, 5_000);

    assert_eq!(
        card.queued_by,
        QueuedBy::Session(Some("Fix the redirect".to_owned()))
    );
    assert_eq!(card.queued_at, 1_000);
    assert_eq!(card.target, target(1));
}

#[test]
fn job_detail_preserves_all_display_fields() {
    let wire = ensemblr_client::JobDetail {
        job: target(1).job,
        worktree: Some("worker".to_owned()),
        dir: Some("apps/ensemblr".to_owned()),
        history: ensemblr_client::JobHistory {
            runs: 5,
            typical_ms: Some(120),
            last: Some(ensemblr_client::PastRun {
                outcome: ensemblr_client::PastOutcome::Cancelled,
                duration_ms: 100,
                ended_at: 500,
            }),
        },
        usage: Some(ensemblr_client::JobUsage {
            cpu_percent: None,
            rss_bytes: 4096,
            processes: 3,
        }),
    };
    assert_eq!(
        Detail::from(wire),
        Detail {
            worktree: Some("worker".to_owned()),
            dir: Some("apps/ensemblr".to_owned()),
            history: History {
                runs: 5,
                typical_ms: Some(120),
                last: Some(PastRun {
                    outcome: Outcome::Cancelled,
                    duration_ms: 100,
                    ended_at: 500,
                }),
            },
            usage: Some(Usage {
                cpu_percent: None,
                rss_bytes: 4096,
                processes: 3,
            }),
        },
    );
}

#[test]
fn job_detail_can_have_no_history_or_usage() {
    let wire = ensemblr_client::JobDetail {
        job: target(1).job,
        worktree: None,
        dir: None,
        history: ensemblr_client::JobHistory::default(),
        usage: None,
    };
    assert_eq!(Detail::from(wire), Detail::default());
}

#[test]
fn a_command_the_daemon_never_saw_before_is_a_first_run_only_once_it_answered() {
    let running = row(1, Waiting::Running(13_000));

    let answered = Card::of(&running, &Fetch::Ready(Detail::default()), 55_000);
    let pending = Card::of(&running, &Fetch::Pending, 55_000);
    let missing = Card::of(&running, &Fetch::Missing, 55_000);
    let known = Card::of(&running, &Fetch::Ready(detail()), 55_000);

    assert!(answered.first_run);
    assert!(!pending.first_run && !missing.first_run && !known.first_run);
}

#[test]
fn a_card_copies_the_command_exactly_as_queued_and_shows_it_trimmed() {
    let queued = QueueRow {
        command: "cargo test".to_owned(),
        command_line: "\n cargo test \n".to_owned(),
        ..row(1, Waiting::Queued(1))
    };

    let card = Card::of(&queued, &Fetch::Missing, 10);

    assert_eq!(card.command, "cargo test");
    assert_eq!(card.command_line, "\n cargo test \n");
}
