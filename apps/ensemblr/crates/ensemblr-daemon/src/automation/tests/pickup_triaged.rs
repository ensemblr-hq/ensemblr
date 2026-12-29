//! When a pickup's Workspace goes (ADR 0283): a run of its own block, begun
//! after the Workspace stopped working, finds none of its issues marked, and
//! its Session finished with an answer.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use ensemblr_core::automation::interval::Cause;
use ensemblr_core::{AutomationRunId, SessionId, WorkspaceId};
use ensemblr_protocol::{
    AutomationRunView, LeftOutReason, PickedUpState, PickupNotice, PickupReport, Request,
    RunOutcome, SessionState,
};

use super::fixture::{Fixture, MINUTE, T0, name};
use super::pickup::{on_github, pause_at, picking_with, playing, write_gh};
use super::pickup_handover::{
    default_to_the_script, live, picking_the_script, report_of, run_to_end, turn_over,
};
use super::pickup_handover_kept::offered;
use crate::automation::engine::TICK;
use crate::automation::pickup::report;
use crate::automation::store;
use crate::control::ops::conversation;
use crate::integrations::trackers::now_ms;
use crate::store::StoreError;
use crate::workspaces::pause::PauseAt;
use crate::{Config, Daemon, ops, sessions};

/// A triage block that opens a Workspace for each issue.
const TRIAGE: &str =
    "[automations.triage]\nevery = \"15m\"\nissues = \"Todo\"\nprompt = \"/triage\"\n";

/// The same, with one Workspace for all of them.
const BATCH_TRIAGE: &str = "[automations.triage]\nevery = \"15m\"\nissues = \"Todo\"\n\
     prompt = \"/triage\"\nbatch = true\n";

/// A script whose turn fails after it said something.
const FAILS_MIDWAY: &str = r#"{"step":"text","literal":"Looking."}
{"step":"failure","kind":"invalid_request"}"#;

/// A script whose turn is still running after it said something.
const NEVER_ENDS: &str = r#"{"step":"text","literal":"Looking."}
{"step":"pause","ms":600000}"#;

/// A script whose turn is in the middle of a tool call.
const IN_A_CALL: &str = r#"{"step":"text","literal":"Looking."}
{"step":"tool","name":"Read","input":{"file_path":"README.md"},"result":"ok","took_ms":600000}"#;

/// A script that answers, then says something of its own that is no answer.
const ANSWERS_THEN_WARNS: &str = r#"{"step":"text","literal":"Done."}
{"step":"warning","source":"hook","text":"A hook spoke."}"#;

/// A script that runs into a usage limit and answers when told to go on.
const LIMITED: &str = include_str!("../../../../../bench/scripts/errors/continue-at-reset.jsonl");

/// How long a test waits before it takes something for hung.
const PATIENCE: Duration = Duration::from_secs(120);

/// The Workspace a run of the triage block made, and that run's report.
struct Triaged {
    /// The daemon and its Project.
    fixture: Fixture,
    /// The Workspace.
    workspace: WorkspaceId,
    /// Its Session.
    session: SessionId,
}

impl Triaged {
    /// Runs the triage block at `at`, with `issues` as what the repository
    /// holds then, and returns its report.
    async fn run_at(&self, at: i64, issues: &[(u64, &str)]) -> PickupReport {
        offered(&self.fixture, issues);
        self.fixture.at(at);
        run_to_end(&self.fixture, "triage").await
    }

    /// Ticks at `at` and answers whether the Workspace is still there.
    async fn stays_at(&self, at: i64) -> bool {
        self.fixture.tick(at).await;
        live(&self.fixture, self.workspace)
    }
}

/// Turns on the triage block of `settings` and runs it over `issues` at `T0`,
/// until its Session is done.
async fn triage_on(fixture: Fixture, issues: &[(u64, &str)]) -> Triaged {
    let triaged = started_on(fixture, issues).await;
    turn_over(&triaged.fixture, triaged.session).await;
    triaged
}

/// [`triage_on`], without waiting for the Session's turn.
async fn started_on(fixture: Fixture, issues: &[(u64, &str)]) -> Triaged {
    fixture.enable_declared("triage").await;
    offered(&fixture, issues);
    let report = run_to_end(&fixture, "triage").await;
    let picked = report.started[0].clone();
    assert_eq!(picked.state, PickedUpState::Started, "{report:#?}");
    Triaged {
        fixture,
        workspace: picked.workspace,
        session: picked.session,
    }
}

/// [`triage_on`] a new daemon with `settings`.
async fn triage(settings: &str, issues: &[(u64, &str)]) -> Triaged {
    triage_on(picking_the_script(settings).await, issues).await
}

/// A triage of one issue whose Session plays `script`, started and not waited
/// for, on a daemon that has run long enough to archive.
async fn playing_triage(script: &str) -> Triaged {
    let fixture = picking_with(TRIAGE, |config| {
        default_to_the_script(&config);
        Config {
            fake: Some(playing(script)),
            continue_margin: Duration::from_millis(50),
            ..config
        }
    })
    .await;
    fixture.shared.automations.advance_monotonic(TICK);
    started_on(fixture, &[(1, "Todo")]).await
}

/// Waits until the timeline of `session` holds an entry of `kind`.
async fn written(fixture: &Fixture, session: SessionId, kind: &str) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        sessions::flush_timeline(&fixture.shared);
        let found = fixture.shared.state.store().read(|sql| {
            let sql_of = "SELECT EXISTS (SELECT 1 FROM timeline WHERE session = ?1 AND kind = ?2)";
            let params = [session.to_string(), kind.to_owned()];
            Ok::<bool, StoreError>(sql.query_row(sql_of, params, |row| row.get(0))?)
        });
        if found.unwrap() {
            return;
        }
        assert!(Instant::now() < deadline, "no {kind} was ever written");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Waits until `session` shows that its turn failed.
async fn failed(fixture: &Fixture, session: SessionId) {
    let deadline = Instant::now() + PATIENCE;
    let shows = || {
        fixture
            .shared
            .live
            .hub
            .session(session)
            .map(|feed| feed.summary().state)
    };
    while !matches!(shows(), Some(SessionState::Failed { .. })) {
        assert!(Instant::now() < deadline, "the turn never failed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// The configuration of a daemon in `top` whose Sessions play `script`.
fn daemon_config(top: &Path, script: &str) -> Config {
    let config = Config {
        gh: top.join("bin/gh"),
        fake: Some(playing(script)),
        ..Fixture::config(top, false)
    };
    default_to_the_script(&config);
    config
}

/// Triages one issue on a real daemon, stops that daemon once the Session is in
/// a tool call, and answers what a daemon started again on the same folders
/// holds, with that daemon and the time of that triage.
///
/// # Remarks
///
/// The daemon started again ticks at once, by the real clock until the test's
/// is set. The triage therefore runs at the real time, so that neither clock
/// finds the block overdue and the daemon starts no run of its own.
async fn cut_off_in_a_call() -> (Triaged, Daemon, i64) {
    let temp = tempfile::tempdir().unwrap();
    write_gh(temp.path());
    let first = Daemon::start(daemon_config(temp.path(), IN_A_CALL))
        .await
        .unwrap();
    let fixture = Fixture::on(temp, Arc::clone(first.shared()), TRIAGE).await;
    on_github(&fixture, "");
    let ran_at = now_ms();
    fixture.at(ran_at);
    let mut cut = started_on(fixture, &[(1, "Todo")]).await;
    written(&cut.fixture, cut.session, "tool_call").await;
    let temp = std::mem::replace(&mut cut.fixture.temp, tempfile::tempdir().unwrap());
    let (project, clock) = (cut.fixture.project, Arc::clone(&cut.fixture.clock));
    let (workspace, session) = (cut.workspace, cut.session);
    let left = Arc::downgrade(first.shared());
    drop(cut);
    first.shutdown().await;
    let deadline = Instant::now() + PATIENCE;
    while left.strong_count() > 0 {
        assert!(Instant::now() < deadline, "the daemon never let go");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    let again = Daemon::start(daemon_config(temp.path(), IN_A_CALL))
        .await
        .unwrap();
    let shared = Arc::clone(again.shared());
    let driven = Arc::clone(&clock);
    shared
        .automations
        .set_clock(move || driven.load(Ordering::SeqCst));
    shared.automations.advance_monotonic(TICK);
    let fixture = Fixture {
        temp,
        shared,
        project,
        clock,
    };
    let triaged = Triaged {
        fixture,
        workspace,
        session,
    };
    (triaged, again, ran_at)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_whose_turn_failed_keeps_its_workspace() {
    let triaged = playing_triage(FAILS_MIDWAY).await;
    turn_over(&triaged.fixture, triaged.session).await;

    triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;

    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_the_user_stopped_keeps_its_workspace() {
    let triaged = playing_triage(NEVER_ENDS).await;
    written(&triaged.fixture, triaged.session, "text").await;
    let session = triaged.session;
    ops::handle(
        &triaged.fixture.shared,
        Request::InterruptSession { session },
    )
    .await
    .unwrap();
    turn_over(&triaged.fixture, session).await;

    triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;

    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_a_restart_cut_off_in_a_tool_call_keeps_its_workspace() {
    let (triaged, daemon, ran_at) = cut_off_in_a_call().await;

    triaged.run_at(ran_at + MINUTE, &[(1, "Waiting")]).await;

    assert!(triaged.stays_at(ran_at + MINUTE + 1_000).await);
    drop(triaged);
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_notice_after_the_answer_keeps_no_workspace() {
    let triaged = playing_triage(ANSWERS_THEN_WARNS).await;
    turn_over(&triaged.fixture, triaged.session).await;
    written(&triaged.fixture, triaged.session, "notice").await;

    triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;

    assert!(!triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_went_on_after_a_usage_limit_and_answered_keeps_no_workspace() {
    let triaged = playing_triage(LIMITED).await;
    failed(&triaged.fixture, triaged.session).await;
    let arm = Request::ContinueAtReset {
        session: triaged.session,
        on: true,
    };
    ops::handle(&triaged.fixture.shared, arm).await.unwrap();
    written(&triaged.fixture, triaged.session, "text").await;
    turn_over(&triaged.fixture, triaged.session).await;

    triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;

    assert!(!triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_goes_once_a_run_of_its_block_finds_none_of_its_issues_marked() {
    let batch = triage(BATCH_TRIAGE, &[(1, "Todo"), (2, "Todo"), (3, "Todo")]).await;

    let report = batch
        .run_at(T0 + MINUTE, &[(1, "Build"), (2, "Waiting")])
        .await;

    assert_eq!(report.left_out, []);
    assert!(!batch.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_with_one_issue_still_marked_stays_whole_until_that_one_moves() {
    let batch = triage(BATCH_TRIAGE, &[(1, "Todo"), (2, "Todo")]).await;

    batch
        .run_at(T0 + MINUTE, &[(1, "Todo"), (2, "Waiting")])
        .await;
    assert!(batch.stays_at(T0 + 2 * MINUTE).await);

    batch.run_at(T0 + 3 * MINUTE, &[(1, "Waiting")]).await;
    assert!(!batch.stays_at(T0 + 4 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_run_that_made_a_workspace_says_nothing_of_it_once_it_stopped() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    offered(&triaged.fixture, &[(1, "Waiting")]);

    assert!(triaged.stays_at(T0 + MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_could_not_read_the_tracker_archives_nothing() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    let listed = triaged.fixture.temp.path().join("gh/issues-o-r.json");
    std::fs::write(listed, "not a list").unwrap();
    triaged.fixture.at(T0 + MINUTE);

    let report = run_to_end(&triaged.fixture, "triage").await;

    assert!(
        matches!(report.notices[..], [PickupNotice::Unread { .. }]),
        "{report:#?}"
    );
    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_newer_run_that_failed_to_fetch_hides_one_that_found_nothing() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;
    let remote = triaged.fixture.remote();
    std::fs::rename(&remote, remote.with_extension("gone")).unwrap();
    triaged.fixture.at(T0 + MINUTE + 1_000);

    triaged.fixture.run_now("triage").await.unwrap_err();

    let run = triaged.fixture.latest("triage").unwrap();
    assert_eq!(run.outcome, RunOutcome::FetchFailed);
    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_failed_archives_nothing_though_its_report_names_nothing() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    let run = AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation: name("triage"),
        cause: Cause::RunNow,
        outcome: RunOutcome::Failed,
        queued_at: T0 + MINUTE,
        started_at: Some(T0 + MINUTE),
        ended_at: Some(T0 + MINUTE),
        exit_code: None,
        reason: Some("no Harness can run here".to_owned()),
        pickup: Some(report::empty("Todo")),
    };
    store::record_run(
        &mut triaged.fixture.shared.state.store(),
        triaged.fixture.project,
        &run,
        T0 + MINUTE,
        None,
    )
    .unwrap();

    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_whose_marker_no_tracker_has_archives_nothing() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    offered(&triaged.fixture, &[(1, "Waiting")]);
    let labels = triaged.fixture.temp.path().join("gh/labels.json");
    std::fs::write(labels, "[]").unwrap();
    triaged.fixture.at(T0 + MINUTE);

    let report = run_to_end(&triaged.fixture, "triage").await;

    assert!(
        matches!(report.notices[..], [PickupNotice::UnknownMarker { .. }]),
        "{report:#?}"
    );
    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tracker_that_a_run_left_unsearched_keeps_the_workspace() {
    let settings = format!("{TRIAGE}\n[linear]\nteams = [\"ENG\"]\n");
    let triaged = triage(&settings, &[(1, "Todo")]).await;

    let report = triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;

    assert!(
        matches!(report.notices[..], [PickupNotice::NotConnected { .. }]),
        "{report:#?}"
    );
    let view = triaged.fixture.view("triage").await;
    assert_eq!(view.latest.unwrap().outcome, RunOutcome::Succeeded);
    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_left_out_more_than_it_names_archives_nothing() {
    let settings = TRIAGE.replace("prompt", "max_active = 1\nprompt");
    let triaged = triage(&settings, &[(1, "Todo")]).await;
    let many: Vec<_> = (2..=53).map(|number| (number, "Todo")).collect();

    let report = triaged.run_at(T0 + MINUTE, &many).await;

    assert_eq!(report.more_left_out, 1, "{report:#?}");
    assert_eq!(report.notices, []);
    turn_over(&triaged.fixture, report.started[0].session).await;
    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_for_another_marker_than_the_workspaces_says_nothing_of_it() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    let fixture = &triaged.fixture;
    fixture.merge(&TRIAGE.replace("Todo", "Sort"));
    fixture.enable_declared("triage").await;
    triaged.run_at(T0 + MINUTE, &[(1, "Todo")]).await;

    fixture.merge(TRIAGE);
    fixture.enable_declared("triage").await;

    assert!(triaged.stays_at(T0 + 2 * MINUTE).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_ticket_put_back_is_triaged_again_and_that_workspace_goes_too() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;
    assert!(!triaged.stays_at(T0 + 2 * MINUTE).await);

    let again = triaged.run_at(T0 + 3 * MINUTE, &[(1, "Todo")]).await;
    let second = again.started[0].clone();
    turn_over(&triaged.fixture, second.session).await;
    triaged.run_at(T0 + 4 * MINUTE, &[(1, "Waiting")]).await;
    triaged.fixture.tick(T0 + 5 * MINUTE).await;

    assert!(!live(&triaged.fixture, second.workspace));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_finds_the_ticket_marked_again_while_the_archive_is_decided_wins() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    triaged.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;
    let paused = pause_at(&triaged.fixture, PauseAt::BeforeArchive);
    let shared = Arc::clone(&triaged.fixture.shared);
    triaged.fixture.at(T0 + 2 * MINUTE);
    let tick = tokio::spawn(async move {
        crate::automation::engine::tick_once(&shared, T0 + 2 * MINUTE).await;
    });
    paused.reached.notified().await;

    triaged.run_at(T0 + 3 * MINUTE, &[(1, "Todo")]).await;
    paused.resume.notify_one();
    tick.await.unwrap();

    assert!(live(&triaged.fixture, triaged.workspace));
}

/// The first triage Workspace of an issue, restored after it went, and the
/// second one, triaged since, with a run that found the issue marked and named
/// the first as holding it.
async fn held_by_a_restored_one() -> (Triaged, WorkspaceId) {
    let first = triage(TRIAGE, &[(1, "Todo")]).await;
    first.run_at(T0 + MINUTE, &[(1, "Waiting")]).await;
    assert!(!first.stays_at(T0 + 2 * MINUTE).await);
    let again = first.run_at(T0 + 3 * MINUTE, &[(1, "Todo")]).await;
    let second = again.started[0].clone();
    turn_over(&first.fixture, second.session).await;
    let restore = Request::RestoreWorkspace {
        workspace: first.workspace,
    };
    ops::handle(&first.fixture.shared, restore).await.unwrap();

    let report = first.run_at(T0 + 4 * MINUTE, &[(1, "Todo")]).await;
    let holder = LeftOutReason::Taken {
        workspace: first.workspace,
    };
    assert_eq!(report.left_out[0].reason, holder, "{report:#?}");
    (first, second.workspace)
}

#[tokio::test(flavor = "multi_thread")]
async fn an_earlier_workspace_holding_the_same_issue_hides_no_marker() {
    let (first, second) = held_by_a_restored_one().await;

    first.fixture.tick(T0 + 5 * MINUTE).await;

    assert!(live(&first.fixture, second));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_holder_archived_after_the_run_hides_no_marker() {
    let (first, second) = held_by_a_restored_one().await;
    let archive = Request::ArchiveWorkspace {
        workspace: first.workspace,
    };
    ops::handle(&first.fixture.shared, archive).await.unwrap();

    first.fixture.tick(T0 + 5 * MINUTE).await;

    assert!(live(&first.fixture, second));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_holder_deleted_after_the_run_counts_as_marked() {
    let (first, second) = held_by_a_restored_one().await;
    let delete = Request::DeleteWorkspace {
        workspace: first.workspace,
    };
    ops::handle(&first.fixture.shared, delete).await.unwrap();

    first.fixture.tick(T0 + 5 * MINUTE).await;

    assert!(live(&first.fixture, second));
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_restart_only_a_run_begun_since_the_start_counts() {
    let triaged = triage(TRIAGE, &[(1, "Todo")]).await;
    offered(&triaged.fixture, &[(1, "Waiting")]);
    conversation::forget_turns(&triaged.fixture.shared, triaged.session);
    assert!(triaged.stays_at(T0 + 10 * MINUTE).await);

    triaged.run_at(T0 + 11 * MINUTE, &[(1, "Waiting")]).await;

    assert!(!triaged.stays_at(T0 + 11 * MINUTE + 1_000).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_batch_block_brought_forward_while_its_session_works_starts_nothing_once() {
    let settings = format!(
        "{BATCH_TRIAGE}\n[automations.build]\nevery = \"15m\"\nissues = \"Build\"\nprompt = \"/build\"\n"
    );
    let fixture = picking_the_script(&settings).await;
    fixture.enable_declared("build").await;
    offered(&fixture, &[(1, "Build")]);
    let build = run_to_end(&fixture, "build").await.started[0].clone();
    turn_over(&fixture, build.session).await;
    fixture.at(T0 + MINUTE);
    let batch = triage_on(fixture, &[(1, "Build"), (2, "Todo")]).await;
    let shared = &batch.fixture.shared;
    conversation::turn(shared, batch.session, true);
    batch.fixture.at(T0 + 2 * MINUTE);
    conversation::turn(shared, build.session, true);
    conversation::turn(shared, build.session, false);
    offered(&batch.fixture, &[(1, "Build"), (2, "Todo"), (3, "Todo")]);

    batch.fixture.tick(T0 + 3 * MINUTE).await;
    let report = report_of(&batch.fixture, "triage").await;
    batch.fixture.tick(T0 + 4 * MINUTE).await;
    batch.fixture.tick(T0 + 5 * MINUTE).await;

    assert_eq!(report.started, []);
    assert_eq!(batch.fixture.runs("triage"), 2);
}
