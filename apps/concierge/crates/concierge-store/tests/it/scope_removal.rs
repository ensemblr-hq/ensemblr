//! What the Sync server is told an event is about, and removing a Project,
//! an Automation or a Skill from an Account the way its server did
//! (ADR 0097, 0098).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use crate::common::{stream_after};
use crate::common::{name, project, project_id, store, task_id};
use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, Automation, AutomationId,
    MachineId, Run, RunCause, RunId, RunMachines, RunOutcome, TaskDefinition, Trigger, TriggerKind,
};
use concierge_core::{Skill, SkillName};
use concierge_event::{AutomationEvent, Event, ProjectEvent, SkillEvent, is_tombstone};
use concierge_store::{Store, Thing};
use uuid::Uuid;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(0xa00 + n))
}

fn in_account(n: u128) -> AccountChoice {
    AccountChoice::Account(account(n))
}

fn automation() -> Automation {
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
        RunMachines::one(MachineId::from_uuid(Uuid::from_u128(0x500))),
    )
}

fn run() -> Run {
    Run::new(
        RunId::from_uuid(Uuid::from_u128(0x400)),
        automation().id(),
        task_id(1),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    )
}

/// The scope of a Skill, as an Account's key would make it: here, one that
/// no Skill's name has.
fn no_skill(_: &str) -> Uuid {
    Uuid::nil()
}

/// A Skill's scope as a test Account's key makes it: anything but its
/// local id.
fn keyed(name: &str) -> Uuid {
    let bytes = name
        .bytes()
        .fold(0x5c09e_u128, |id, byte| (id << 8) ^ u128::from(byte));
    Uuid::from_u128(bytes)
}

/// How many events of `store`'s stream for Account `account` hold more than a
/// tombstone. Returns the count.
fn live(store: &Store, account: u128) -> usize {
    let stream = store.stream_for(in_account(account)).unwrap();
    stream_after(&store, stream, 0, usize::MAX, usize::MAX)
        .unwrap()
        .iter()
        .filter(|event| !is_tombstone(&event.payload))
        .count()
}

#[test]
fn a_projects_events_are_filed_under_its_id_and_a_runs_under_its_automations() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let automation = automation();
    store
        .append_in(
            in_account(1),
            [
                Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
                Event::Automation(AutomationEvent::Saved(automation.clone())),
                Event::Automation(AutomationEvent::RunStarted(run())),
                Event::Automation(AutomationEvent::RunEnded {
                    run: run().id(),
                    outcome: RunOutcome::Completed,
                }),
            ],
            &[],
        )
        .unwrap();
    let stream = store.stream_for(in_account(1)).unwrap();
    let events = stream_after(&store, stream, 0, usize::MAX, usize::MAX)
        .unwrap();
    let reader = store.reader().unwrap();

    let scopes: Vec<Option<Uuid>> = events
        .iter()
        .map(|event| reader.wire_scope(&event.payload, &no_skill).unwrap())
        .collect();

    assert_eq!(scopes[0], Some(project_id(1).uuid()));
    assert_eq!(scopes[1], Some(automation.id().uuid()));
    assert_eq!(scopes[2], Some(automation.id().uuid()));
    assert_eq!(scopes[3], Some(automation.id().uuid()), "a Run's end too");
    assert_eq!(
        reader
            .wire_scope(&concierge_event::tombstone_of(None), &no_skill)
            .unwrap(),
        None
    );
}

#[test]
fn a_project_the_server_removed_is_gone_here_and_removing_it_again_changes_nothing() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store
        .append_in(
            in_account(1),
            [Event::Project(ProjectEvent::Created(project(1, "Taxes")))],
            &[],
        )
        .unwrap();

    store
        .remove_scope_from(project_id(1).uuid(), account(1), &no_skill)
        .unwrap();

    assert!(
        store
            .reader()
            .unwrap()
            .project(project_id(1))
            .unwrap()
            .is_none()
    );
    assert_eq!(live(&store, 1), 0);
    // Doing it again changes nothing.
    store
        .remove_scope_from(project_id(1).uuid(), account(1), &no_skill)
        .unwrap();
    assert_eq!(live(&store, 1), 0);
}

#[test]
fn a_removal_from_one_account_leaves_a_project_that_moved_to_another() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store
        .append_in(
            in_account(1),
            [Event::Project(ProjectEvent::Created(project(1, "Taxes")))],
            &[],
        )
        .unwrap();
    store
        .move_to(&Thing::Project(project_id(1)), in_account(2))
        .unwrap();

    store
        .remove_scope_from(project_id(1).uuid(), account(1), &no_skill)
        .unwrap();

    assert!(
        store
            .reader()
            .unwrap()
            .project(project_id(1))
            .unwrap()
            .is_some()
    );
    assert_eq!(live(&store, 2), 1);
}

#[test]
fn an_automation_the_server_removed_takes_its_runs_with_it() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let automation = automation();
    store
        .append_in(
            in_account(1),
            [
                Event::Automation(AutomationEvent::Saved(automation.clone())),
                Event::Automation(AutomationEvent::RunStarted(run())),
                Event::Automation(AutomationEvent::RunEnded {
                    run: run().id(),
                    outcome: RunOutcome::Completed,
                }),
            ],
            &[],
        )
        .unwrap();

    store
        .remove_scope_from(automation.id().uuid(), account(1), &no_skill)
        .unwrap();

    let reader = store.reader().unwrap();
    assert!(reader.automation(automation.id()).unwrap().is_none());
    assert_eq!(reader.runs(automation.id()).unwrap(), []);
    assert_eq!(live(&store, 1), 0);
}

#[test]
fn a_skill_is_filed_under_the_scope_its_accounts_key_makes_and_removed_by_it() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let skill = Skill::parse("---\nname: tidy\ndescription: Tidies\n---\nTidy up.\n").unwrap();
    store
        .append_in(in_account(1), [Event::Skill(SkillEvent::Saved(skill))], &[])
        .unwrap();
    let stream = store.stream_for(in_account(1)).unwrap();
    let events = stream_after(&store, stream, 0, usize::MAX, usize::MAX)
        .unwrap();
    let reader = store.reader().unwrap();
    let name = SkillName::new("tidy").unwrap();

    assert_eq!(
        reader.wire_scope(&events[0].payload, &keyed).unwrap(),
        Some(keyed("tidy"))
    );
    assert_eq!(Thing::Skill(name.clone()).wire_scope(&keyed), keyed("tidy"));

    store
        .remove_scope_from(keyed("tidy"), account(1), &keyed)
        .unwrap();

    assert!(store.reader().unwrap().skill(&name).unwrap().is_none());
    assert_eq!(live(&store, 1), 0);
}
