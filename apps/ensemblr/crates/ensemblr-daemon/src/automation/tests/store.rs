//! The store: its migration, the transaction that writes a run with its
//! firing, retention and the sweep a restarted daemon makes.

use ensemblr_core::automation::interval::Cause;
use ensemblr_core::AutomationRunId;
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
    }
}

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
        .read(|connection| Ok(connection.pragma_query_value(None, "user_version", |row| row.get(0))?))
        .unwrap();

    assert_eq!(
        tables,
        ["automation_enabled", "automation_runs", "automation_state"]
    );
    assert_eq!(version, SCHEMA_VERSION);
}

#[tokio::test]
async fn the_last_fired_time_and_the_run_record_commit_together() {
    let fixture = fixture().await;
    let first = a_run(T0, RunOutcome::Succeeded);
    let mut store_guard = fixture.shared.state.store();
    store::record_run(&mut store_guard, fixture.project, &first, T0).unwrap();

    let duplicate = AutomationRunView {
        queued_at: T0 + 10,
        ..first.clone()
    };
    let refused = store::record_run(&mut store_guard, fixture.project, &duplicate, T0 + 10);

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
    std::fs::create_dir_all(places::runs_dir(&fixture.shared.config.places, fixture.project))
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

#[tokio::test]
async fn runs_left_running_by_a_stopped_daemon_are_marked_cancelled() {
    let fixture = fixture().await;
    let stale = a_run(T0, RunOutcome::Running);
    let waiting = a_run(T0 + 1, RunOutcome::Queued);
    for run in [&stale, &waiting] {
        store::record_run(&mut fixture.shared.state.store(), fixture.project, run, T0).unwrap();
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
