//! What the store keeps for end-to-end encryption (ADR 0098): the key each
//! of this Machine's own events is encrypted with, the epoch of a Task's
//! key, the Task keys an invitation carries sealed, the keys other Accounts
//! sealed to this one, and the events waiting for theirs.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{name, project, project_id, store, task, task_id};
use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, Automation, AutomationId,
    EmailAddress, MachineId, Run, RunCause, RunId, RunMachines, RunOutcome, TaskDefinition,
    Trigger, TriggerKind,
};
use concierge_event::{AutomationEvent, Event, ProjectEvent, TaskActivity, TaskEvent};
use concierge_store::{Outgoing, PendingEvent, SealedKey, SharedEvent, Store, TaskKey};
use uuid::Uuid;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(0xa00 + n))
}

fn in_account(n: u128) -> AccountChoice {
    AccountChoice::Account(account(n))
}

fn email(text: &str) -> EmailAddress {
    EmailAddress::parse(text).unwrap()
}

fn automation(n: u128, project: Option<u128>) -> Automation {
    let definition = TaskDefinition::new(
        "Summarise my inbox",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    let definition = match project {
        Some(project) => definition.in_project(project_id(project)),
        None => definition,
    };
    Automation::new(
        AutomationId::from_uuid(Uuid::from_u128(0x300 + n)),
        name("Inbox digest"),
        definition,
        Trigger::LoginOrWake,
        RunMachines::one(MachineId::from_uuid(Uuid::from_u128(0x500))),
    )
}

fn run(n: u128, automation: &Automation) -> Run {
    Run::new(
        RunId::from_uuid(Uuid::from_u128(0x400 + n)),
        automation.id(),
        task_id(0x40 + n),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    )
}

fn message(task: u128, text: &str) -> Event {
    Event::Activity(TaskActivity::Message {
        task: task_id(task),
        author: concierge_event::Author::User,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

/// Everything `account`'s stream holds, as a push reads it.
fn outgoing(store: &Store, account: u128) -> Vec<Outgoing> {
    let stream = store.stream_for(in_account(account)).unwrap();
    store
        .reader()
        .unwrap()
        .outgoing_after(stream, 0, usize::MAX, usize::MAX)
        .unwrap()
}

fn seals(store: &Store, account: u128) -> Vec<String> {
    outgoing(store, account)
        .into_iter()
        .map(|event| event.seal.unwrap())
        .collect()
}

#[test]
fn each_event_names_the_key_of_its_task_project_or_account() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let in_project = automation(1, Some(1));
    let outside = automation(2, None);
    store
        .append_in(
            in_account(1),
            [
                Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
                Event::Automation(AutomationEvent::Saved(in_project.clone())),
                Event::Automation(AutomationEvent::Saved(outside.clone())),
                Event::Automation(AutomationEvent::RunEnded {
                    run: run(1, &in_project).id(),
                    outcome: RunOutcome::Completed,
                }),
                Event::Task(TaskEvent::Created(task(1))),
                message(1, "hello"),
            ],
            &[],
        )
        .unwrap();
    store
        .append_in(
            in_account(1),
            [Event::Automation(AutomationEvent::RunStarted(run(
                2,
                &in_project,
            )))],
            &[],
        )
        .unwrap();

    let project = format!("project:{}", project_id(1).uuid());
    let seals = seals(&store, 1);
    assert_eq!(seals[0], project, "a Project's own event");
    assert_eq!(seals[1], project, "an Automation in it");
    assert_eq!(seals[2], "account", "an Automation outside every Project");
    assert_eq!(
        seals.last().unwrap(),
        "task:0",
        "a Run's start is in its Task"
    );
    assert!(seals.contains(&"task:0".to_owned()));
}

#[test]
fn removing_a_collaborator_twice_moves_the_key_on_once() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store
        .append_in(
            in_account(1),
            [Event::Task(TaskEvent::Created(task(1)))],
            &[],
        )
        .unwrap();
    let removed = Event::Task(TaskEvent::CollaboratorRemoved {
        task: task_id(1),
        account: account(2),
        email: email("bo@example.com"),
        epoch: None,
    });
    store
        .append(Event::Task(TaskEvent::CollaboratorInvited {
            task: task_id(1),
            account: account(2),
            email: email("bo@example.com"),
            public_key: None,
        }))
        .unwrap();
    // Two Machines of the Account removing Bo at once both seal epoch 1.
    store.append(removed.clone()).unwrap();
    store.append(removed).unwrap();

    assert_eq!(store.reader().unwrap().task_epoch(task_id(1)).unwrap(), 1);
    store.rebuild_projections().unwrap();
    assert_eq!(store.reader().unwrap().task_epoch(task_id(1)).unwrap(), 1);
}

#[test]
fn a_removal_is_the_last_event_of_its_epoch_and_the_next_event_uses_the_next() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store
        .append_in(
            in_account(1),
            [Event::Task(TaskEvent::Created(task(1))), message(1, "hi")],
            &[],
        )
        .unwrap();
    let invited = Event::Task(TaskEvent::CollaboratorInvited {
        task: task_id(1),
        account: account(2),
        email: email("bo@example.com"),
        public_key: Some("cGs=".to_owned()),
    });
    let sealed = [SealedKey {
        account: account(2),
        epoch: 0,
        key: "c2VhbGVk".to_owned(),
    }];
    store.append_sealed(invited, &sealed).unwrap();
    store
        .append(Event::Task(TaskEvent::CollaboratorRemoved {
            task: task_id(1),
            account: account(2),
            email: email("bo@example.com"),
            epoch: None,
        }))
        .unwrap();
    store.append(message(1, "after")).unwrap();

    let events = outgoing(&store, 1);
    let seals: Vec<_> = events
        .iter()
        .map(|event| event.seal.clone().unwrap())
        .collect();
    let (last, before) = seals.split_last().unwrap();
    assert_eq!(last, "task:1", "{seals:?}");
    assert!(before.iter().all(|seal| seal == "task:0"), "{seals:?}");
    let carrying: Vec<_> = events
        .iter()
        .filter(|event| !event.sealed.is_empty())
        .collect();
    assert_eq!(carrying.len(), 1, "only the invitation carries keys");
    assert_eq!(carrying[0].sealed, sealed);
    assert!(carrying[0].event.payload.contains("collaborator_invited"));
    assert_eq!(store.reader().unwrap().task_epoch(task_id(1)).unwrap(), 1);

    // Read again, as a retried push does: the same keys, never sealed anew.
    assert_eq!(outgoing(&store, 1), events);

    // A rebuild counts the epoch again from the log.
    store.rebuild_projections().unwrap();
    assert_eq!(store.reader().unwrap().task_epoch(task_id(1)).unwrap(), 1);
}

#[test]
fn a_collaborator_writes_with_the_newest_key_it_has() {
    let (_ada_dir, mut ada, _) = store();
    let (_bo_dir, mut bo, _) = store();
    ada.add_stream(account(1)).unwrap();
    bo.add_stream(account(2)).unwrap();
    ada.append_in(
        in_account(1),
        [
            Event::Task(TaskEvent::Created(task(1))),
            message(1, "hello"),
            Event::Task(TaskEvent::CollaboratorInvited {
                task: task_id(1),
                account: account(2),
                email: email("bo@example.com"),
                public_key: None,
            }),
            Event::Task(TaskEvent::CollaboratorRemoved {
                task: task_id(1),
                account: account(2),
                email: email("bo@example.com"),
                epoch: None,
            }),
        ],
        &[],
    )
    .unwrap();
    let shared: Vec<SharedEvent> = outgoing(&ada, 1)
        .into_iter()
        .map(|event| SharedEvent::new(event.event, account(1), email("ada@example.com")))
        .collect();
    bo.ingest_shared_via(account(2), shared).unwrap();
    bo.keep_task_keys(
        account(2),
        &[TaskKey {
            task: task_id(1),
            epoch: 0,
            key: "a2V5".to_owned(),
        }],
    )
    .unwrap();

    bo.append(message(1, "still here?")).unwrap();

    let reader = bo.reader().unwrap();
    assert_eq!(reader.task_epoch(task_id(1)).unwrap(), 1);
    assert_eq!(reader.task_keys(account(2), task_id(1)).unwrap().len(), 1);
    assert_eq!(seals(&bo, 2), ["task:0"], "Bo never got the next key");
}

#[test]
fn events_waiting_for_their_keys_are_kept_until_taken_and_go_with_the_account() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let machine = MachineId::from_uuid(Uuid::from_u128(0x77));
    let waiting = |sequence: u64, own: bool| PendingEvent {
        own,
        machine,
        sequence,
        scope: Some(task_id(1).uuid()),
        envelope: format!("{{\"sequence\":{sequence}}}"),
    };
    store
        .update_pending(
            account(1),
            &[waiting(3, true), waiting(4, true), waiting(9, false)],
            &[],
        )
        .unwrap();
    let reader = store.reader().unwrap();
    assert_eq!(reader.pending(account(1)).unwrap().len(), 3);
    assert_eq!(reader.pending_heads(account(1)).unwrap(), [(machine, 4)]);

    store
        .update_pending(account(1), &[], &[(machine, 3)])
        .unwrap();
    assert_eq!(
        reader.pending(account(1)).unwrap(),
        [waiting(4, true), waiting(9, false)]
    );

    store
        .keep_task_keys(
            account(1),
            &[TaskKey {
                task: task_id(1),
                epoch: 0,
                key: "a2V5".to_owned(),
            }],
        )
        .unwrap();
    store.forget_account(account(1)).unwrap();
    assert_eq!(reader.pending(account(1)).unwrap(), []);
    assert_eq!(reader.task_keys(account(1), task_id(1)).unwrap(), []);
}

#[test]
fn a_task_removed_from_the_server_drops_its_waiting_events() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let machine = MachineId::from_uuid(Uuid::from_u128(0x77));
    store
        .update_pending(
            account(1),
            &[PendingEvent {
                own: false,
                machine,
                sequence: 1,
                scope: Some(task_id(1).uuid()),
                envelope: "{}".to_owned(),
            }],
            &[],
        )
        .unwrap();

    store.remove_task_from(task_id(1), account(1)).unwrap();

    assert_eq!(store.reader().unwrap().pending(account(1)).unwrap(), []);
}

#[test]
fn dropping_an_own_waiting_event_takes_the_ones_above_it_so_the_run_stays_unbroken() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let machine = MachineId::from_uuid(Uuid::from_u128(0x77));
    let waiting = |sequence: u64, task: u128| PendingEvent {
        own: true,
        machine,
        sequence,
        scope: Some(task_id(task).uuid()),
        envelope: format!("{{\"sequence\":{sequence}}}"),
    };
    // #8 is about the Task that goes, #9 about another.
    store
        .update_pending(account(1), &[waiting(8, 1), waiting(9, 2)], &[])
        .unwrap();
    assert_eq!(
        store.reader().unwrap().pending_heads(account(1)).unwrap(),
        [(machine, 9)]
    );

    store.remove_task_from(task_id(1), account(1)).unwrap();

    let reader = store.reader().unwrap();
    assert_eq!(reader.pending(account(1)).unwrap(), []);
    assert_eq!(reader.pending_heads(account(1)).unwrap(), []);
}

fn collaborator(task: u128, who: u128, invited: bool, epoch: Option<u32>) -> Event {
    let (account, email) = (account(who), email(&format!("c{who}@example.com")));
    Event::Task(if invited {
        TaskEvent::CollaboratorInvited {
            task: task_id(task),
            account,
            email,
            public_key: None,
        }
    } else {
        TaskEvent::CollaboratorRemoved {
            task: task_id(task),
            account,
            email,
            epoch,
        }
    })
}

/// Hands `to` what `from` wrote in its stream of Account 1 and `to`
/// doesn't hold yet, as the server would.
fn trade(from: &Store, to: &mut Store) {
    let stream = from.stream_for(in_account(1)).unwrap();
    let held = to
        .holds_for(account(1))
        .unwrap()
        .into_iter()
        .find_map(|(machine, top)| (machine == stream).then_some(top))
        .unwrap_or(0);
    let events = from
        .reader()
        .unwrap()
        .outgoing_after(stream, held, usize::MAX, usize::MAX)
        .unwrap()
        .into_iter()
        .map(|outgoing| outgoing.event)
        .collect();
    to.ingest_via(account(1), events).unwrap();
}

#[test]
fn two_machines_removing_different_collaborators_at_once_move_the_key_on_once() {
    let (_one_dir, mut one, _) = store();
    let (_two_dir, mut two, _) = common::store_at(1_700_000_500_000);
    one.add_stream(account(1)).unwrap();
    two.add_stream(account(1)).unwrap();
    one.append_in(
        in_account(1),
        [
            Event::Task(TaskEvent::Created(task(1))),
            message(1, "hello"),
            collaborator(1, 2, true, None),
            collaborator(1, 3, true, None),
        ],
        &[],
    )
    .unwrap();
    trade(&one, &mut two);

    // Each Machine removes a different Collaborator before it hears of the
    // other's removal, and both seal the key of epoch 1.
    one.append(collaborator(1, 2, false, Some(1))).unwrap();
    two.append(collaborator(1, 3, false, Some(1))).unwrap();
    trade(&one, &mut two);
    trade(&two, &mut one);

    for store in [&mut one, &mut two] {
        assert_eq!(store.reader().unwrap().task_epoch(task_id(1)).unwrap(), 1);
        store.rebuild_projections().unwrap();
        assert_eq!(store.reader().unwrap().task_epoch(task_id(1)).unwrap(), 1);
        store.append(message(1, "after")).unwrap();
        assert_eq!(seals(store, 1).last().unwrap(), "task:1");
    }

    // A removal made after hearing of those moves on to the epoch it names.
    one.append(collaborator(1, 2, true, None)).unwrap();
    one.append(collaborator(1, 2, false, Some(2))).unwrap();
    trade(&one, &mut two);
    assert_eq!(two.reader().unwrap().task_epoch(task_id(1)).unwrap(), 2);
}
