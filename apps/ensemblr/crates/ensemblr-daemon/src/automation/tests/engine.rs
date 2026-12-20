//! The engine's firing rules (ADR 0250, ADR 0021): one run per due automation,
//! one catch-up run for any number of missed ticks, nothing on a clock that
//! went back, a skipped tick consumed, one run at a time per Project.

use ensemblr_core::automation::interval::Cause;
use ensemblr_core::automation::state::AutomationState;
use ensemblr_protocol::RunOutcome;

use super::fixture::{Fixture, MINUTE, T0, git, name, settings};
use crate::automation::{engine, store};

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
async fn an_automation_that_is_not_due_does_not_run() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;

    fixture.tick(T0 + MINUTE / 2).await;

    assert_eq!(fixture.runs("job"), 0);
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
        std::sync::Arc::downgrade(&fixture.shared),
        std::time::Duration::from_millis(50),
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
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
}

#[tokio::test]
async fn a_tick_that_waited_for_the_gate_does_not_repeat_a_run_recorded_meanwhile() {
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
    let gate = fixture.shared.automations.gate(fixture.project);
    let held = gate.lock().await;
    let ticking = tokio::spawn({
        let shared = std::sync::Arc::clone(&fixture.shared);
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
        std::sync::Arc::downgrade(&fixture.shared),
        std::time::Duration::from_secs(3_600),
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
        std::sync::Arc::downgrade(&fixture.shared),
        std::time::Duration::from_millis(50),
    ));
    settle().await;
    assert!(!fixture.shared.automations.engine_wanted());

    fixture.at(T0 + 5 * MINUTE);
    let command = fixture.view("job").await.command;
    fixture.enable("job", &command).await.unwrap();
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
    assert!(view.command.contains("s/hello/evil/"), "{}", view.command);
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

#[tokio::test]
async fn a_project_without_verified_settings_retries_its_fetch_no_oftener_than_every_five_minutes()
{
    let fixture = Fixture::new(&one("echo hello")).await;
    fixture.enable_declared("job").await;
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

    fixture.tick(T0 + MINUTE + 1_000).await;
    assert_eq!(fixture.runs("job"), 0, "retried before five minutes");

    fixture.tick(T0 + 6 * MINUTE).await;
    assert_eq!(fixture.runs("job"), 1);
    assert_eq!(
        fixture.latest("job").map(|run| run.outcome),
        Some(RunOutcome::FetchFailed)
    );
    let failing = store::failing(&fixture.shared.state.store(), fixture.project).unwrap();
    assert!(failing.contains(&name("job")), "{failing:?}");

    fixture.tick(T0 + 6 * MINUTE + 30_000).await;
    assert_eq!(fixture.runs("job"), 1, "retried again within five minutes");

    fixture.tick(T0 + 12 * MINUTE).await;
    assert_eq!(fixture.runs("job"), 2);
}
