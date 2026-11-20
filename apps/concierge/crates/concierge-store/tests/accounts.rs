//! Several Accounts on one Machine (ADR 0097): a stream per Account and one
//! of This Machine only, where each thing's events go, how a new Task
//! settles into its Account with its first message, moves between Accounts,
//! removals from one of them and signing out.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::path::PathBuf;

use common::{folder, name, project, project_id, store, task, task_id};
use concierge_core::{
    Access, AccessLevel, AccountChoice, AccountId, ApprovalMode, Automation, AutomationId,
    EmailAddress, MachineId, Run, RunCause, RunId, RunMachines, Skill, SkillName, TaskDefinition,
    Trigger, TriggerKind,
};
use concierge_event::{
    Author, AutomationEvent, Event, FileContent, FilesEvent, ProjectEvent, ProjectFile,
    ProjectFileRoot, Recorded, SkillEvent, TaskActivity, TaskEvent, is_tombstone,
};
use concierge_store::{Store, StoreError, Thing};
use uuid::Uuid;

const HERE: AccountChoice = AccountChoice::ThisMachineOnly;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(0xa00 + n))
}

fn in_account(n: u128) -> AccountChoice {
    AccountChoice::Account(account(n))
}

fn said(task: u128, author: Author, text: &str) -> Event {
    Event::Activity(TaskActivity::Message {
        task: task_id(task),
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

fn picked(task: u128, account: AccountChoice) -> Event {
    Event::Task(TaskEvent::AccountPicked {
        task: task_id(task),
        account,
    })
}

fn created(task: u128) -> Event {
    Event::Task(TaskEvent::Created(common::task(task)))
}

fn project_created(n: u128) -> Event {
    Event::Project(ProjectEvent::Created(project(n, "Taxes")))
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
        task_id(n),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    )
}

fn skill(name: &str) -> Skill {
    Skill::parse(format!(
        "---\nname: {name}\ndescription: Does {name}\n---\nBody\n"
    ))
    .unwrap()
}

/// Every event of `stream`, in sequence order.
fn events_of(store: &Store, stream: MachineId) -> Vec<concierge_event::Replicated> {
    store
        .stream_events_after(stream, 0, usize::MAX, usize::MAX)
        .unwrap()
}

fn stream(store: &Store, account: AccountChoice) -> MachineId {
    store.stream_for(account).unwrap()
}

fn live(store: &Store, stream: MachineId) -> Vec<String> {
    events_of(store, stream)
        .into_iter()
        .map(|event| event.payload)
        .filter(|payload| !is_tombstone(payload))
        .collect()
}

/// Hands `to` what `from` wrote in its stream of `account` and `to` doesn't
/// hold yet, as that Account's server would.
fn deliver_via(from: &Store, to: &mut Store, account: AccountId) -> concierge_store::Ingested {
    let stream = stream(from, AccountChoice::Account(account));
    let held = to
        .holds_for(account)
        .unwrap()
        .into_iter()
        .find_map(|(machine, top)| (machine == stream).then_some(top))
        .unwrap_or(0);
    let events = from
        .stream_events_after(stream, held, usize::MAX, usize::MAX)
        .unwrap();
    to.ingest_via(account, events).unwrap()
}

fn history(store: &Store, task: u128) -> Vec<(concierge_event::Hlc, Event)> {
    store
        .reader()
        .unwrap()
        .history(task_id(task), None, 100)
        .unwrap()
        .entries
        .into_iter()
        .map(|Recorded { at, event, .. }| (at, event))
        .collect()
}

fn unwritable(error: StoreError) -> String {
    match error {
        StoreError::Unwritable { reason } => reason,
        other => panic!("expected Unwritable, got {other:?}"),
    }
}

#[test]
fn each_accounts_stream_is_numbered_without_gaps() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();

    store
        .append_in(in_account(1), [project_created(1)], &[])
        .unwrap();
    store
        .append_in(in_account(2), [project_created(2)], &[])
        .unwrap();
    for n in [1, 2, 1, 2, 2] {
        store
            .append(Event::Project(ProjectEvent::Renamed {
                project: project_id(n),
                name: name("Renamed"),
            }))
            .unwrap();
    }

    for (n, count) in [(1, 3), (2, 4)] {
        let stream = stream(&store, in_account(n));
        let sequences: Vec<u64> = events_of(&store, stream)
            .iter()
            .map(|event| event.id.sequence)
            .collect();
        assert_eq!(sequences, (1..=count).collect::<Vec<_>>());
        assert_eq!(store.last_sequence(stream), count);
    }
    assert_eq!(events_of(&store, store.machine()), []);
}

#[test]
fn every_event_goes_into_the_stream_of_the_account_its_thing_lives_in() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    let in_project = automation(1, Some(1));
    let outside = automation(2, None);

    store
        .append_in(in_account(1), [project_created(1)], &[])
        .unwrap();
    // An Automation in a Project goes where the Project is, whatever the
    // caller says.
    let saved = store
        .append_in(
            in_account(2),
            [Event::Automation(AutomationEvent::Saved(
                in_project.clone(),
            ))],
            &[],
        )
        .unwrap();
    assert_eq!(saved[0].id.machine, stream(&store, in_account(1)));
    store
        .append_in(
            in_account(2),
            [
                Event::Automation(AutomationEvent::Saved(outside.clone())),
                Event::Skill(SkillEvent::Saved(skill("tidy"))),
            ],
            &[],
        )
        .unwrap();

    let later = store
        .append_all([
            Event::Automation(AutomationEvent::RunStarted(run(5, &outside))),
            Event::Automation(AutomationEvent::RunEnded {
                run: run(5, &outside).id(),
                outcome: concierge_core::RunOutcome::Completed,
            }),
            Event::Skill(SkillEvent::Enabled {
                skill: SkillName::new("tidy").unwrap(),
                enabled: false,
            }),
            Event::Project(ProjectEvent::Placed {
                project: project_id(1),
                rank: 3,
            }),
            Event::Automation(AutomationEvent::Placed {
                automation: in_project.id(),
                rank: 1,
            }),
        ])
        .unwrap();

    let machines: Vec<MachineId> = later.iter().map(|recorded| recorded.id.machine).collect();
    let (one, two) = (stream(&store, in_account(1)), stream(&store, in_account(2)));
    assert_eq!(machines, [two, two, two, one, one]);
    let reader = store.reader().unwrap();
    assert_eq!(
        reader.home(&Thing::Project(project_id(1))).unwrap(),
        Some(in_account(1))
    );
    assert_eq!(
        reader.home(&Thing::Automation(outside.id())).unwrap(),
        Some(in_account(2))
    );
    assert_eq!(
        reader
            .home(&Thing::Skill(SkillName::new("tidy").unwrap()))
            .unwrap(),
        Some(in_account(2))
    );
}

#[test]
fn creating_something_in_an_account_the_machine_isnt_signed_in_to_is_refused() {
    let (_directory, mut store, _) = store();

    let error = store
        .append_in(in_account(1), [project_created(1)], &[])
        .unwrap_err();

    assert!(unwritable(error).contains("isn't signed in"));
    assert_eq!(store.reader().unwrap().projects().unwrap(), []);
}

#[test]
fn switching_a_tasks_account_before_its_first_message_never_reaches_an_account() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();

    let recorded = store.append_in(in_account(1), [created(1)], &[]).unwrap();
    store
        .append_all([
            picked(1, in_account(2)),
            picked(1, HERE),
            picked(1, in_account(2)),
            said(1, Author::Claude, "Ready when you are"),
        ])
        .unwrap();

    // The store picked the Account it was created for, right after it.
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[1].event, picked(1, in_account(1)));
    for n in [1, 2] {
        assert_eq!(events_of(&store, stream(&store, in_account(n))), []);
    }
    assert_eq!(events_of(&store, store.machine()).len(), 6);
    let reader = store.reader().unwrap();
    assert_eq!(
        reader.account_pick(task_id(1)).unwrap(),
        Some(in_account(2))
    );
    assert_eq!(reader.home(&Thing::Task(task_id(1))).unwrap(), Some(HERE));
}

#[test]
fn the_first_message_moves_the_task_into_its_picked_account_and_folds_the_same() {
    let (_directory, mut store, _) = store();
    let (_twin_directory, mut twin, _) = common::store();
    store.add_stream(account(1)).unwrap();
    let before = [
        picked(1, in_account(1)),
        Event::Task(TaskEvent::Renamed {
            task: task_id(1),
            title: name("Invoices"),
        }),
        said(1, Author::Claude, "Hello"),
    ];
    let first = said(1, Author::User, "Find the invoice from March");

    store.append_in(HERE, [created(1)], &[]).unwrap();
    store.append_all(before.clone()).unwrap();
    let written = store.append(first.clone()).unwrap();
    twin.append_all([created(1)]).unwrap();
    twin.append_all(before).unwrap();
    twin.append(first).unwrap();

    let account_stream = stream(&store, in_account(1));
    assert_eq!(
        written.id,
        concierge_event::EventId {
            machine: account_stream,
            sequence: 5
        }
    );
    // The copies keep their clocks, the originals are tombstones.
    let copies = events_of(&store, account_stream);
    let originals = events_of(&store, store.machine());
    assert_eq!(copies.len(), 5);
    assert_eq!(originals.len(), 4);
    assert!(originals.iter().all(|event| is_tombstone(&event.payload)));
    for (copy, original) in copies.iter().zip(&originals) {
        assert_eq!(copy.at, original.at);
        assert_eq!(copy.task, Some(task_id(1)));
    }
    let (reader, twins) = (store.reader().unwrap(), twin.reader().unwrap());
    assert_eq!(
        reader.task(task_id(1)).unwrap(),
        twins.task(task_id(1)).unwrap()
    );
    assert_eq!(history(&store, 1), history(&twin, 1));
    assert_eq!(reader.search("invoice", 10).unwrap().len(), 1);
    assert_eq!(
        reader.home(&Thing::Task(task_id(1))).unwrap(),
        Some(in_account(1))
    );

    // Folding the log again gives the same.
    store.rebuild_projections().unwrap();
    assert_eq!(history(&store, 1), history(&twin, 1));
}

#[test]
fn a_task_picked_for_this_machine_only_stays_there() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();

    store.append_in(in_account(1), [created(1)], &[]).unwrap();
    store
        .append_all([picked(1, HERE), said(1, Author::User, "Stay here")])
        .unwrap();

    assert_eq!(events_of(&store, stream(&store, in_account(1))), []);
    assert_eq!(live(&store, store.machine()).len(), 4);
}

#[test]
fn a_task_in_a_project_settles_where_the_project_lives() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store
        .append_in(in_account(1), [project_created(1)], &[])
        .unwrap();

    // A pick says nothing for a Task in a Project.
    store
        .append_in(
            in_account(2),
            [Event::Task(TaskEvent::Created(
                task(1).in_project(project_id(1)),
            ))],
            &[],
        )
        .unwrap();
    store.append(said(1, Author::User, "Hi")).unwrap();

    assert_eq!(live(&store, stream(&store, in_account(1))).len(), 3);
    assert_eq!(events_of(&store, stream(&store, in_account(2))), []);
}

#[test]
fn a_settled_task_moves_into_a_project_of_another_account_with_its_history() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store
        .append_in(in_account(1), [project_created(1)], &[])
        .unwrap();
    store
        .append_in(in_account(2), [project_created(2)], &[])
        .unwrap();
    store.append_in(HERE, [project_created(3)], &[]).unwrap();
    store.append_in(in_account(1), [created(1)], &[]).unwrap();
    store.append(said(1, Author::User, "Hi")).unwrap();

    // Account 1 to a Project of Account 2, then to one on This Machine only,
    // then back to one of Account 1, which removed it when it left.
    for (project, home) in [(2, in_account(2)), (3, HERE), (1, in_account(1))] {
        let before = store.home(&Thing::Task(task_id(1))).unwrap().unwrap();
        let (recorded, moved) = store
            .move_task_into(task_id(1), Some(project_id(project)))
            .unwrap();

        assert!(matches!(
            recorded.event,
            Event::Task(TaskEvent::Moved { project: Some(p), .. }) if p == project_id(project)
        ));
        let moved = moved.expect("the Task went where the Project lives");
        assert_eq!((moved.from, moved.to), (before, home));
        assert_eq!(moved.tasks, [task_id(1)]);
        assert_eq!(store.home(&Thing::Task(task_id(1))).unwrap(), Some(home));
        let reader = store.reader().unwrap();
        let task = reader.task(task_id(1)).unwrap().unwrap().task;
        assert_eq!(task.project(), Some(project_id(project)));
        assert!(
            history(&store, 1)
                .iter()
                .any(|(_, event)| *event == said(1, Author::User, "Hi")),
            "the history moved with it"
        );
        assert!(
            !live(&store, stream(&store, before))
                .iter()
                .any(|payload| payload.contains("\"Hi\"")),
            "nothing of it is left where it was"
        );
    }
}

#[test]
fn a_task_moves_into_a_project_where_it_lives_without_moving_its_events() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store
        .append_in(in_account(1), [project_created(1)], &[])
        .unwrap();
    store
        .append_in(in_account(1), [created(1), created(3)], &[])
        .unwrap();
    store.append(said(1, Author::User, "Hi")).unwrap();
    let copies = events_of(&store, stream(&store, in_account(1))).len();

    let (_, moved) = store
        .move_task_into(task_id(1), Some(project_id(1)))
        .unwrap();
    // A Task that hasn't started stays on This Machine only for now, and
    // follows its Project with its first message.
    let (_, unstarted) = store
        .move_task_into(task_id(3), Some(project_id(1)))
        .unwrap();
    store.append(said(3, Author::User, "Hi")).unwrap();

    assert_eq!(moved, None);
    assert_eq!(unstarted, None);
    assert_eq!(
        events_of(&store, stream(&store, in_account(1))).len(),
        copies + 1 + 4,
        "the Moved event, then the second Task settling with its first message"
    );
    assert_eq!(
        store.home(&Thing::Task(task_id(3))).unwrap(),
        Some(in_account(1))
    );
}

#[test]
fn a_shared_task_that_cannot_move_stays_where_it_was() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.append_in(HERE, [project_created(2)], &[]).unwrap();
    store
        .append_in(
            in_account(1),
            [
                created(1),
                Event::Task(TaskEvent::CollaboratorInvited {
                    task: task_id(1),
                    account: account(9),
                    email: EmailAddress::parse("bo@example.com").unwrap(),
                    public_key: None,
                }),
            ],
            &[],
        )
        .unwrap();
    store.append(said(1, Author::User, "Hi")).unwrap();
    let before = events_of(&store, stream(&store, in_account(1)));

    let error = store
        .move_task_into(task_id(1), Some(project_id(2)))
        .unwrap_err();

    assert!(unwritable(error).contains("Collaborators"));
    assert_eq!(events_of(&store, stream(&store, in_account(1))), before);
    let reader = store.reader().unwrap();
    assert_eq!(
        reader.task(task_id(1)).unwrap().unwrap().task.project(),
        None
    );
}

/// Our store and another Machine of Account 1, which maps the Project's
/// Folder somewhere of its own.
fn a_project_with_everything(store: &mut Store) -> (tempfile::TempDir, Store, Automation) {
    let (directory, mut other, _) = common::store_at(1_700_000_500_000);
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    other.add_stream(account(1)).unwrap();
    let automation = automation(7, Some(1));
    store
        .append_in(
            in_account(1),
            [
                Event::Project(ProjectEvent::Created(
                    project(1, "Taxes").with_folder(folder("/home/me/a")),
                )),
                Event::Automation(AutomationEvent::Saved(automation.clone())),
            ],
            &[],
        )
        .unwrap();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1).in_project(project_id(1)))),
            said(1, Author::User, "Sort the receipts"),
            Event::Task(TaskEvent::Created(task(7).in_project(project_id(1)))),
            Event::Automation(AutomationEvent::RunStarted(run(7, &automation))),
            said(7, Author::User, "Summarise my inbox"),
            Event::Files(FilesEvent::ProjectFileStored {
                project: project_id(1),
                file: ProjectFile {
                    root: ProjectFileRoot::Directory,
                    path: PathBuf::from("CLAUDE.md"),
                },
                content: FileContent::Removed,
                base: None,
            }),
        ])
        .unwrap();
    deliver_via(store, &mut other, account(1));
    other
        .append(Event::Project(ProjectEvent::FolderMapped {
            project: project_id(1),
            folder: folder("/home/me/a"),
            path: Some(folder("/Users/bo/a")),
        }))
        .unwrap();
    other
        .append(said(1, Author::User, "From the other Machine"))
        .unwrap();
    deliver_via(&other, store, account(1));
    (directory, other, automation)
}

#[test]
fn a_project_moves_with_its_tasks_automations_runs_and_files() {
    let (_directory, mut store, _) = store();
    let (_other_directory, _other, automation) = a_project_with_everything(&mut store);
    assert_eq!(store.holds_for(account(1)).unwrap().len(), 1);

    let moved = store
        .move_to(&Thing::Project(project_id(1)), in_account(2))
        .unwrap();

    assert_eq!(moved.from, in_account(1));
    assert_eq!(moved.to, in_account(2));
    assert_eq!(moved.projects, [project_id(1)]);
    assert_eq!(moved.tasks, [task_id(1), task_id(7)]);
    assert_eq!(moved.automations, [automation.id()]);
    // Nothing of it is left in Account 1, here.
    assert_eq!(
        live(&store, stream(&store, in_account(1))),
        Vec::<String>::new()
    );
    let copies = live(&store, stream(&store, in_account(2)));
    assert!(
        copies
            .iter()
            .any(|payload| payload.contains("From the other Machine"))
    );
    // Where the other Machine has the Folder stays with it.
    assert!(
        !copies
            .iter()
            .any(|payload| payload.contains("folder_mapped"))
    );
    let reader = store.reader().unwrap();
    assert!(reader.project(project_id(1)).unwrap().is_some());
    assert_eq!(reader.project_files(project_id(1)).unwrap().len(), 1);
    assert_eq!(reader.runs(automation.id()).unwrap().len(), 1);
    assert_eq!(
        reader.task(task_id(1)).unwrap().unwrap().task.project(),
        Some(project_id(1))
    );
    for thing in [
        Thing::Project(project_id(1)),
        Thing::Task(task_id(1)),
        Thing::Task(task_id(7)),
        Thing::Automation(automation.id()),
    ] {
        assert_eq!(
            reader.home(&thing).unwrap(),
            Some(in_account(2)),
            "{thing:?}"
        );
    }
    // Account 1 removes what moved, and it can still come back there.
    let back = store
        .move_to(&Thing::Project(project_id(1)), in_account(1))
        .unwrap();
    assert_eq!((back.from, back.to), (in_account(2), in_account(1)));
    assert_eq!(back.tasks, [task_id(1), task_id(7)]);
    assert_eq!(
        store.home(&Thing::Project(project_id(1))).unwrap(),
        Some(in_account(1))
    );
    assert!(
        live(&store, stream(&store, in_account(1)))
            .iter()
            .any(|payload| payload.contains("From the other Machine"))
    );
}

#[test]
fn another_machines_folder_mapping_arriving_through_the_old_account_after_a_move_stays_behind() {
    let (_directory, mut store, _) = store();
    let (_other_directory, mut other, _) = a_project_with_everything(&mut store);
    store
        .move_to(&Thing::Project(project_id(1)), in_account(2))
        .unwrap();
    other
        .append(Event::Project(ProjectEvent::FolderMapped {
            project: project_id(1),
            folder: folder("/home/me/a"),
            path: Some(folder("/Users/bo/late")),
        }))
        .unwrap();
    other
        .append(said(1, Author::User, "Written after the move"))
        .unwrap();

    deliver_via(&other, &mut store, account(1));

    let copies = live(&store, stream(&store, in_account(2)));
    assert!(
        copies
            .iter()
            .any(|payload| payload.contains("Written after the move"))
    );
    assert!(
        !copies
            .iter()
            .any(|payload| payload.contains("/Users/bo/late"))
    );
}

#[test]
fn a_task_in_a_project_or_a_shared_one_does_not_move_alone() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store
        .append_in(in_account(1), [project_created(1)], &[])
        .unwrap();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1).in_project(project_id(1)))),
            created(2),
            Event::Task(TaskEvent::CollaboratorInvited {
                task: task_id(2),
                account: account(9),
                email: EmailAddress::parse("bo@example.com").unwrap(),
                public_key: None,
            }),
        ])
        .unwrap();

    let in_project = store
        .move_to(&Thing::Task(task_id(1)), in_account(2))
        .unwrap_err();
    let shared = store
        .move_to(&Thing::Task(task_id(2)), in_account(2))
        .unwrap_err();
    let same = store
        .move_to(&Thing::Project(project_id(1)), in_account(1))
        .unwrap_err();

    assert!(unwritable(in_project).contains("is in a Project"));
    assert!(unwritable(shared).contains("Collaborators"));
    assert!(unwritable(same).contains("already"));
}

#[test]
fn a_removal_from_one_account_leaves_a_copy_that_moved_to_another() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store.append_in(in_account(1), [created(1)], &[]).unwrap();
    store.append(said(1, Author::User, "Keep me")).unwrap();
    store
        .move_to(&Thing::Task(task_id(1)), in_account(2))
        .unwrap();

    let still = store.remove_task_from(task_id(1), account(1)).unwrap();

    assert!(still);
    assert!(store.reader().unwrap().task(task_id(1)).unwrap().is_some());
    assert_eq!(live(&store, stream(&store, in_account(2))).len(), 3);

    // Removed from where it lives, it is gone.
    assert!(!store.remove_task_from(task_id(1), account(2)).unwrap());
    assert!(store.reader().unwrap().task(task_id(1)).unwrap().is_none());
}

#[test]
fn signing_out_drops_only_that_accounts_events_and_signing_in_again_brings_them_back() {
    let (_directory, mut store, _) = store();
    let (_other_directory, other, _) = a_project_with_everything(&mut store);
    store
        .append_in(
            in_account(2),
            [Event::Project(ProjectEvent::Created(project(2, "Work")))],
            &[],
        )
        .unwrap();
    store.append_in(HERE, [created(3)], &[]).unwrap();
    let old = stream(&store, in_account(1));
    let on_the_server = events_of(&store, old);

    let dropped = store.forget_account(account(1)).unwrap();

    assert_eq!(dropped, [task_id(1), task_id(7)]);
    let reader = store.reader().unwrap();
    assert!(reader.project(project_id(1)).unwrap().is_none());
    assert!(reader.project(project_id(2)).unwrap().is_some());
    assert!(reader.task(task_id(3)).unwrap().is_some());
    assert_eq!(store.stream_for(in_account(1)), None);
    assert_eq!(store.holds_for(account(1)).unwrap(), []);
    assert_eq!(store.forget_account(account(1)).unwrap(), []);

    // A new sign-in gets a new stream, and the pull brings it all back.
    let new = store.add_stream(account(1)).unwrap();
    assert_ne!(new, old);
    let back = store.ingest_via(account(1), on_the_server).unwrap();
    assert_eq!(back.refused, 0);
    deliver_via(&other, &mut store, account(1));
    let reader = store.reader().unwrap();
    assert!(reader.project(project_id(1)).unwrap().is_some());
    assert!(reader.task(task_id(1)).unwrap().is_some());
    assert_eq!(
        reader.home(&Thing::Project(project_id(1))).unwrap(),
        Some(in_account(1))
    );
}

#[test]
fn this_machine_only_and_other_accounts_never_show_in_an_accounts_holds() {
    let (_directory, mut store, _) = store();
    let (_other_directory, other, _) = a_project_with_everything(&mut store);
    store.append_in(HERE, [created(3)], &[]).unwrap();
    store
        .append_in(in_account(2), [project_created(2)], &[])
        .unwrap();

    let other_stream = other.stream_for(in_account(1)).unwrap();
    assert_eq!(
        store.holds_for(account(1)).unwrap(),
        [(other_stream, other.last_sequence(other_stream))]
    );
    assert_eq!(store.holds_for(account(2)).unwrap(), []);
}

#[test]
fn a_machine_that_came_through_one_account_is_refused_through_another() {
    let (_directory, mut store, _) = store();
    let (_other_directory, other, _) = a_project_with_everything(&mut store);
    let other_events = other
        .stream_events_after(other.stream_for(in_account(1)).unwrap(), 0, 100, usize::MAX)
        .unwrap();
    let own = events_of(&store, stream(&store, in_account(1)));

    let through_two = store.ingest_via(account(2), other_events.clone()).unwrap();
    let echo = store.ingest_via(account(1), own).unwrap();

    assert_eq!(through_two.refused, other_events.len());
    assert_eq!(through_two.added, 0);
    assert_eq!((echo.added, echo.refused), (0, 0));
}

#[test]
fn adopting_the_stream_keeps_the_machines_id_with_the_account_it_was_signed_in_to() {
    let (_directory, mut store, _) = store();
    let (_other_directory, mut other, _) = common::store_at(1_700_000_500_000);
    store
        .append_all([project_created(1), created(1), said(1, Author::User, "Hi")])
        .unwrap();
    other.append_all([created(2)]).unwrap();
    common::deliver(&other, &mut store);
    let legacy = store.machine();

    let local = store.adopt_stream(legacy, account(1)).unwrap();

    assert_ne!(local, legacy);
    assert_eq!(store.machine(), local);
    assert_eq!(store.stream_for(in_account(1)), Some(legacy));
    assert_eq!(store.holds_for(account(1)).unwrap(), [(other.machine(), 1)]);
    for thing in [
        Thing::Project(project_id(1)),
        Thing::Task(task_id(1)),
        Thing::Task(task_id(2)),
    ] {
        assert_eq!(
            store.home(&thing).unwrap(),
            Some(in_account(1)),
            "{thing:?}"
        );
    }
    let next = store.append(said(1, Author::User, "Again")).unwrap();
    assert_eq!(
        next.id,
        concierge_event::EventId {
            machine: legacy,
            sequence: 4
        }
    );
    assert_eq!(events_of(&store, local), []);
    assert!(store.adopt_stream(local, account(2)).is_ok());
    assert!(store.adopt_stream(legacy, account(3)).is_err());
}

#[test]
fn only_a_tombstone_may_replace_an_event_and_only_signing_out_deletes_one() {
    let (directory, mut store, _) = store();
    store.append_all([project_created(1), created(1)]).unwrap();
    let connection = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();

    let bare = connection.execute(
        "UPDATE events SET payload = ?1 WHERE task IS NULL",
        [concierge_event::BARE_TOMBSTONE],
    );
    let other = connection.execute(
        "UPDATE events SET payload = '{\"group\":\"tombstone\",\"x\":1}' WHERE task IS NULL",
        [],
    );
    let deleted = connection.execute("DELETE FROM events", []);

    assert_eq!(bare.unwrap(), 1);
    assert!(other.is_err());
    assert!(deleted.is_err());
}

#[test]
fn a_stream_takes_the_machine_id_the_daemon_signed_in_with_unless_the_log_knows_it() {
    let (_directory, mut store, _) = store();
    let chosen = MachineId::from_uuid(Uuid::from_u128(0xbee));

    store.add_stream_as(chosen, account(1)).unwrap();

    assert_eq!(store.stream_for(in_account(1)), Some(chosen));
    let again = store
        .add_stream_as(store.machine(), account(2))
        .unwrap_err();
    assert!(unwritable(again).contains("in the log already"));
    let second = store
        .add_stream_as(MachineId::from_uuid(Uuid::from_u128(0xbef)), account(1))
        .unwrap_err();
    assert!(unwritable(second).contains("signed in to the Account"));
}

#[test]
fn a_moves_note_lands_with_the_move_and_not_with_a_refused_one() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store.append_in(in_account(1), [created(1)], &[]).unwrap();
    store.append(said(1, Author::User, "Move me")).unwrap();

    let moved = store
        .move_to_noting(&Thing::Task(task_id(1)), in_account(2), |moved| {
            vec![("pending-moves:test".to_owned(), moved.tasks[0].to_string())]
        })
        .unwrap();
    let refused = store.move_to_noting(&Thing::Task(task_id(1)), in_account(2), |_| {
        vec![("pending-moves:refused".to_owned(), "never".to_owned())]
    });

    assert_eq!(moved.from, in_account(1));
    assert_eq!(
        store.meta("pending-moves:test").unwrap(),
        Some(task_id(1).to_string())
    );
    assert!(unwritable(refused.unwrap_err()).contains("already"));
    assert_eq!(store.meta("pending-moves:refused").unwrap(), None);
}

/// Which of the events in `account`'s stream go to its server marked as
/// moved in, by their payloads.
fn moved_in(store: &Store, account: AccountChoice) -> Vec<(bool, String)> {
    store
        .reader()
        .unwrap()
        .outgoing_after(stream(store, account), 0, usize::MAX, usize::MAX)
        .unwrap()
        .into_iter()
        .map(|outgoing| (outgoing.moved_in, outgoing.event.payload))
        .collect()
}

#[test]
fn the_copies_a_move_writes_into_an_account_go_to_its_server_marked_as_moved_in() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store.append_in(in_account(1), [created(1)], &[]).unwrap();
    store.append(said(1, Author::User, "Hi")).unwrap();
    store.append_in(in_account(1), [created(2)], &[]).unwrap();
    store.append(said(2, Author::User, "Stays")).unwrap();

    store
        .move_to(&Thing::Task(task_id(1)), in_account(2))
        .unwrap();
    store.append(said(1, Author::User, "Later")).unwrap();

    let marks = |store: &Store, account: AccountChoice, text: &str| -> Vec<bool> {
        moved_in(store, account)
            .into_iter()
            .filter(|(_, payload)| payload.contains(text))
            .map(|(marked, _)| marked)
            .collect()
    };
    assert_eq!(marks(&store, in_account(2), "\"Hi\""), [true], "a copy");
    assert_eq!(
        marks(&store, in_account(2), "\"Later\""),
        [false],
        "written in the Account itself"
    );
    assert_eq!(marks(&store, in_account(1), "\"Stays\""), [false]);

    // Back into the Account it left, by way of This Machine only.
    store.move_to(&Thing::Task(task_id(1)), HERE).unwrap();
    store
        .move_to(&Thing::Task(task_id(1)), in_account(1))
        .unwrap();

    assert_eq!(marks(&store, in_account(1), "\"Hi\""), [true]);
    assert_eq!(marks(&store, in_account(1), "\"Later\""), [true]);
}
