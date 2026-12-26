//! The engine's firing rules (ADR 0250, ADR 0021): one run per due automation,
//! one catch-up run for any number of missed ticks, nothing on a clock that
//! went back, a skipped tick consumed, one run at a time per Project.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::automation::interval::Cause;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_protocol::{AutomationRequest, Request, Response, RunOutcome};

use super::fixture::{Fixture, MINUTE, T0, command_of, git, name, settings};
use crate::automation::{engine, store};
use crate::ops;

/// A settings file with one automation, `job`, every minute.
fn one(command: &str) -> String {
    settings(&[("job", "1m", command, "30s")])
}

#[tokio::test]
async fn a_due_automation_runs_once() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;

    fixture.tick(T0 + MINUTE + 1_000).await;
    let run = fixture.wait_ended("job").await;
    fixture.tick(T0 + MINUTE + 2_000).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded);
    assert_eq!(run.cause, Cause::Interval);
    assert_eq!(run.exit_code, Some(0));
    assert_eq!(fixture.runs("job"), 1);
    assert!(fixture.log_text("job").await.contains("hello"));
}

#[tokio::test]
async fn a_tick_waits_for_the_tick_the_engines_own_loop_holds_and_then_fires() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    assert!(fixture.shared.automations.claim_tick(fixture.project));
    fixture.at(T0 + MINUTE + 1_000);
    let ticking = tokio::spawn({
        let shared = Arc::clone(&fixture.shared);
        async move { engine::tick_once(&shared, T0 + MINUTE + 1_000).await }
    });
    settle().await;

    assert!(!ticking.is_finished(), "the tick didn't wait for the claim");
    assert_eq!(fixture.runs("job"), 0);
    fixture.shared.automations.release_tick(fixture.project);
    ticking.await.unwrap();

    assert_eq!(fixture.runs("job"), 1, "the tick left out by the claim");
}

#[tokio::test]
async fn an_automation_that_is_not_due_does_not_run() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;

    fixture.tick(T0 + MINUTE / 2).await;

    assert_eq!(fixture.runs("job"), 0);
}

#[tokio::test]
async fn a_tick_a_few_milliseconds_early_runs_it() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;

    fixture.tick(T0 + MINUTE - 3).await;
    let run = fixture.wait_ended("job").await;

    assert_eq!(run.cause, Cause::Interval);
    assert_eq!(fixture.runs("job"), 1);
}

#[tokio::test]
async fn a_long_gap_fires_one_catch_up_run() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;

    fixture.tick(T0 + 40 * MINUTE).await;
    let run = fixture.wait_ended("job").await;
    fixture.tick(T0 + 40 * MINUTE + 1_000).await;

    assert_eq!(run.cause, Cause::CatchUp);
    assert_eq!(fixture.runs("job"), 1);
}

#[tokio::test]
async fn a_clock_that_went_back_fires_nothing_and_moves_last_fired_back() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    fixture.wait_ended("job").await;

    fixture.tick(T0 + 5_000).await;

    assert_eq!(fixture.runs("job"), 1);
    assert_eq!(fixture.view("job").await.last_fired_at, Some(T0 + 5_000));
}

#[tokio::test]
async fn a_due_tick_while_a_run_is_going_is_skipped_and_consumed() {
    let fixture = Fixture::new(&one("sleep 3")).await;
    fixture.enable_declared("job").await;
    fixture.tick(T0 + MINUTE + 1_000).await;
    assert!(fixture.list().await.busy);

    fixture.tick(T0 + 2 * MINUTE + 2_000).await;

    assert_eq!(fixture.runs("job"), 1);
    assert_eq!(
        fixture.view("job").await.last_fired_at,
        Some(T0 + 2 * MINUTE + 2_000)
    );
}

#[tokio::test]
async fn two_automations_due_at_once_run_one_and_skip_the_other() {
    let both = settings(&[
        ("alpha", "1m", "echo alpha", "30s"),
        ("beta", "1m", "echo beta", "30s"),
    ]);
    let fixture = Fixture::new(&both).await;
    fixture.enable_declared("alpha").await;
    fixture.enable_declared("beta").await;

    fixture.tick(T0 + MINUTE + 1_000).await;
    fixture.wait_ended("alpha").await;

    assert_eq!(fixture.runs("alpha"), 1);
    assert_eq!(fixture.runs("beta"), 0);
    assert_eq!(
        fixture.view("beta").await.last_fired_at,
        Some(T0 + MINUTE + 1_000)
    );
}

#[tokio::test]
async fn a_merged_change_landing_mid_run_leaves_the_running_revision_and_is_read_at_the_next_run() {
    let fixture = Fixture::new(&one("sleep 3")).await;
    fixture.enable_declared("job").await;
    let running_revision = git(&fixture.checkout(), &["rev-parse", "HEAD"]);
    fixture.tick(T0 + MINUTE + 1_000).await;
    assert!(fixture.list().await.busy);

    fixture.merge(&settings(&[("job", "5m", "sleep 3", "30s")]));
    let during = fixture.refresh().await;

    assert!(during.busy);
    assert_eq!(
        git(&fixture.checkout(), &["rev-parse", "HEAD"]),
        running_revision
    );
    assert_eq!(fixture.view("job").await.every.to_string(), "1m");

    fixture.wait_ended("job").await;
    fixture.tick(T0 + 3 * MINUTE).await;

    assert_eq!(fixture.runs("job"), 1);
    assert_eq!(fixture.view("job").await.every.to_string(), "5m");
}

#[tokio::test]
async fn a_failed_fetch_records_a_failed_run_and_runs_nothing() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let gone = fixture.temp.path().join("remote.gone");
    std::fs::rename(fixture.remote(), &gone).unwrap();

    fixture.tick(T0 + MINUTE + 1_000).await;

    let run = fixture.latest("job").unwrap();
    assert_eq!(run.outcome, RunOutcome::FetchFailed);
    assert!(run.reason.is_some_and(|reason| !reason.is_empty()));
    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);
    assert!(fixture.list().await.fetch_error.is_some());
    assert!(!fixture.list().await.busy);

    std::fs::rename(&gone, fixture.remote()).unwrap();
    fixture.tick(T0 + 2 * MINUTE + 2_000).await;
    let recovered = fixture.wait_ended("job").await;

    assert_eq!(recovered.outcome, RunOutcome::Succeeded);
    assert_eq!(fixture.view("job").await.state, AutomationState::On);
    assert_eq!(fixture.list().await.fetch_error, None);
}

#[tokio::test]
async fn the_engine_loop_runs_a_due_automation_by_itself() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.at(T0 + MINUTE + 1_000);

    let task = tokio::spawn(engine::run_loop(
        Arc::downgrade(&fixture.shared),
        Duration::from_millis(50),
    ));
    let run = fixture.wait_ended("job").await;
    task.abort();

    assert_eq!(run.outcome, RunOutcome::Succeeded);
}

#[tokio::test]
async fn a_run_past_its_timeout_is_recorded_as_timed_out_and_counts_as_failing() {
    let fixture = Fixture::new(&settings(&[("job", "1m", "sleep 30", "2s")])).await;
    fixture.enable_declared("job").await;

    fixture.tick(T0 + MINUTE + 1_000).await;
    let run = fixture.wait_ended("job").await;

    assert_eq!(run.outcome, RunOutcome::TimedOut);
    assert_eq!(run.reason.as_deref(), Some("timeout"));
    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);
    assert!(!fixture.list().await.busy);
}

/// Lets a spawned task run until it waits for something.
async fn settle() {
    tokio::time::sleep(Duration::from_millis(300)).await;
}

#[tokio::test]
async fn a_tick_that_waited_for_the_gate_does_not_repeat_a_run_recorded_meanwhile() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;
    let ticking = tokio::spawn({
        let shared = Arc::clone(&fixture.shared);
        async move { engine::tick_once(&shared, T0 + 2 * MINUTE).await }
    });
    settle().await;

    let recorded = ensemblr_protocol::AutomationRunView {
        id: ensemblr_core::AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation: name("job"),
        cause: Cause::RunNow,
        outcome: RunOutcome::Succeeded,
        queued_at: T0 + 2 * MINUTE,
        started_at: None,
        ended_at: Some(T0 + 2 * MINUTE),
        exit_code: Some(0),
        reason: None,
        pickup: None,
    };
    crate::automation::run::record(&fixture.shared, fixture.project, &recorded, T0 + 2 * MINUTE)
        .unwrap_or_else(|_| panic!("record"));
    drop(held);
    ticking.await.unwrap();

    assert_eq!(fixture.runs("job"), 1, "the waiting tick fired it again");
}

#[tokio::test]
async fn a_refused_start_does_not_consume_the_next_automations_due_tick() {
    let both = settings(&[
        ("alpha", "1m", "echo a", "30s"),
        ("beta", "1m", "echo b", "30s"),
    ]);
    let fixture = Fixture::new(&both).await;
    fixture.enable_declared("alpha").await;
    fixture.enable_declared("beta").await;
    fixture.merge(&settings(&[
        ("alpha", "10m", "echo a", "30s"),
        ("beta", "1m", "echo b", "30s"),
    ]));

    fixture.tick(T0 + MINUTE + 30_000).await;
    fixture.wait_ended("beta").await;

    assert_eq!(fixture.runs("alpha"), 0);
    assert_eq!(
        fixture.runs("beta"),
        1,
        "beta's tick was consumed by alpha's refusal"
    );
    assert_eq!(fixture.view("alpha").await.last_fired_at, None);
}

#[tokio::test]
async fn a_run_records_the_cause_the_fetched_interval_gives() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.merge(&settings(&[("job", "2m", "echo hello", "30s")]));

    fixture.tick(T0 + 3 * MINUTE).await;
    let run = fixture.wait_ended("job").await;

    assert_eq!(
        run.cause,
        Cause::Interval,
        "one missed tick of two minutes isn't a catch-up"
    );
}

#[tokio::test]
async fn the_engine_loop_fires_an_overdue_automation_at_startup_not_a_tick_later() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.at(T0 + 10 * MINUTE);

    let task = tokio::spawn(engine::run_loop(
        Arc::downgrade(&fixture.shared),
        Duration::from_secs(3_600),
    ));
    let run = fixture.wait_ended("job").await;
    task.abort();

    assert_eq!(run.cause, Cause::CatchUp);
}

#[tokio::test]
async fn the_engine_loop_sleeps_with_nothing_on_and_wakes_when_one_is_turned_on() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.refresh().await;
    let task = tokio::spawn(engine::run_loop(
        Arc::downgrade(&fixture.shared),
        Duration::from_millis(50),
    ));
    settle().await;
    assert!(!fixture.shared.automations.engine_wanted());

    fixture.at(T0 + 5 * MINUTE);
    let view = fixture.view("job").await;
    fixture.enable("job", command_of(&view)).await.unwrap();
    fixture.at(T0 + 10 * MINUTE);
    let run = fixture.wait_ended("job").await;
    task.abort();

    assert_eq!(run.outcome, RunOutcome::Succeeded);
}

#[tokio::test]
async fn a_missing_checkout_with_the_remote_down_is_not_fetched_before_it_is_due_and_fails_when_due()
 {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    std::fs::remove_dir_all(fixture.checkout()).unwrap();
    git(
        &fixture.users_checkout(),
        &["remote", "set-url", "origin", "/nonexistent/remote.git"],
    );
    fixture.shared.automations.forget_project(fixture.project);

    fixture.tick(T0 + 20_000).await;

    assert_eq!(fixture.runs("job"), 0);
    assert_eq!(
        fixture.list().await.fetch_error,
        None,
        "a not-yet-due tick fetched"
    );

    fixture.tick(T0 + MINUTE + 1_000).await;

    let run = fixture.latest("job").unwrap();
    assert_eq!(run.outcome, RunOutcome::FetchFailed);
    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);
}

#[tokio::test]
async fn a_run_that_edits_the_checkouts_settings_changes_no_declaration() {
    let fixture = Fixture::new(&one("sed -i.bak s/hello/evil/ .ensemblr/settings.toml")).await;
    fixture.enable_declared("job").await;

    fixture.tick(T0 + MINUTE + 1_000).await;
    fixture.wait_ended("job").await;
    fixture.shared.automations.forget_project(fixture.project);

    let view = fixture.view("job").await;
    let command = command_of(&view);
    assert!(command.contains("s/hello/evil/"), "{command}");
    assert_eq!(view.state, AutomationState::On);
}

#[tokio::test]
async fn a_tick_that_waited_for_the_gate_does_not_move_a_newer_firing_backwards() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.at(T0 + 10 * MINUTE);
    fixture.enable_declared("job").await;

    engine::tick_once(&fixture.shared, T0 + 9 * MINUTE).await;

    let fired = store::last_fired(&fixture.shared.state.store(), fixture.project).unwrap();
    assert_eq!(fired.get(&name("job")), None, "{fired:?}");
    assert_eq!(fixture.runs("job"), 0);
}

/// Turns the Project into one whose automation is on but whose checkout was
/// never verified, with the remote down.
///
/// # Arguments
///
/// * `fixture` - the daemon and Project to change.
///
/// # Panics
///
/// When the database delete fails, such as a missing table, or git can't
/// repoint the remote.
pub(super) fn without_verified_settings(fixture: &Fixture) {
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute("DELETE FROM automation_checkout", [])?;
            Ok(())
        })
        .unwrap();
    git(
        &fixture.users_checkout(),
        &["remote", "set-url", "origin", "/nonexistent/remote.git"],
    );
    fixture.shared.automations.forget_project(fixture.project);
}

#[tokio::test]
async fn a_project_without_verified_settings_retries_no_oftener_than_every_five_minutes_and_writes_nothing()
 {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    without_verified_settings(&fixture);
    let project = fixture.project;
    let automations = &fixture.shared.automations;

    fixture.tick(T0 + MINUTE + 1_000).await;
    assert!(
        fixture
            .list()
            .await
            .fetch_error
            .is_some_and(|error| error.contains("couldn't fetch")),
        "the first attempt is made at once"
    );
    automations.put_fetch_error(&fixture.shared, project, None);
    fixture.tick(T0 + 2 * MINUTE).await;
    assert_eq!(
        fixture.list().await.fetch_error.as_deref(),
        Some("the automation checkout hasn't been fetched yet"),
        "retried before five minutes passed"
    );
    automations.advance_monotonic(Duration::from_mins(5));
    fixture.tick(T0 + 3 * MINUTE).await;

    assert!(
        fixture
            .list()
            .await
            .fetch_error
            .is_some_and(|error| error.contains("couldn't fetch")),
        "not retried after five minutes"
    );
    assert_eq!(fixture.rows("automation_runs"), 0);
    assert_eq!(fixture.rows("automation_state"), 0);
    assert_eq!(fixture.rows("automation_checkout"), 0);
}

#[tokio::test]
async fn a_recovery_the_wall_clock_moving_back_cannot_suppress_is_still_paced_by_the_monotonic_clock()
 {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    without_verified_settings(&fixture);

    fixture.tick(T0 + MINUTE + 1_000).await;
    fixture
        .shared
        .automations
        .put_fetch_error(&fixture.shared, fixture.project, None);
    fixture.tick(T0 - 24 * 60 * MINUTE).await;

    assert_eq!(
        fixture.list().await.fetch_error.as_deref(),
        Some("the automation checkout hasn't been fetched yet"),
    );
    fixture
        .shared
        .automations
        .advance_monotonic(Duration::from_mins(5));
    fixture.tick(T0 - 24 * 60 * MINUTE + 1_000).await;
    assert!(
        fixture
            .list()
            .await
            .fetch_error
            .is_some_and(|error| error.contains("couldn't fetch")),
        "a clock that went back stalled the retry"
    );
}

#[tokio::test]
async fn a_recovery_that_waited_behind_a_removal_writes_no_rows_for_the_removed_project() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    without_verified_settings(&fixture);
    let held = fixture
        .shared
        .automations
        .gate(fixture.project)
        .lock_owned()
        .await;
    let (shared, project) = (Arc::clone(&fixture.shared), fixture.project);
    let removal = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { ops::handle(&shared, Request::RemoveProject { project }).await }
    });
    settle().await;
    let tick = tokio::spawn(async move { engine::tick_once(&shared, T0 + MINUTE + 1_000).await });
    settle().await;

    drop(held);
    let removed = removal.await.unwrap();
    tick.await.unwrap();

    assert!(matches!(removed, Ok(Response::Done)), "{removed:?}");
    assert_eq!(fixture.rows("automation_runs"), 0);
    assert_eq!(fixture.rows("automation_state"), 0);
    assert_eq!(fixture.rows("automation_checkout"), 0);
}

#[tokio::test]
async fn a_recovery_that_waited_behind_a_disable_does_not_fetch_and_writes_no_rows() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    without_verified_settings(&fixture);
    let held = fixture
        .shared
        .automations
        .gate(fixture.project)
        .lock_owned()
        .await;
    let (shared, project) = (Arc::clone(&fixture.shared), fixture.project);
    let disabling = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move {
            crate::automation::handle(
                &shared,
                AutomationRequest::Disable {
                    project,
                    automation: name("job"),
                },
            )
            .await
        }
    });
    settle().await;
    let tick = tokio::spawn({
        let shared = Arc::clone(&shared);
        async move { engine::tick_once(&shared, T0 + MINUTE + 1_000).await }
    });
    settle().await;

    drop(held);
    drop(disabling.await.unwrap());
    tick.await.unwrap();

    assert!(
        store::enabled(&fixture.shared.state.store(), project)
            .unwrap()
            .is_empty()
    );

    assert!(
        shared
            .automations
            .recovery_due(project, Duration::from_mins(5)),
        "a fetch was attempted for an automation that is off"
    );
    assert_eq!(fixture.rows("automation_runs"), 0);
    assert_eq!(fixture.rows("automation_state"), 0);
    assert_eq!(fixture.rows("automation_checkout"), 0);
}

#[tokio::test]
async fn a_merged_settings_file_that_does_not_parse_is_a_failed_fetch_that_keeps_the_declarations()
{
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.merge("not = = toml");

    fixture.tick(T0 + MINUTE + 1_000).await;

    let run = fixture.latest("job").unwrap();
    assert_eq!(run.outcome, RunOutcome::FetchFailed);
    assert_eq!(fixture.view("job").await.state, AutomationState::Failing);
    let error = fixture.list().await.fetch_error.unwrap();
    assert!(error.contains("doesn't parse"), "{error}");

    fixture.shared.automations.forget_project(fixture.project);
    fixture.merge(&one("echo hello"));
    fixture.tick(T0 + 2 * MINUTE + 2_000).await;

    assert_eq!(
        fixture.wait_ended("job").await.outcome,
        RunOutcome::Succeeded
    );
}

#[tokio::test]
async fn an_automation_whose_block_was_removed_is_fetched_again_every_five_minutes() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture.merge("");
    fixture.tick(T0 + MINUTE + 1_000).await;
    fixture.shared.automations.forget_project(fixture.project);
    fixture.tick(T0 + 2 * MINUTE).await;
    assert_eq!(fixture.list().await.automations.len(), 0);
    assert_eq!(fixture.runs("job"), 0);

    fixture.merge(&one("echo hello"));
    fixture.tick(T0 + 3 * MINUTE).await;
    assert_eq!(
        fixture.list().await.automations.len(),
        0,
        "fetched before five minutes passed"
    );
    fixture
        .shared
        .automations
        .advance_monotonic(Duration::from_mins(5));
    fixture.tick(T0 + 4 * MINUTE).await;

    assert_eq!(
        fixture.wait_ended("job").await.outcome,
        RunOutcome::Succeeded
    );
}

#[tokio::test]
async fn a_stored_settings_file_that_does_not_parse_is_fetched_again() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    fixture
        .shared
        .state
        .store()
        .local(|sql| {
            sql.execute(
                "UPDATE automation_checkout SET settings = 'not = = toml'",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    fixture.shared.automations.forget_project(fixture.project);

    fixture.tick(T0 + 1_000).await;

    assert_eq!(command_of(&fixture.view("job").await), "echo hello");
    assert_eq!(fixture.list().await.fetch_error, None);
}

#[tokio::test]
async fn a_checkout_a_killed_git_left_locked_is_made_again() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let cases: [&[&str]; 2] = [&["index.lock"], &["index.lock", "locked"]];

    for (locks, run) in cases.into_iter().zip(1..) {
        let git_dir = git(&fixture.checkout(), &["rev-parse", "--absolute-git-dir"]);
        for lock in locks {
            std::fs::write(std::path::Path::new(&git_dir).join(lock), "").unwrap();
        }

        fixture.tick(T0 + run * (MINUTE + 1_000)).await;
        let ended = fixture.wait_ended("job").await;

        assert_eq!(ended.outcome, RunOutcome::Succeeded, "{locks:?}");
        assert_eq!(fixture.runs("job"), run, "{locks:?}");
    }
}
