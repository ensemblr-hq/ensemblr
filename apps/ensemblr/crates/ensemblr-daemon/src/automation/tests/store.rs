//! The store: its migration, the transaction that writes a run with its
//! firing, retention and the sweep a restarted daemon makes.

use ensemblr_core::AutomationRunId;
use ensemblr_core::automation::interval::Cause;
use ensemblr_core::automation::state::Fingerprint;
use ensemblr_protocol::{AutomationRunView, RunOutcome};

use super::fixture::{Fixture, T0, name, settings};
use crate::automation::{engine, places, run, store};
use crate::store::{SCHEMA_VERSION, Store};

/// A run of `job`, queued at `queued_at`, in `outcome`.
fn a_run(queued_at: i64, outcome: RunOutcome) -> AutomationRunView {
    AutomationRunView {
        id: AutomationRunId::from_uuid(uuid::Uuid::now_v7()),
        automation: name("job"),
        cause: Cause::Interval,
        outcome,
        queued_at,
        started_at: None,
        ended_at: None,
        exit_code: None,
        reason: None,
        pickup: None,
    }
}

/// A daemon whose Project declares one automation, `job`.
///
/// # Returns
///
/// The fixture.
async fn fixture() -> Fixture {
    Fixture::new(&settings(&[("job", "1m", "echo hello", "30s")])).await
}

#[test]
fn the_migration_makes_the_automation_tables_in_a_fresh_store() {
    let directory = tempfile::tempdir().unwrap();
    let opened = Store::open(&directory.path().join("store.sqlite3")).unwrap();

    let tables: Vec<String> = opened
        .read(|connection| {
            let mut query = connection.prepare(
                "SELECT name FROM sqlite_schema WHERE name LIKE 'automation_%' AND type = 'table' ORDER BY name",
            )?;
            let rows = query.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .unwrap();
    let version: u32 = opened
        .read(|connection| {
            Ok(connection.pragma_query_value(None, "user_version", |row| row.get(0))?)
        })
        .unwrap();

    assert_eq!(
        tables,
        [
            "automation_approved_links",
            "automation_approved_repository",
            "automation_charges",
            "automation_checkout",
            "automation_enabled",
            "automation_groups",
            "automation_interrupted",
            "automation_pickup_runs",
            "automation_runs",
            "automation_state"
        ]
    );
    assert_eq!(version, SCHEMA_VERSION);
}

#[tokio::test]
async fn the_last_fired_time_and_the_run_record_commit_together() {
    let fixture = fixture().await;
    let first = a_run(T0, RunOutcome::Succeeded);
    let mut store_guard = fixture.shared.state.store();
    store::record_run(&mut store_guard, fixture.project, &first, T0, None).unwrap();

    let duplicate = AutomationRunView {
        queued_at: T0 + 10,
        ..first.clone()
    };
    let refused = store::record_run(&mut store_guard, fixture.project, &duplicate, T0 + 10, None);

    assert!(refused.is_err());
    let fired = store::last_fired(&store_guard, fixture.project).unwrap();
    assert_eq!(fired.get(&name("job")), Some(&T0));
}

#[tokio::test]
async fn retention_keeps_the_last_50_runs_and_their_logs() {
    let fixture = fixture().await;
    let runs: Vec<_> = (0..55)
        .map(|index| a_run(T0 + index, RunOutcome::Succeeded))
        .collect();
    std::fs::create_dir_all(places::runs_dir(
        &fixture.shared.config.places,
        fixture.project,
    ))
    .unwrap();
    for run in &runs {
        let log = places::run_log(&fixture.shared.config.places, fixture.project, run.id);
        std::fs::write(log, "log").unwrap();
        run::record(&fixture.shared, fixture.project, run, run.queued_at)
            .unwrap_or_else(|_| panic!("record"));
    }

    assert_eq!(fixture.runs("job"), 50);
    for (index, run) in runs.iter().enumerate() {
        let log = places::run_log(&fixture.shared.config.places, fixture.project, run.id);
        assert_eq!(log.exists(), index >= 5, "run {index}");
    }
    let newest = store::latest(&fixture.shared.state.store(), fixture.project).unwrap();
    assert_eq!(newest[&name("job")].id, runs[54].id);
}

/// How many pickup records the store holds.
fn reports(store: &Store) -> u32 {
    store
        .read(|connection| {
            Ok(
                connection.query_row("SELECT count(*) FROM automation_pickup_runs", [], |row| {
                    row.get(0)
                })?,
            )
        })
        .unwrap()
}

#[tokio::test]
async fn a_pickups_record_goes_with_its_run_and_with_its_project() {
    let fixture = fixture().await;
    let project = fixture.project.to_string();
    for index in 0..55 {
        let run = a_run(T0 + index, RunOutcome::Succeeded);
        run::record(&fixture.shared, fixture.project, &run, run.queued_at)
            .unwrap_or_else(|_| panic!("record"));
        fixture
            .shared
            .state
            .store()
            .local(|sql| {
                sql.execute(
                    "INSERT INTO automation_pickup_runs (run, project, report)
                     VALUES (?1, ?2, '{}')",
                    [run.id.to_string(), project.clone()],
                )?;
                Ok(())
            })
            .unwrap();
    }
    let last = a_run(T0 + 60, RunOutcome::Succeeded);
    run::record(&fixture.shared, fixture.project, &last, last.queued_at)
        .unwrap_or_else(|_| panic!("record"));
    assert_eq!(reports(&fixture.shared.state.store()), 49);

    store::drop_project(&mut fixture.shared.state.store(), fixture.project).unwrap();

    assert_eq!(reports(&fixture.shared.state.store()), 0);
}

#[tokio::test]
async fn runs_left_running_by_a_stopped_daemon_are_marked_cancelled() {
    let fixture = fixture().await;
    let stale = a_run(T0, RunOutcome::Running);
    let waiting = a_run(T0 + 1, RunOutcome::Queued);
    for run in [&stale, &waiting] {
        store::record_run(
            &mut fixture.shared.state.store(),
            fixture.project,
            run,
            T0,
            None,
        )
        .unwrap();
    }
    assert!(
        store::active(&fixture.shared.state.store(), fixture.project)
            .unwrap()
            .is_some()
    );
    fixture.at(T0 + 500);

    engine::sweep(&fixture.shared);

    let guard = fixture.shared.state.store();
    assert!(store::active(&guard, fixture.project).unwrap().is_none());
    let found = store::run(&guard, fixture.project, name("job"), Some(stale.id))
        .unwrap()
        .unwrap();
    assert_eq!(found.outcome, RunOutcome::Cancelled);
    assert_eq!(found.reason.as_deref(), Some(store::STOPPED_REASON));
    assert_eq!(found.ended_at, Some(T0 + 500));
}

#[tokio::test]
async fn retention_and_latest_follow_the_order_runs_were_recorded_not_the_clock() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    for index in 0..50 {
        let run = a_run(T0 + 1_000 + index, RunOutcome::Succeeded);
        store::record_run(&mut guard, fixture.project, &run, run.queued_at, None).unwrap();
    }
    let earlier = a_run(T0, RunOutcome::Queued);

    let pruned = store::record_run(&mut guard, fixture.project, &earlier, T0, None).unwrap();

    assert_eq!(pruned.len(), 1);
    assert!(!pruned.contains(&earlier.id), "the new run was pruned");
    let latest = store::latest(&guard, fixture.project).unwrap();
    assert_eq!(latest[&name("job")].id, earlier.id);
    assert_eq!(
        store::active(&guard, fixture.project)
            .unwrap()
            .map(|(_, run)| run),
        Some(earlier.id)
    );
}

#[tokio::test]
async fn retention_never_deletes_a_queued_or_running_run() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let waiting = a_run(T0, RunOutcome::Queued);
    store::record_run(&mut guard, fixture.project, &waiting, T0, None).unwrap();
    for index in 1..=60 {
        let run = a_run(T0 + index, RunOutcome::Succeeded);
        store::record_run(&mut guard, fixture.project, &run, run.queued_at, None).unwrap();
    }

    assert_eq!(
        store::active(&guard, fixture.project)
            .unwrap()
            .map(|(_, run)| run),
        Some(waiting.id)
    );
}

#[tokio::test]
async fn failing_stays_until_a_run_succeeds_whatever_runs_come_between() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let failed = a_run(T0, RunOutcome::FetchFailed);
    store::record_run(&mut guard, fixture.project, &failed, T0, None).unwrap();
    assert!(
        store::failing(&guard, fixture.project)
            .unwrap()
            .contains(&name("job"))
    );

    let retry = a_run(T0 + 1, RunOutcome::Queued);
    store::record_run(&mut guard, fixture.project, &retry, T0 + 1, None).unwrap();
    let cancelled = run::ended_of(None, T0 + 2);
    store::finish_run(&mut guard, retry.id, &cancelled).unwrap();
    assert_eq!(cancelled.outcome, RunOutcome::Cancelled);
    assert!(
        store::failing(&guard, fixture.project)
            .unwrap()
            .contains(&name("job")),
        "a cancelled retry doesn't clear it"
    );

    let good = a_run(T0 + 3, RunOutcome::Queued);
    store::record_run(&mut guard, fixture.project, &good, T0 + 3, None).unwrap();
    let ended = store::Ended {
        outcome: RunOutcome::Succeeded,
        started_at: None,
        finished_at: T0 + 4,
        exit_code: Some(0),
        reason: None,
    };
    store::finish_run(&mut guard, good.id, &ended).unwrap();

    assert!(store::failing(&guard, fixture.project).unwrap().is_empty());
}

#[tokio::test]
async fn an_invalidation_stays_until_the_user_enables_the_automation_again() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let approved = ensemblr_core::automation::declaration::command_fingerprint("echo hello");
    store::enable(&mut guard, fixture.project, name("job"), approved, None, T0).unwrap();

    store::put_checkout(&mut guard, fixture.project, "abc", "", &[name("job")]).unwrap();
    assert!(store::enabled(&guard, fixture.project).unwrap()[&name("job")].invalidated);

    store::enable(
        &mut guard,
        fixture.project,
        name("job"),
        approved,
        None,
        T0 + 1,
    )
    .unwrap();
    assert!(!store::enabled(&guard, fixture.project).unwrap()[&name("job")].invalidated);
}

#[tokio::test]
async fn enabling_again_keeps_failing_until_a_run_succeeds() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let approved = ensemblr_core::automation::declaration::command_fingerprint("echo hello");
    store::enable(&mut guard, fixture.project, name("job"), approved, None, T0).unwrap();
    let failed = a_run(T0 + 1, RunOutcome::FetchFailed);
    store::record_run(&mut guard, fixture.project, &failed, T0 + 1, None).unwrap();
    assert!(
        store::failing(&guard, fixture.project)
            .unwrap()
            .contains(&name("job"))
    );

    store::enable(
        &mut guard,
        fixture.project,
        name("job"),
        approved,
        None,
        T0 + 2,
    )
    .unwrap();

    assert!(
        store::failing(&guard, fixture.project)
            .unwrap()
            .contains(&name("job"))
    );
    let fired = store::last_fired(&guard, fixture.project).unwrap();
    assert_eq!(fired.get(&name("job")), Some(&(T0 + 2)));
}

#[tokio::test]
async fn a_failure_that_lands_after_the_state_row_went_still_sets_failing() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let approved = ensemblr_core::automation::declaration::command_fingerprint("echo hello");
    store::enable(&mut guard, fixture.project, name("job"), approved, None, T0).unwrap();
    let run = a_run(T0 + 1, RunOutcome::Running);
    store::record_run(&mut guard, fixture.project, &run, T0 + 1, None).unwrap();
    guard
        .local(|sql| {
            sql.execute("DELETE FROM automation_state", [])?;
            Ok(())
        })
        .unwrap();

    let ended = store::Ended {
        outcome: RunOutcome::Failed,
        started_at: Some(T0 + 1),
        finished_at: T0 + 2,
        exit_code: Some(1),
        reason: None,
    };
    store::finish_run(&mut guard, run.id, &ended).unwrap();

    assert!(
        store::failing(&guard, fixture.project)
            .unwrap()
            .contains(&name("job"))
    );
}

#[tokio::test]
async fn the_verified_settings_and_the_invalidated_approvals_are_kept_together() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let approved = ensemblr_core::automation::declaration::command_fingerprint("echo hello");
    store::enable(&mut guard, fixture.project, name("job"), approved, None, T0).unwrap();

    store::put_checkout(
        &mut guard,
        fixture.project,
        "abc",
        "x = 1\n",
        &[name("job")],
    )
    .unwrap();

    assert_eq!(
        store::checkout(&guard, fixture.project).unwrap(),
        Some(("abc".to_owned(), "x = 1\n".to_owned()))
    );
    assert!(store::enabled(&guard, fixture.project).unwrap()[&name("job")].invalidated);
}

#[tokio::test]
async fn an_invalidated_approval_does_not_keep_the_engine_awake() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let approved = ensemblr_core::automation::declaration::command_fingerprint("echo hello");
    store::enable(&mut guard, fixture.project, name("job"), approved, None, T0).unwrap();
    assert_eq!(store::enabled_projects(&guard).unwrap(), [fixture.project]);

    store::put_checkout(&mut guard, fixture.project, "abc", "", &[name("job")]).unwrap();

    assert_eq!(store::enabled_projects(&guard).unwrap(), []);
}

#[tokio::test]
async fn a_commands_approval_needs_no_repository_and_a_pickups_does() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let command = ensemblr_core::automation::declaration::command_fingerprint("echo hello");
    let pickup = Fingerprint {
        links: Some([1; 32]),
        ..command
    };
    store::enable(&mut guard, fixture.project, name("job"), command, None, T0).unwrap();
    store::enable(&mut guard, fixture.project, name("work"), pickup, None, T0).unwrap();
    let approvals = store::enabled(&guard, fixture.project).unwrap();
    assert_eq!(approvals[&name("job")].fingerprint, command);
    assert!(approvals[&name("work")].approves(pickup));

    guard
        .local(|sql| {
            sql.execute("DELETE FROM automation_approved_repository", [])?;
            Ok(())
        })
        .unwrap();
    let approvals = store::enabled(&guard, fixture.project).unwrap();
    assert!(approvals[&name("job")].approves(command));
    assert!(!approvals[&name("work")].approves(pickup));
}

#[tokio::test]
async fn runs_of_one_name_page_by_record_order() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let runs: Vec<_> = (0..43)
        .map(|index| AutomationRunView {
            automation: name(if index % 2 == 0 { "job" } else { "daily" }),
            ..a_run(T0 - index, RunOutcome::Succeeded)
        })
        .collect();
    for run in &runs {
        store::record_run(&mut guard, fixture.project, run, T0, None).unwrap();
    }
    let (page, next) = store::runs_before(&guard, fixture.project, name("daily"), None)
        .unwrap()
        .unwrap();
    let daily = runs
        .iter()
        .rev()
        .filter(|run| run.automation == name("daily"));
    assert_eq!(
        page.iter().map(|run| run.id).collect::<Vec<_>>(),
        daily.take(20).map(|run| run.id).collect::<Vec<_>>()
    );
    let (last, end) = store::runs_before(&guard, fixture.project, name("daily"), next)
        .unwrap()
        .unwrap();
    assert_eq!(last.len(), 1);
    assert_eq!(end, None);
}

#[tokio::test]
async fn runs_reject_foreign_and_pruned_cursors() {
    let fixture = fixture().await;
    let mut guard = fixture.shared.state.store();
    let first = a_run(T0, RunOutcome::Succeeded);
    store::record_run(&mut guard, fixture.project, &first, T0, None).unwrap();
    assert!(
        store::runs_before(&guard, fixture.project, name("other"), Some(first.id))
            .unwrap()
            .is_none()
    );
    let foreign = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::now_v7());
    assert!(
        store::runs_before(&guard, foreign, first.automation, Some(first.id))
            .unwrap()
            .is_none()
    );
    for index in 0..50 {
        store::record_run(
            &mut guard,
            fixture.project,
            &a_run(T0 + index, RunOutcome::Succeeded),
            T0,
            None,
        )
        .unwrap();
    }
    assert!(
        store::runs_before(&guard, fixture.project, first.automation, Some(first.id))
            .unwrap()
            .is_none()
    );
}
