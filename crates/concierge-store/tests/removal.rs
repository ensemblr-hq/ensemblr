//! Removing a Task for good: its events become tombstones and it leaves
//! every projection (ADR 0079, 0095).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{deliver, name, store, store_at, task, task_id};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, Output, OutputChange, Run,
    RunCause, RunId, RunMachines, TaskDefinition, Trigger, TriggerKind,
};
use concierge_event::{Author, AutomationEvent, Event, TaskActivity, TaskEvent, tombstone};
use concierge_store::Store;
use rusqlite::Connection;
use uuid::Uuid;

fn message(n: u128, text: &str) -> Event {
    Event::Activity(TaskActivity::Message {
        task: task_id(n),
        author: Author::User,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

fn output(n: u128, path: &str) -> Event {
    Event::Activity(TaskActivity::OutputRecorded {
        task: task_id(n),
        output: Output::new(path, OutputChange::Created).unwrap(),
    })
}

fn automation(store: &Store) -> Automation {
    let definition = TaskDefinition::new(
        "Summarise my inbox",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    Automation::new(
        AutomationId::from_uuid(Uuid::from_u128(0x300)),
        name("Inbox digest"),
        definition,
        Trigger::LoginOrWake,
        RunMachines::one(store.machine()),
    )
}

/// Two Tasks with messages and Outputs, and Task 1 started by an Automation's
/// Run. Task 1 is the one the tests remove.
fn two_tasks(store: &mut Store) -> Run {
    two_tasks_with(store, true)
}

/// [`two_tasks`], Task 1 deleted or not.
fn two_tasks_with(store: &mut Store, deleted: bool) -> Run {
    let run = Run::new(
        RunId::from_uuid(Uuid::from_u128(0x400)),
        automation(store).id(),
        task_id(1),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    );
    store
        .append_all([
            Event::Automation(AutomationEvent::Saved(automation(store))),
            Event::Automation(AutomationEvent::RunStarted(run)),
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::Renamed {
                task: task_id(1),
                title: name("Tokyo trip"),
            }),
            message(1, "the invoice from Basel"),
            output(1, "/scratch/one/plan.md"),
            Event::Task(TaskEvent::Created(task(2))),
            message(2, "the invoice from Bern"),
            output(2, "/scratch/two/plan.md"),
        ])
        .unwrap();
    if deleted {
        store
            .append(Event::Task(TaskEvent::Deleted { task: task_id(1) }))
            .unwrap();
    }
    run
}

/// Every event the store holds of its own, as `(id, clock, task, payload)`.
fn log(store: &Store) -> Vec<(String, i64, Option<concierge_core::TaskId>, String)> {
    store
        .own_events_after(0, usize::MAX, usize::MAX)
        .unwrap()
        .into_iter()
        .map(|event| {
            (
                format!("{}#{}", event.id.machine, event.id.sequence),
                event.at.to_packed(),
                event.task,
                event.payload,
            )
        })
        .collect()
}

#[test]
fn removing_a_task_leaves_tombstones_with_the_numbers_and_clock_readings_it_had() {
    let (_directory, mut store, _) = store();
    two_tasks(&mut store);
    let before = log(&store);

    store.remove_task(task_id(1)).unwrap();

    let after = log(&store);
    assert_eq!(before.len(), after.len());
    for (was, now) in before.iter().zip(&after) {
        assert_eq!((&was.0, was.1, was.2), (&now.0, now.1, now.2));
        match was.2 {
            Some(task) if task == task_id(1) => assert_eq!(now.3, tombstone(task)),
            _ => assert_eq!(now.3, was.3, "an event of another Task or none is kept"),
        }
    }
    let tombstones = after
        .iter()
        .filter(|event| event.3 == tombstone(task_id(1)))
        .count();
    assert_eq!(tombstones, 6);
}

#[test]
fn a_removed_task_is_gone_from_every_projection_and_search() {
    let (_directory, mut store, _) = store();
    let run = two_tasks_with(&mut store, false);
    let reader = store.reader().unwrap();
    assert_eq!(reader.search("Basel", 10).unwrap().len(), 1);
    assert!(reader.task(task_id(1)).unwrap().is_some());

    store.remove_task(task_id(1)).unwrap();

    let reader = store.reader().unwrap();
    assert!(reader.task(task_id(1)).unwrap().is_none());
    assert_eq!(reader.outputs(task_id(1)).unwrap(), []);
    assert_eq!(reader.search("Basel", 10).unwrap(), []);
    assert!(reader.run_of_task(task_id(1)).unwrap().is_none());
    assert_eq!(reader.runs(run.automation()).unwrap(), []);
    assert_eq!(reader.history(task_id(1), None, 50).unwrap().entries, []);
}

#[test]
fn a_removed_deleted_task_leaves_the_list_of_deleted_tasks() {
    let (_directory, mut store, _) = store();
    two_tasks(&mut store);
    assert_eq!(store.reader().unwrap().deleted_tasks().unwrap().len(), 1);

    store.remove_task(task_id(1)).unwrap();

    assert_eq!(store.reader().unwrap().deleted_tasks().unwrap(), []);
}

#[test]
fn removing_a_task_leaves_the_other_tasks_and_the_automation_alone() {
    let (_directory, mut store, _) = store();
    two_tasks(&mut store);

    store.remove_task(task_id(1)).unwrap();

    let reader = store.reader().unwrap();
    assert!(reader.task(task_id(2)).unwrap().is_some());
    assert_eq!(
        reader.outputs(task_id(2)).unwrap(),
        [Output::new("/scratch/two/plan.md", OutputChange::Created).unwrap()]
    );
    assert_eq!(reader.search("Bern", 10).unwrap().len(), 1);
    assert_eq!(reader.automations().unwrap().len(), 1);
    assert_eq!(
        reader.history(task_id(2), None, 50).unwrap().entries.len(),
        3
    );
}

#[test]
fn rebuilding_the_projections_after_a_removal_changes_nothing() {
    let (_directory, mut store, _) = store();
    two_tasks(&mut store);
    store.remove_task(task_id(1)).unwrap();
    let reader = store.reader().unwrap();
    let tasks = reader.tasks().unwrap();
    let deleted = reader.deleted_tasks().unwrap();
    let runs = reader.runs(automation(&store).id()).unwrap();

    store.rebuild_projections().unwrap();

    let reader = store.reader().unwrap();
    assert_eq!(reader.tasks().unwrap(), tasks);
    assert_eq!(reader.deleted_tasks().unwrap(), deleted);
    assert_eq!(reader.runs(automation(&store).id()).unwrap(), runs);
    assert_eq!(reader.outputs(task_id(1)).unwrap(), []);
    assert_eq!(reader.search("Basel", 10).unwrap(), []);
}

#[test]
fn removing_a_task_twice_or_one_the_store_never_knew_is_fine() {
    let (_directory, mut store, _) = store();
    two_tasks(&mut store);

    store.remove_task(task_id(1)).unwrap();
    let once = log(&store);
    store.remove_task(task_id(1)).unwrap();
    store.remove_task(task_id(99)).unwrap();

    assert_eq!(log(&store), once);
}

#[test]
fn a_removed_task_stays_removed_when_a_tombstone_arrives_for_it() {
    let (_directory, mut a, _) = store_at(1_700_000_000_000);
    let (_other, mut b, _) = store_at(1_700_000_100_000);
    two_tasks(&mut a);
    deliver(&a, &mut b);
    a.remove_task(task_id(1)).unwrap();
    b.remove_task(task_id(1)).unwrap();

    // Delivering again brings nothing new and restores nothing.
    let ingested = deliver(&a, &mut b);

    assert_eq!(ingested.added, 0);
    assert!(b.reader().unwrap().task(task_id(1)).unwrap().is_none());
    assert_eq!(b.reader().unwrap().deleted_tasks().unwrap(), []);
}

fn raw(directory: &tempfile::TempDir) -> Connection {
    Connection::open(directory.path().join("concierge.db")).unwrap()
}

#[test]
fn only_the_tombstone_of_the_events_own_task_may_replace_a_payload() {
    let (directory, mut store, _) = store();
    two_tasks(&mut store);
    let connection = raw(&directory);
    let rewrite = |task: u128, payload: &str| {
        connection.execute(
            "UPDATE events SET payload = ?2 WHERE task = ?1",
            rusqlite::params![Uuid::from_u128(task).into_bytes(), payload],
        )
    };

    // Another Task's tombstone, another payload and a lookalike all abort.
    assert!(rewrite(1, &tombstone(task_id(2))).is_err());
    assert!(rewrite(1, r#"{"group":"tombstone","task":"x"}"#).is_err());
    assert!(rewrite(1, "{}").is_err());
    assert!(rewrite(1, &format!("{} ", tombstone(task_id(1)))).is_err());
    // Its own passes.
    assert!(rewrite(1, &tombstone(task_id(1))).is_ok());
}

#[test]
fn nothing_but_the_payload_of_an_event_may_change() {
    let (directory, mut store, _) = store();
    two_tasks(&mut store);
    let connection = raw(&directory);
    let tombstone = tombstone(task_id(1));

    for column in [
        "sequence = sequence + 100",
        "hlc = hlc + 1",
        "machine = X'00'",
    ] {
        let result = connection.execute(
            &format!("UPDATE events SET payload = ?1, {column} WHERE task = ?2"),
            rusqlite::params![tombstone, Uuid::from_u128(1).into_bytes()],
        );
        assert!(result.is_err(), "{column} changed with the payload");
    }
    let moved = connection.execute(
        "UPDATE events SET task = ?1 WHERE task = ?2",
        rusqlite::params![
            Uuid::from_u128(2).into_bytes(),
            Uuid::from_u128(1).into_bytes()
        ],
    );
    assert!(moved.is_err());
}

#[test]
fn an_event_without_a_task_cannot_be_rewritten_and_none_can_be_deleted() {
    let (directory, mut store, _) = store();
    two_tasks(&mut store);
    let connection = raw(&directory);

    let rewritten = connection.execute(
        "UPDATE events SET payload = ?1 WHERE task IS NULL",
        rusqlite::params![tombstone(task_id(1))],
    );
    let deleted = connection.execute(
        "DELETE FROM events WHERE task = ?1",
        [Uuid::from_u128(1).into_bytes()],
    );

    assert!(rewritten.is_err());
    assert!(deleted.is_err());
}
