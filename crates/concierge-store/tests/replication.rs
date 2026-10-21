//! Machines replicate the log: what a store holds of each Machine, its own
//! events going out, and other Machines' events coming in (ADR 0011, 0073).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{deliver, name, project, project_id, store_at, task, task_id};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, MachineId, Run, RunCause, RunId,
    RunMachines, RunOutcome, TaskDefinition, Trigger, TriggerKind,
};
use concierge_event::{
    Author, AutomationEvent, Event, EventId, Hlc, ProjectEvent, Replicated, TaskActivity, TaskEvent,
};
use concierge_store::StoreError;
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

fn renamed(n: u128, title: &str) -> Event {
    Event::Task(TaskEvent::Renamed {
        task: task_id(n),
        title: name(title),
    })
}

fn created(n: u128) -> Event {
    Event::Task(TaskEvent::Created(task(n)))
}

fn automation(home: MachineId) -> Automation {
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
        RunMachines::one(home),
    )
}

fn run() -> Run {
    Run::new(
        RunId::from_uuid(Uuid::from_u128(0x400)),
        AutomationId::from_uuid(Uuid::from_u128(0x300)),
        task_id(1),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    )
}

/// An event of a Machine this one never heard of, as another version of
/// Concierge may have written it.
fn foreign(machine: u128, sequence: u64, payload: &str) -> Replicated {
    Replicated {
        id: EventId {
            machine: MachineId::from_uuid(Uuid::from_u128(machine)),
            sequence,
        },
        at: Hlc::new(5_000, 0),
        task: Some(task_id(1)),
        payload: payload.to_owned(),
    }
}

#[test]
fn a_store_holds_the_highest_sequence_of_each_machine() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append_all([created(1), message(1, "one"), message(1, "two")])
        .unwrap();
    b.append(created(2)).unwrap();
    deliver(&a, &mut b);

    let mut expected = vec![(a.machine(), 3), (b.machine(), 1)];
    expected.sort();
    assert_eq!(b.holds().unwrap(), expected);
    assert_eq!(b.reader().unwrap().holds().unwrap(), expected);
    assert_eq!(a.holds().unwrap(), [(a.machine(), 3)]);
}

#[test]
fn a_store_that_holds_nothing_holds_no_machines() {
    let (_a, a, _) = store_at(1_000);

    assert_eq!(a.holds().unwrap(), []);
    assert_eq!(a.last_own_sequence(), 0);
    assert_eq!(a.reader().unwrap().last_own_sequence().unwrap(), 0);
}

#[test]
fn the_last_own_sequence_counts_what_this_machine_wrote_and_not_what_it_took_in() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append_all([created(1), message(1, "one")]).unwrap();
    b.append(created(2)).unwrap();
    deliver(&a, &mut b);

    assert_eq!(a.last_own_sequence(), 2);
    assert_eq!(b.last_own_sequence(), 1);
    assert_eq!(b.reader().unwrap().last_own_sequence().unwrap(), 1);
}

#[test]
fn own_events_come_out_in_sequence_order_after_the_given_one() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([created(1), message(1, "one"), message(1, "two")])
        .unwrap();

    let events = a.own_events_after(1, 100, usize::MAX).unwrap();

    let sequences: Vec<u64> = events.iter().map(|event| event.id.sequence).collect();
    assert_eq!(sequences, [2, 3]);
    assert!(events.iter().all(|event| event.id.machine == a.machine()));
    assert_eq!(events[0].task, Some(task_id(1)));
    assert!(events[0].at < events[1].at);
    assert!(events[0].payload.contains("\"one\""));
    assert_eq!(
        a.reader()
            .unwrap()
            .own_events_after(1, 100, usize::MAX)
            .unwrap(),
        events
    );
}

#[test]
fn own_events_leave_out_those_of_other_machines() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append(created(1)).unwrap();
    b.append(created(2)).unwrap();
    deliver(&a, &mut b);

    let events = b.own_events_after(0, 100, usize::MAX).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id.machine, b.machine());
}

#[test]
fn own_events_stop_at_the_most_events_asked_for() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all((0..5).map(|n| message(1, &format!("m{n}"))))
        .unwrap();

    assert_eq!(a.own_events_after(0, 2, usize::MAX).unwrap().len(), 2);
    assert_eq!(a.own_events_after(0, 0, usize::MAX).unwrap(), []);
    assert_eq!(a.own_events_after(0, 1, usize::MAX).unwrap().len(), 1);
    assert_eq!(a.own_events_after(0, 100, usize::MAX).unwrap().len(), 5);
}

#[test]
fn own_events_stop_before_the_one_that_would_pass_the_most_bytes_asked_for() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all((0..4).map(|n| message(1, &format!("m{n}"))))
        .unwrap();
    let one = a.own_events_after(0, 1, usize::MAX).unwrap()[0]
        .payload
        .len();

    assert_eq!(a.own_events_after(0, 100, one * 3).unwrap().len(), 3);
    assert_eq!(a.own_events_after(0, 100, one * 3 - 1).unwrap().len(), 2);
}

#[test]
fn own_events_include_the_first_one_even_when_it_is_bigger_than_the_most_bytes() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([message(1, &"x".repeat(5_000)), message(1, "small")])
        .unwrap();

    let events = a.own_events_after(0, 100, 10).unwrap();

    assert_eq!(events.len(), 1);
    assert_eq!(events[0].id.sequence, 1);
    assert_eq!(a.own_events_after(1, 100, 10).unwrap().len(), 1);
    assert_eq!(a.own_events_after(2, 100, 10).unwrap(), []);
}

#[test]
fn an_event_taken_in_is_folded_and_listed_as_recorded() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append_all([created(1), renamed(1, "Taxes")]).unwrap();

    let ingested = deliver(&a, &mut b);

    assert_eq!(ingested.added, 2);
    assert_eq!(ingested.recorded.len(), 2);
    assert_eq!(ingested.recorded[0].id.machine, a.machine());
    assert_eq!(ingested.recorded[1].event, renamed(1, "Taxes"));
    assert_eq!(
        b.reader().unwrap().task(task_id(1)).unwrap().unwrap().title,
        Some(name("Taxes"))
    );
}

#[test]
fn events_taken_in_come_back_out_as_recorded_in_log_order() {
    let (_a, mut a, clock_a) = store_at(1_000);
    let (_b, mut b, clock_b) = store_at(1_500);
    let (_c, mut c, _) = store_at(9_000);
    a.append(created(1)).unwrap();
    clock_a.set(2_000);
    a.append(renamed(1, "Late")).unwrap();
    b.append(renamed(1, "Early")).unwrap();
    clock_b.set(1_800);
    b.append(renamed(1, "Middle")).unwrap();
    let mut events = a.own_events_after(0, 100, usize::MAX).unwrap();
    events.extend(b.own_events_after(0, 100, usize::MAX).unwrap());

    let ingested = c.ingest(events).unwrap();

    let at: Vec<Hlc> = ingested
        .recorded
        .iter()
        .map(|recorded| recorded.at)
        .collect();
    let mut sorted = at.clone();
    sorted.sort();
    assert_eq!(at, sorted);
    assert_eq!(ingested.recorded.len(), 4);
}

#[test]
fn an_event_already_held_is_skipped() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append_all([created(1), message(1, "one")]).unwrap();
    let events = a.own_events_after(0, 100, usize::MAX).unwrap();
    b.ingest(events.clone()).unwrap();

    let again = b.ingest(events).unwrap();

    assert_eq!(again.added, 0);
    assert_eq!(again.recorded, []);
    assert_eq!(b.holds().unwrap(), [(a.machine(), 2)]);
    assert_eq!(
        b.reader()
            .unwrap()
            .history(task_id(1), None, 10)
            .unwrap()
            .entries
            .len(),
        2
    );
}

#[test]
fn this_machines_own_events_coming_back_are_skipped() {
    let (_a, mut a, _) = store_at(1_000);
    a.append(created(1)).unwrap();
    let events = a.own_events_after(0, 100, usize::MAX).unwrap();

    let ingested = a.ingest(events).unwrap();

    assert_eq!(ingested.added, 0);
    assert_eq!(a.holds().unwrap(), [(a.machine(), 1)]);
}

#[test]
fn an_event_held_with_other_content_is_refused_and_its_batch_is_not_stored() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    let (_c, mut c, _) = store_at(3_000);
    a.append(message(1, "original")).unwrap();
    b.append(message(2, "fresh")).unwrap();
    let original = a.own_events_after(0, 1, usize::MAX).unwrap();
    c.ingest(original.clone()).unwrap();
    let mut forged = original;
    forged[0].payload = forged[0].payload.replace("original", "forged");
    let mut batch = b.own_events_after(0, 1, usize::MAX).unwrap();
    batch.extend(forged);

    let error = c.ingest(batch).unwrap_err();

    assert!(
        matches!(&error, StoreError::ConflictingEvent { id } if id.machine == a.machine() && id.sequence == 1),
        "{error:?}"
    );
    assert_eq!(c.holds().unwrap(), [(a.machine(), 1)]);
    let history = c.reader().unwrap().history(task_id(1), None, 10).unwrap();
    assert_eq!(history.entries[0].event, message(1, "original"));
}

#[test]
fn an_event_that_leaves_a_gap_is_refused() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append_all([created(1), message(1, "one"), message(1, "two")])
        .unwrap();
    let events = a.own_events_after(0, 100, usize::MAX).unwrap();

    let error = b.ingest(events[1..].to_vec()).unwrap_err();

    assert!(
        matches!(&error, StoreError::EventOutOfSequence { id, expected: 1 } if id.sequence == 2),
        "{error:?}"
    );
    assert_eq!(b.holds().unwrap(), []);
}

#[test]
fn events_of_one_batch_count_towards_what_the_next_one_must_follow() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    let (_c, mut c, _) = store_at(3_000);
    a.append_all([created(1), message(1, "one"), message(1, "two")])
        .unwrap();
    let events = a.own_events_after(0, 100, usize::MAX).unwrap();

    let ingested = b.ingest(events.clone()).unwrap();
    let error = c
        .ingest(vec![events[0].clone(), events[2].clone()])
        .unwrap_err();

    assert_eq!(ingested.added, 3);
    assert_eq!(b.holds().unwrap(), [(a.machine(), 3)]);
    assert!(
        matches!(&error, StoreError::EventOutOfSequence { expected: 2, .. }),
        "{error:?}"
    );
    assert_eq!(c.holds().unwrap(), []);
}

#[test]
fn an_event_twice_in_one_batch_is_stored_once() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append(created(1)).unwrap();
    let events = a.own_events_after(0, 100, usize::MAX).unwrap();

    let ingested = b
        .ingest(vec![events[0].clone(), events[0].clone()])
        .unwrap();

    assert_eq!(ingested.added, 1);
    assert_eq!(b.holds().unwrap(), [(a.machine(), 1)]);
}

#[test]
fn the_clock_moves_past_the_events_taken_in() {
    let (_a, mut a, _) = store_at(9_000_000);
    let (_b, mut b, _) = store_at(1_000);
    a.append(created(1)).unwrap();
    let remote = a.own_events_after(0, 1, usize::MAX).unwrap()[0].at;

    deliver(&a, &mut b);
    b.append(message(1, "after")).unwrap();

    let own = b.own_events_after(0, 1, usize::MAX).unwrap();
    assert!(own[0].at > remote, "{} after {remote}", own[0].at);
}

#[test]
fn an_event_this_version_cant_read_is_kept_and_changes_nothing() {
    let (_a, mut a, _) = store_at(1_000);
    a.append(created(1)).unwrap();
    let task = task_id(1).uuid();
    let future_kind = format!(r#"{{"group":"task","kind":"from_the_future","task":"{task}"}}"#);
    let future_group = r#"{"group":"quiz","question":"why"}"#;
    let not_json = "not json at all";

    let ingested = a
        .ingest(vec![
            foreign(0x900, 1, &future_kind),
            foreign(0x900, 2, future_group),
            foreign(0x900, 3, not_json),
        ])
        .unwrap();

    assert_eq!(ingested.added, 3);
    assert_eq!(ingested.recorded, []);
    assert_eq!(ingested.rebuilds, 0);
    let foreign_machine = MachineId::from_uuid(Uuid::from_u128(0x900));
    assert!(a.holds().unwrap().contains(&(foreign_machine, 3)));
    let reader = a.reader().unwrap();
    assert_eq!(reader.tasks().unwrap().len(), 1);
    assert_eq!(
        reader.history(task_id(1), None, 10).unwrap().entries.len(),
        1
    );
    a.rebuild_projections().unwrap();
    assert_eq!(a.reader().unwrap().tasks().unwrap().len(), 1);
}

#[test]
fn events_in_order_are_folded_on_top_and_rebuild_nothing() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_c, mut c, _) = store_at(10_000);
    a.append_all([created(1), created(2)]).unwrap();
    clock_a.set(3_000);
    a.append(renamed(1, "Newer")).unwrap();
    clock_a.set(4_000);
    a.append(message(2, "hello")).unwrap();

    let ingested = deliver(&a, &mut c);

    assert_eq!(ingested.rebuilds, 0);
    assert_eq!(ingested.rebuilt_tasks, []);
    assert_eq!(c.reader().unwrap().tasks().unwrap().len(), 2);
}

#[test]
fn a_late_event_rebuilds_only_the_task_it_is_late_for() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, _) = store_at(2_500);
    let (_c, mut c, _) = store_at(10_000);
    a.append_all([created(1), created(2)]).unwrap();
    clock_a.set(3_000);
    a.append(renamed(1, "Newer")).unwrap();
    b.append_all([renamed(1, "Older")]).unwrap();
    let first = deliver(&a, &mut c);

    let late = deliver(&b, &mut c);

    assert_eq!(first.rebuilds, 0);
    assert_eq!(late.rebuilt_tasks, [task_id(1)]);
    assert_eq!(late.rebuilds, 1);
    assert_eq!(late.recorded.len(), 1);
    let title = |n| c.reader().unwrap().task(task_id(n)).unwrap().unwrap().title;
    assert_eq!(title(1), Some(name("Newer")));
    assert_eq!(title(2), None);
}

#[test]
fn an_event_that_sorts_between_two_applied_ones_lands_between_them() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, _) = store_at(2_500);
    let (_c, mut c, _) = store_at(10_000);
    a.append(created(1)).unwrap();
    clock_a.set(3_000);
    a.append(message(1, "found invoice")).unwrap();
    b.append(message(1, "found garden")).unwrap();

    deliver(&a, &mut c);
    let late = deliver(&b, &mut c);

    assert_eq!(late.rebuilt_tasks, [task_id(1)]);
    let reader = c.reader().unwrap();
    assert_eq!(reader.search("garden", 10).unwrap().len(), 1);
    assert_eq!(reader.search("invoice", 10).unwrap().len(), 1);
    let history = reader.history(task_id(1), None, 10).unwrap().entries;
    assert_eq!(history.len(), 3);
    assert_eq!(history[1].event, message(1, "found garden"));
}

#[test]
fn a_task_created_after_its_activity_arrived_gets_all_of_it() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, clock_b) = store_at(2_500);
    let (_c, mut c, _) = store_at(10_000);
    a.append(created(1)).unwrap();
    clock_a.set(2_100);
    a.append(renamed(1, "Taxes")).unwrap();
    clock_b.set(2_600);
    b.append(message(1, "found invoice")).unwrap();

    let first = deliver(&b, &mut c);
    let second = deliver(&a, &mut c);

    assert_eq!(first.rebuilds, 0);
    assert_eq!(second.rebuilt_tasks, [task_id(1)]);
    let summary = c.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(summary.title, Some(name("Taxes")));
    assert_eq!(c.reader().unwrap().search("invoice", 10).unwrap().len(), 1);
}

#[test]
fn the_first_run_end_in_the_log_wins_even_when_it_arrives_last() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, _) = store_at(2_500);
    let (_c, mut c, _) = store_at(10_000);
    a.append_all([
        Event::Automation(AutomationEvent::Saved(automation(a.machine()))),
        Event::Automation(AutomationEvent::RunStarted(run())),
        created(1),
    ])
    .unwrap();
    clock_a.set(3_000);
    a.append(Event::Automation(AutomationEvent::RunEnded {
        run: run().id(),
        outcome: RunOutcome::Completed,
    }))
    .unwrap();
    b.append(Event::Automation(AutomationEvent::RunEnded {
        run: run().id(),
        outcome: RunOutcome::Failed,
    }))
    .unwrap();

    deliver(&a, &mut c);
    let late = deliver(&b, &mut c);

    assert!(late.runs_changed);
    assert!(!late.projects_changed);
    assert_eq!(late.rebuilds, 1);
    assert_eq!(late.rebuilt_tasks, []);
    let outcome = |store: &concierge_store::Store| {
        store
            .reader()
            .unwrap()
            .run_history(run().automation(), 10)
            .unwrap()[0]
            .outcome
    };
    assert_eq!(outcome(&c), Some(RunOutcome::Failed));
    assert_eq!(outcome(&a), Some(RunOutcome::Completed));
    c.rebuild_projections().unwrap();
    assert_eq!(outcome(&c), Some(RunOutcome::Failed));
}

#[test]
fn rebuilding_a_task_leaves_the_outcome_of_the_run_that_started_it() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, _) = store_at(2_150);
    let (_c, mut c, _) = store_at(10_000);
    a.append_all([
        Event::Automation(AutomationEvent::Saved(automation(a.machine()))),
        Event::Automation(AutomationEvent::RunStarted(run())),
        created(1),
    ])
    .unwrap();
    clock_a.set(2_100);
    a.append(Event::Automation(AutomationEvent::RunEnded {
        run: run().id(),
        outcome: RunOutcome::Completed,
    }))
    .unwrap();
    clock_a.set(2_200);
    a.append(message(1, "found invoice")).unwrap();
    b.append(message(1, "found garden")).unwrap();

    deliver(&a, &mut c);
    let late = deliver(&b, &mut c);

    assert_eq!(late.rebuilt_tasks, [task_id(1)]);
    assert!(!late.runs_changed);
    let reader = c.reader().unwrap();
    assert_eq!(reader.run_of_task(task_id(1)).unwrap(), Some(run()));
    assert_eq!(
        reader.run_history(run().automation(), 10).unwrap()[0].outcome,
        Some(RunOutcome::Completed)
    );
    assert_eq!(reader.search("garden", 10).unwrap().len(), 1);
}

#[test]
fn a_late_project_event_rebuilds_only_that_project() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, _) = store_at(2_500);
    let (_c, mut c, _) = store_at(10_000);
    a.append_all([
        Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
        Event::Project(ProjectEvent::Created(project(2, "Garden"))),
    ])
    .unwrap();
    clock_a.set(3_000);
    a.append(Event::Project(ProjectEvent::Renamed {
        project: project_id(1),
        name: name("Newer"),
    }))
    .unwrap();
    b.append(Event::Project(ProjectEvent::Renamed {
        project: project_id(1),
        name: name("Older"),
    }))
    .unwrap();

    let first = deliver(&a, &mut c);
    let late = deliver(&b, &mut c);

    assert!(first.projects_changed);
    assert_eq!(first.rebuilds, 0);
    assert!(late.projects_changed);
    assert!(!late.automations_changed);
    assert_eq!(late.rebuilds, 1);
    assert_eq!(
        c.reader().unwrap().project(project_id(1)).unwrap(),
        Some(project(1, "Newer"))
    );
}

#[test]
fn a_late_automation_event_rebuilds_only_that_automation() {
    let (_a, mut a, clock_a) = store_at(2_000);
    let (_b, mut b, _) = store_at(2_500);
    let (_c, mut c, _) = store_at(10_000);
    a.append(Event::Automation(AutomationEvent::Saved(automation(
        a.machine(),
    ))))
    .unwrap();
    clock_a.set(3_000);
    a.append(Event::Automation(AutomationEvent::Placed {
        automation: automation(a.machine()).id(),
        rank: 5,
    }))
    .unwrap();
    b.append(Event::Automation(AutomationEvent::Placed {
        automation: automation(a.machine()).id(),
        rank: 9,
    }))
    .unwrap();

    deliver(&a, &mut c);
    let late = deliver(&b, &mut c);

    assert!(late.automations_changed);
    assert_eq!(late.rebuilds, 1);
    assert_eq!(
        c.reader().unwrap().automation_ranks().unwrap()[0].1,
        Some(5)
    );
}

/// An event of a Machine this one never heard of, from `sequence`, which
/// the sender says belongs to `claimed`.
fn forged(sequence: u64, claimed: Option<u128>, payload: &str) -> Replicated {
    Replicated {
        task: claimed.map(task_id),
        at: Hlc::new(5_000 + sequence, 0),
        ..foreign(0x900, sequence, payload)
    }
}

#[test]
fn an_event_with_a_value_the_domain_refuses_is_kept_and_changes_nothing() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        created(1),
        Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
    ])
    .unwrap();
    let task_uuid = task_id(1).uuid();
    let project_uuid = project_id(1).uuid();

    let ingested = a
        .ingest(vec![
            forged(
                1,
                Some(1),
                &format!(r#"{{"group":"task","kind":"folder_attached","task":"{task_uuid}","folder":"relative/dir"}}"#),
            ),
            forged(
                2,
                Some(1),
                &format!(r#"{{"group":"task","kind":"renamed","task":"{task_uuid}","title":""}}"#),
            ),
            forged(
                3,
                None,
                &format!(r#"{{"group":"project","kind":"folder_attached","project":"{project_uuid}","folder":"relative"}}"#),
            ),
            forged(
                4,
                None,
                &format!(r#"{{"group":"project","kind":"renamed","project":"{project_uuid}","name":""}}"#),
            ),
        ])
        .unwrap();

    assert_eq!(ingested.added, 4);
    assert_eq!(ingested.recorded, []);
    assert_eq!(ingested.rebuilds, 0);
    assert!(!ingested.projects_changed);
    let reader = a.reader().unwrap();
    let summary = reader.task(task_id(1)).unwrap().unwrap();
    assert_eq!(summary.title, None);
    assert_eq!(summary.task, task(1));
    assert_eq!(reader.projects().unwrap(), [project(1, "Taxes")]);
    assert_eq!(reader.tasks().unwrap().len(), 1);
    assert_eq!(
        reader.task_folder_places(task_id(1), a.machine()).unwrap(),
        []
    );
    a.rebuild_projections().unwrap();
    let reader = a.reader().unwrap();
    assert_eq!(reader.tasks().unwrap().len(), 1);
    assert_eq!(reader.task(task_id(1)).unwrap().unwrap().title, None);
}

#[test]
fn an_event_belongs_to_the_task_its_payload_names_and_not_the_one_the_sender_says() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([created(1), created(2)]).unwrap();
    let task = task_id(1).uuid();
    let payload = format!(
        r#"{{"group":"activity","kind":"message","task":"{task}","author":"user","text":"found invoice"}}"#
    );

    let ingested = a.ingest(vec![forged(1, Some(2), &payload)]).unwrap();

    assert_eq!(ingested.recorded.len(), 1);
    let reader = a.reader().unwrap();
    assert_eq!(
        reader.history(task_id(1), None, 10).unwrap().entries.len(),
        2
    );
    assert_eq!(
        reader.history(task_id(2), None, 10).unwrap().entries.len(),
        1
    );
    assert_eq!(reader.search("invoice", 10).unwrap()[0].task, task_id(1));
    a.rebuild_projections().unwrap();
    let reader = a.reader().unwrap();
    assert_eq!(
        reader.history(task_id(1), None, 10).unwrap().entries.len(),
        2
    );
    assert_eq!(reader.search("invoice", 10).unwrap()[0].task, task_id(1));
}

#[test]
fn an_event_nobody_can_read_is_no_reason_to_rebuild_the_task_the_sender_says_it_is_in() {
    let (_d, mut d, _) = store_at(10_000);
    let (_e, mut e, _) = store_at(2_500);
    e.append(renamed(2, "Early")).unwrap();
    // Stamped after the rename, and said to belong to its Task.
    let mut unreadable = forged(1, Some(2), r#"{"group":"quiz"}"#);
    unreadable.at = Hlc::new(9_000, 0);
    d.ingest(vec![unreadable]).unwrap();

    let ingested = deliver(&e, &mut d);

    assert_eq!(ingested.rebuilds, 0);
    assert_eq!(ingested.recorded.len(), 1);
}
