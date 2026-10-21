//! Automations, their Runs and the meta the daemon keeps beside the log,
//! through the store's public API.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use common::{name, store, task, task_id};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, Folder, FolderMode, MachineId,
    Run, RunCause, RunId, RunMachines, RunOutcome, TaskDefinition, Trigger, TriggerKind,
    WebhookSecret,
};
use concierge_event::{AutomationEvent, Clock, Event, TaskEvent};
use concierge_store::{Store, StoreError};
use uuid::Uuid;

const SECRET: &str = "k3Yq-9ZpL_x0AbCdEfGhIjKlMnOpQrSt";

fn automation(n: u128, home: MachineId, trigger: Trigger) -> Automation {
    let definition = TaskDefinition::new(
        "Summarise my inbox",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    Automation::new(
        AutomationId::from_uuid(Uuid::from_u128(0x300 + n)),
        name("Inbox digest"),
        definition,
        trigger,
        RunMachines::one(home),
    )
}

fn run(n: u128, automation: &Automation) -> Run {
    Run::new(
        RunId::from_uuid(Uuid::from_u128(0x400 + n)),
        automation.id(),
        task_id(n),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    )
}

fn started(run: Run) -> Event {
    Event::Automation(AutomationEvent::RunStarted(run))
}

fn ended(run: Run, outcome: RunOutcome) -> Event {
    Event::Automation(AutomationEvent::RunEnded {
        run: run.id(),
        outcome,
    })
}

fn webhook() -> Trigger {
    Trigger::LocalWebhook(WebhookSecret::new(SECRET).unwrap())
}

#[test]
fn a_webhook_automation_keeps_its_secret_through_the_store() {
    let (_directory, mut store, _) = store();
    let saved = automation(1, store.machine(), webhook());

    store
        .append(Event::Automation(AutomationEvent::Saved(saved.clone())))
        .unwrap();

    let read = store.reader().unwrap().automations().unwrap();
    assert_eq!(read, [saved]);
    assert!(matches!(
        read[0].trigger(),
        Trigger::LocalWebhook(secret) if secret.as_str() == SECRET
    ));
}

#[test]
fn a_webhook_secret_is_redacted_in_debug_output_of_what_the_store_returns() {
    let (_directory, mut store, _) = store();
    let saved = automation(1, store.machine(), webhook());
    let recorded = store
        .append(Event::Automation(AutomationEvent::Saved(saved)))
        .unwrap();

    let shown = format!(
        "{recorded:?} {:?}",
        store.reader().unwrap().automations().unwrap()
    );

    assert!(!shown.contains(SECRET));
}

#[test]
fn a_webhook_secret_survives_reopening_the_database() {
    let (directory, mut store, _) = store();
    let saved = automation(1, store.machine(), webhook());
    store
        .append(Event::Automation(AutomationEvent::Saved(saved.clone())))
        .unwrap();
    drop(store);

    let reopened = Store::open(directory.path().join("concierge.db")).unwrap();

    assert_eq!(reopened.reader().unwrap().automations().unwrap(), [saved]);
}

#[test]
fn an_automation_turned_off_stays_off_through_the_store() {
    let (directory, mut store, _) = store();
    let off = automation(1, store.machine(), Trigger::LoginOrWake).with_enabled(false);
    store
        .append(Event::Automation(AutomationEvent::Saved(off.clone())))
        .unwrap();
    drop(store);

    let reopened = Store::open(directory.path().join("concierge.db")).unwrap();

    let read = reopened.reader().unwrap().automations().unwrap();
    assert_eq!(read, [off]);
    assert!(!read[0].enabled());
}

#[test]
fn run_history_lists_the_newest_run_first() {
    let (_directory, mut store, clock) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let (first, second, third) = (
        run(1, &automation),
        run(2, &automation),
        run(3, &automation),
    );
    for run in [first, second, third] {
        clock.set(clock_after(&clock));
        store.append(started(run)).unwrap();
    }

    let history = store
        .reader()
        .unwrap()
        .run_history(automation.id(), 10)
        .unwrap();

    let runs: Vec<Run> = history.iter().map(|summary| summary.run).collect();
    assert_eq!(runs, [third, second, first]);
    assert!(history[0].started > history[1].started);
    assert!(history[1].started > history[2].started);
}

fn clock_after(clock: &common::TestClock) -> u64 {
    clock.now_millis() + 1_000
}

#[test]
fn run_history_stops_at_the_limit() {
    let (_directory, mut store, clock) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let all: Vec<Run> = (1..=5).map(|n| run(n, &automation)).collect();
    for run in &all {
        clock.set(clock_after(&clock));
        store.append(started(*run)).unwrap();
    }

    let history = store
        .reader()
        .unwrap()
        .run_history(automation.id(), 2)
        .unwrap();

    let runs: Vec<Run> = history.iter().map(|summary| summary.run).collect();
    assert_eq!(runs, [all[4], all[3]]);
}

#[test]
fn a_run_that_has_not_ended_has_no_outcome() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    store.append(started(run(1, &automation))).unwrap();

    let history = store
        .reader()
        .unwrap()
        .run_history(automation.id(), 10)
        .unwrap();

    assert_eq!(history[0].outcome, None);
}

#[test]
fn unfinished_runs_lists_the_runs_with_no_outcome_of_any_automation() {
    let (_directory, mut store, clock) = store();
    let inbox = automation(1, store.machine(), Trigger::LoginOrWake);
    let other = automation(2, store.machine(), Trigger::TerminalCommand);
    let (open, closed, elsewhere) = (run(1, &inbox), run(2, &inbox), run(3, &other));
    store
        .append_all([
            started(open),
            started(closed),
            ended(closed, RunOutcome::Completed),
        ])
        .unwrap();
    clock.set(clock_after(&clock));
    store.append(started(elsewhere)).unwrap();

    let unfinished = store
        .reader()
        .unwrap()
        .unfinished_runs(store.machine())
        .unwrap();

    assert_eq!(unfinished, [open, elsewhere]);
}

#[test]
fn a_run_shows_how_it_ended() {
    let (_directory, mut store, clock) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let outcomes = [
        RunOutcome::Completed,
        RunOutcome::Failed,
        RunOutcome::Interrupted,
    ];
    for (n, outcome) in (1..).zip(outcomes) {
        clock.set(clock_after(&clock));
        let run = run(n, &automation);
        store
            .append_all([started(run), ended(run, outcome)])
            .unwrap();
    }

    let history = store
        .reader()
        .unwrap()
        .run_history(automation.id(), 10)
        .unwrap();

    let shown: Vec<Option<RunOutcome>> = history.iter().map(|summary| summary.outcome).collect();
    assert_eq!(
        shown,
        [
            Some(RunOutcome::Interrupted),
            Some(RunOutcome::Failed),
            Some(RunOutcome::Completed)
        ]
    );
}

#[test]
fn the_first_end_of_a_run_is_its_outcome() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let run = run(1, &automation);

    store
        .append_all([
            started(run),
            ended(run, RunOutcome::Interrupted),
            ended(run, RunOutcome::Completed),
        ])
        .unwrap();

    let history = store
        .reader()
        .unwrap()
        .run_history(automation.id(), 10)
        .unwrap();
    assert_eq!(history[0].outcome, Some(RunOutcome::Interrupted));
}

#[test]
fn a_run_of_a_live_task_does_not_report_its_task_deleted() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let run = run(1, &automation);
    store
        .append_all([started(run), Event::Task(TaskEvent::Created(task(1)))])
        .unwrap();

    let reader = store.reader().unwrap();

    let history = reader.run_history(automation.id(), 10).unwrap();
    assert!(!history[0].task_deleted);
    let found = reader.run_summary_of_task(task_id(1)).unwrap().unwrap();
    assert_eq!(found.run, run);
    assert!(!found.task_deleted);
}

#[test]
fn a_run_reports_its_task_deleted_once_the_task_is_deleted() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let run = run(1, &automation);
    store
        .append_all([
            started(run),
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::Deleted { task: task_id(1) }),
        ])
        .unwrap();
    store.rebuild_projections().unwrap();

    let reader = store.reader().unwrap();

    let history = reader.run_history(automation.id(), 10).unwrap();
    assert_eq!(history.len(), 1);
    assert!(history[0].task_deleted);
    assert!(
        reader
            .run_summary_of_task(task_id(1))
            .unwrap()
            .unwrap()
            .task_deleted
    );
}

#[test]
fn a_run_whose_task_was_never_recorded_reports_its_task_deleted() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let run = run(1, &automation);
    store.append(started(run)).unwrap();

    let history = store
        .reader()
        .unwrap()
        .run_history(automation.id(), 10)
        .unwrap();

    assert!(history[0].task_deleted);
}

#[test]
fn an_outcome_survives_reopening_and_rebuilding_the_projections() {
    let (directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let run = run(1, &automation);
    store
        .append_all([started(run), ended(run, RunOutcome::Failed)])
        .unwrap();
    store.rebuild_projections().unwrap();
    drop(store);

    let reopened = Store::open(directory.path().join("concierge.db")).unwrap();

    let history = reopened
        .reader()
        .unwrap()
        .run_history(automation.id(), 10)
        .unwrap();
    assert_eq!(history[0].outcome, Some(RunOutcome::Failed));
}

#[test]
fn a_task_started_by_an_automation_knows_its_run_and_another_task_has_none() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    let run = run(1, &automation);
    store
        .append_all([
            Event::Automation(AutomationEvent::Saved(automation.clone())),
            started(run),
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::Created(task(2))),
        ])
        .unwrap();

    let reader = store.reader().unwrap();

    assert_eq!(reader.run_of_task(task_id(1)).unwrap(), Some(run));
    assert_eq!(reader.run_of_task(task_id(2)).unwrap(), None);
    assert_eq!(
        reader.automation(automation.id()).unwrap(),
        Some(automation)
    );
}

#[test]
fn a_run_is_found_by_its_task_after_the_projections_rebuild_and_its_automation_goes() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), webhook());
    let run = run(1, &automation);
    store
        .append_all([
            Event::Automation(AutomationEvent::Saved(automation.clone())),
            started(run),
            Event::Automation(AutomationEvent::Deleted {
                automation: automation.id(),
            }),
        ])
        .unwrap();
    store.rebuild_projections().unwrap();

    let reader = store.reader().unwrap();

    assert_eq!(reader.run_of_task(task_id(1)).unwrap(), Some(run));
    assert_eq!(reader.automation(automation.id()).unwrap(), None);
}

#[test]
fn runs_and_their_outcomes_outlive_a_deleted_automation() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), webhook());
    let run = run(1, &automation);
    store
        .append_all([
            Event::Automation(AutomationEvent::Saved(automation.clone())),
            started(run),
            Event::Task(TaskEvent::Created(task(1))),
            ended(run, RunOutcome::Completed),
            Event::Automation(AutomationEvent::Deleted {
                automation: automation.id(),
            }),
        ])
        .unwrap();

    let reader = store.reader().unwrap();

    assert_eq!(reader.automations().unwrap(), Vec::new());
    let history = reader.run_history(automation.id(), 10).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].run, run);
    assert_eq!(history[0].outcome, Some(RunOutcome::Completed));
}

#[test]
fn rebuilding_after_saved_started_ended_and_deleted_gives_the_same_history() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine(), webhook());
    let run = run(1, &automation);
    store
        .append_all([
            Event::Automation(AutomationEvent::Saved(automation.clone())),
            started(run),
            ended(run, RunOutcome::Failed),
            Event::Automation(AutomationEvent::Deleted {
                automation: automation.id(),
            }),
        ])
        .unwrap();
    let before = store
        .reader()
        .unwrap()
        .run_history(automation.id(), 10)
        .unwrap();

    store.rebuild_projections().unwrap();

    let reader = store.reader().unwrap();
    assert_eq!(reader.run_history(automation.id(), 10).unwrap(), before);
    assert_eq!(reader.automations().unwrap(), Vec::new());
}

#[test]
fn meta_set_with_events_is_readable_and_survives_reopening() {
    let (directory, mut store, _) = store();
    let automation = automation(1, store.machine(), Trigger::LoginOrWake);
    assert_eq!(store.meta("schedule.last").unwrap(), None);

    store
        .append_with_meta(
            [started(run(1, &automation))],
            &[("schedule.last", "2026-10-08T09:00")],
        )
        .unwrap();
    assert_eq!(
        store.meta("schedule.last").unwrap().as_deref(),
        Some("2026-10-08T09:00")
    );
    drop(store);

    let reopened = Store::open(directory.path().join("concierge.db")).unwrap();
    assert_eq!(
        reopened.meta("schedule.last").unwrap().as_deref(),
        Some("2026-10-08T09:00")
    );
}

#[test]
fn meta_set_again_replaces_the_value() {
    let (_directory, mut store, _) = store();

    store
        .append_with_meta([], &[("schedule.last", "one")])
        .unwrap();
    store
        .append_with_meta([], &[("schedule.last", "two")])
        .unwrap();

    assert_eq!(store.meta("schedule.last").unwrap().as_deref(), Some("two"));
}

#[test]
fn meta_is_not_set_when_an_event_in_the_same_append_fails() {
    let (_directory, mut store, _) = store();
    let unwritable = Folder::new(OsStr::from_bytes(b"/home/me/\xff")).unwrap();

    let error = store
        .append_with_meta(
            [
                Event::Task(TaskEvent::Created(task(1))),
                Event::Task(TaskEvent::FolderAttached {
                    task: task_id(1),
                    folder: unwritable,
                    mode: FolderMode::ReadAndWrite,
                }),
            ],
            &[("schedule.last", "2026-10-08T09:00")],
        )
        .unwrap_err();

    assert!(matches!(error, StoreError::Unwritable { .. }));
    assert_eq!(store.meta("schedule.last").unwrap(), None);
    assert_eq!(store.reader().unwrap().tasks().unwrap(), Vec::new());
}

#[test]
fn meta_survives_rebuilding_the_projections() {
    let (_directory, mut store, _) = store();
    store
        .append_with_meta([], &[("schedule.last", "kept")])
        .unwrap();

    store.rebuild_projections().unwrap();

    assert_eq!(
        store.meta("schedule.last").unwrap().as_deref(),
        Some("kept")
    );
}

#[test]
fn the_keys_the_store_keeps_for_itself_cant_be_set_as_meta() {
    let (_directory, mut store, _) = store();
    let machine = store.machine();

    for key in ["machine", "projections"] {
        let error = store.append_with_meta([], &[(key, "x")]).unwrap_err();

        assert!(matches!(error, StoreError::Unwritable { .. }), "{key}");
    }
    assert_eq!(store.machine(), machine);
}

#[test]
fn unfinished_and_newest_runs_are_only_the_ones_each_machine_started() {
    let (directory, mut store, clock) = store();
    let inbox = automation(1, store.machine(), Trigger::LoginOrWake);
    let (mine, theirs) = (run(1, &inbox), run(2, &inbox));
    store.append(started(mine)).unwrap();
    let machine = store.machine();
    drop(store);
    // Another Machine's RunStarted, as the log would hold it after a sync.
    let connection = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();
    connection
        .execute(
            "INSERT INTO events (machine, sequence, hlc, task, payload)
             SELECT x'00000000000000000000000000000007', 1, hlc + 1, task,
                    replace(payload, ?1, ?2)
             FROM events WHERE payload LIKE '%run_started%' LIMIT 1",
            [mine.id().to_string(), theirs.id().to_string()],
        )
        .unwrap();
    connection
        .execute("UPDATE meta SET value = '0' WHERE key = 'projections'", [])
        .unwrap();
    drop(connection);

    let reopened = Store::open_with_clock(directory.path().join("concierge.db"), clock).unwrap();
    let reader = reopened.reader().unwrap();

    let ids = |machine| -> Vec<RunId> {
        reader
            .unfinished_runs(machine)
            .unwrap()
            .iter()
            .map(|run| run.id())
            .collect()
    };
    assert_eq!(ids(machine), [mine.id()]);
    assert_eq!(ids(MachineId::from_uuid(Uuid::from_u128(7))), [theirs.id()]);
    // Theirs is newer, but each Machine's newest Run is its own.
    let newest = |machine| {
        reader
            .newest_run_on(inbox.id(), machine)
            .unwrap()
            .map(Run::id)
    };
    assert_eq!(newest(machine), Some(mine.id()));
    assert_eq!(
        newest(MachineId::from_uuid(Uuid::from_u128(7))),
        Some(theirs.id())
    );
    assert_eq!(newest(MachineId::from_uuid(Uuid::from_u128(8))), None);
}

#[test]
fn meta_set_to_an_empty_value_is_removed() {
    let (_directory, mut store, _) = store();
    store
        .append_with_meta([], &[("schedule-checked:x", "5")])
        .unwrap();

    store
        .append_with_meta([], &[("schedule-checked:x", "")])
        .unwrap();

    assert_eq!(store.meta("schedule-checked:x").unwrap(), None);
}
