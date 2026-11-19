//! Tasks shared between Accounts (ADR 0066, 0086): what this Machine takes
//! from another Account's events, and who shares each Task.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{folder, name, project, project_id, store_at, task, task_id};
use concierge_core::{
    Access, AccessLevel, AccountId, ApprovalMode, AskReason, EmailAddress, FolderMode, Grant,
    Harness, SessionId, Task, TaskId,
};
use concierge_event::{
    Author, Event, EventId, Hlc, PermissionOutcome, ProjectEvent, Replicated, TaskActivity,
    TaskEvent, encode_event,
};
use concierge_store::{SharedEvent, Store};
use uuid::Uuid;

const ADA: u128 = 0xa1;
const BO: u128 = 0xb0;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(n))
}

fn email(n: u128) -> EmailAddress {
    EmailAddress::parse(if n == ADA {
        "ada@example.com"
    } else {
        "bo@example.com"
    })
    .unwrap()
}

/// What one Machine wrote, as another Account's Machine receives it: the
/// events another store recorded, passed on with that store's Account.
fn shared_from(from: &Store, owner: u128, after: u64) -> Vec<SharedEvent> {
    from.own_events_after(after, usize::MAX, usize::MAX)
        .unwrap()
        .into_iter()
        .map(|event| SharedEvent::new(event, account(owner), email(owner)))
        .collect()
}

fn invited(task: TaskId, who: u128) -> Event {
    Event::Task(TaskEvent::CollaboratorInvited {
        task,
        account: account(who),
        email: email(who),
        public_key: None,
    })
}

fn removed(task: TaskId, who: u128) -> Event {
    Event::Task(TaskEvent::CollaboratorRemoved {
        task,
        account: account(who),
        email: email(who),
        epoch: None,
    })
}

fn message(task: TaskId, text: &str) -> Event {
    Event::Activity(TaskActivity::Message {
        task,
        author: Author::User,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

/// A Task Ada started at Full access with a Grant, in Auto, and shared with
/// Bo.
fn adas_shared_task(ada: &mut Store) {
    let full = Access::new(AccessLevel::FullAccess)
        .with_grant(Grant::ComputerUse)
        .unwrap();
    let mine = task(1);
    let task = Task::new(mine.id(), mine.session(), full, ApprovalMode::Auto);
    ada.append(Event::Task(TaskEvent::Created(task))).unwrap();
    ada.append(invited(task_id(1), BO)).unwrap();
}

#[test]
fn a_task_another_account_shared_starts_sandboxed_in_ask_whatever_its_owner_chose() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);

    let ingested = bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();

    let summary = bo.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(summary.task.access(), Access::new(AccessLevel::Sandboxed));
    assert_eq!(summary.task.approval_mode(), ApprovalMode::Ask);
    assert_eq!(summary.task.project(), None);
    let sharing = bo.reader().unwrap().sharing(task_id(1)).unwrap();
    assert_eq!(
        sharing.owner.as_ref().map(|owner| owner.email.as_str()),
        Some("ada@example.com")
    );
    assert_eq!(sharing.collaborators.len(), 1);
    assert_eq!(sharing.collaborators[0].account.account, account(BO));
    assert!(!sharing.collaborators[0].removed);
    assert_eq!(ingested.recorded.len(), 2);
}

#[test]
fn what_the_owner_sets_for_itself_never_applies_to_a_collaborator() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    ada.append_all([
        Event::Task(TaskEvent::AccessChanged {
            task: task_id(1),
            access: Access::new(AccessLevel::HomeAccess),
        }),
        Event::Task(TaskEvent::ApprovalModeChanged {
            task: task_id(1),
            approval_mode: ApprovalMode::Auto,
        }),
        Event::Task(TaskEvent::Moved {
            task: task_id(1),
            project: Some(project_id(1)),
        }),
        Event::Task(TaskEvent::Archived { task: task_id(1) }),
        Event::Task(TaskEvent::Deleted { task: task_id(1) }),
        message(task_id(1), "hello Bo"),
    ])
    .unwrap();

    let ingested = bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();

    let reader = bo.reader().unwrap();
    let summary = reader.task(task_id(1)).unwrap().unwrap();
    assert_eq!(summary.task.access(), Access::new(AccessLevel::Sandboxed));
    assert_eq!(summary.task.approval_mode(), ApprovalMode::Ask);
    assert_eq!(summary.task.project(), None);
    assert!(!summary.archived);
    // Only the Task's own events come through, to the history and to the
    // daemon alike.
    let kinds: Vec<_> = reader
        .history(task_id(1), None, 50)
        .unwrap()
        .entries
        .into_iter()
        .map(|entry| entry.event)
        .collect();
    assert_eq!(kinds.len(), 3, "{kinds:?}");
    assert!(
        ingested
            .recorded
            .iter()
            .all(|recorded| !matches!(recorded.event, Event::Task(TaskEvent::Deleted { .. })))
    );
}

#[test]
fn a_collaborator_sets_their_own_access_and_the_owner_keeps_theirs() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    bo.append(Event::Task(TaskEvent::AccessChanged {
        task: task_id(1),
        access: Access::new(AccessLevel::FolderAccess),
    }))
    .unwrap();
    bo.append(message(task_id(1), "from Bo")).unwrap();

    ada.ingest_shared(shared_from(&bo, BO, 0)).unwrap();

    let adas = ada.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(adas.task.access().level(), AccessLevel::FullAccess);
    let bos = bo.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(bos.task.access().level(), AccessLevel::FolderAccess);
    let history = ada.reader().unwrap().history(task_id(1), None, 50).unwrap();
    assert!(history.entries.iter().any(|entry| matches!(
        &entry.event,
        Event::Activity(TaskActivity::Message { text, .. }) if text == "from Bo"
    )));
}

#[test]
fn another_accounts_events_never_reach_beyond_the_task_it_shares() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    bo.append(Event::Task(TaskEvent::Created(task(2)))).unwrap();
    bo.append(Event::Project(ProjectEvent::Created(project(1, "Taxes"))))
        .unwrap();
    // Ada's Machine writes about Bo's own Task, and makes a Project.
    ada.append_all([
        Event::Task(TaskEvent::Renamed {
            task: task_id(2),
            title: name("Mine now"),
        }),
        Event::Project(ProjectEvent::Renamed {
            project: project_id(1),
            name: name("Hijacked"),
        }),
    ])
    .unwrap();
    let mut events = shared_from(&ada, ADA, 0);
    // The server passed the rename on for Task 1, which it is not about.
    events[0].event.task = Some(task_id(1));

    let ingested = bo.ingest_shared(events).unwrap();

    let reader = bo.reader().unwrap();
    assert_eq!(reader.task(task_id(2)).unwrap().unwrap().title, None);
    assert_eq!(
        reader
            .project(project_id(1))
            .unwrap()
            .unwrap()
            .name()
            .as_str(),
        "Taxes"
    );
    assert_eq!(ingested.recorded, []);
}

#[test]
fn a_rebuild_leaves_out_another_accounts_event_about_a_task_it_was_not_stored_under() {
    let (bo_dir, mut bo, _) = store_at(1_000);
    bo.append(Event::Task(TaskEvent::Created(task(1)))).unwrap();
    let (_ada_dir, mut ada, _) = store_at(1_000);
    ada.append(Event::Task(TaskEvent::Renamed {
        task: task_id(1),
        title: name("Hijacked"),
    }))
    .unwrap();
    let mut events = shared_from(&ada, ADA, 0);
    let readable = events[0].event.payload.clone();
    // This version couldn't read it when it came, so it was stored under
    // the Task the sender gave, which is another one.
    events[0].event.payload = r#"{"group":"quiz"}"#.to_owned();
    events[0].event.task = Some(task_id(2));
    bo.ingest_shared(events).unwrap();
    // A later version reads it.
    let connection = rusqlite::Connection::open(bo_dir.path().join("concierge.db")).unwrap();
    connection
        .execute("DROP TRIGGER events_are_never_updated", [])
        .unwrap();
    connection
        .execute(
            "UPDATE events SET payload = ?1 WHERE payload = '{\"group\":\"quiz\"}'",
            [readable],
        )
        .unwrap();

    bo.rebuild_projections().unwrap();

    let reader = bo.reader().unwrap();
    assert_eq!(reader.task(task_id(1)).unwrap().unwrap().title, None);
    // Nor does the history of the Task it was stored under show it.
    assert_eq!(
        reader.history(task_id(2), None, 100).unwrap().entries.len(),
        0
    );
}

#[test]
fn a_past_stamped_start_from_a_collaborator_cannot_take_over_ones_own_task() {
    let (_bo_dir, mut bo, _) = store_at(1_000);
    // Bo's own Task 1, stamped at 1 000 ms.
    bo.append(Event::Task(TaskEvent::Created(task(1)))).unwrap();
    let (_ada_dir, ada, _) = store_at(1_000);
    // Ada's Machine sends a start of Task 1 and an invitation of Carol, both
    // stamped before Bo's own start, so they arrive late and rebuild the Task.
    let at = |millis: i64| Hlc::from_packed(millis << 16).unwrap();
    let replicated = |sequence: u64, millis: i64, event: &Event| {
        SharedEvent::new(
            Replicated {
                id: EventId {
                    machine: ada.machine(),
                    sequence,
                },
                at: at(millis),
                task: Some(task_id(1)),
                payload: encode_event(event).unwrap(),
            },
            account(ADA),
            email(ADA),
        )
    };
    let events = vec![
        replicated(1, 500, &Event::Task(TaskEvent::Created(task(1)))),
        replicated(2, 600, &invited(task_id(1), 0xc0)),
    ];

    bo.ingest_shared(events).unwrap();

    let sharing = bo.reader().unwrap().sharing(task_id(1)).unwrap();
    assert_eq!(sharing.owner, None);
    assert_eq!(sharing.collaborators, []);
    assert_eq!(
        bo.reader().unwrap().task(task_id(1)).unwrap().unwrap().task,
        task(1)
    );
}

#[test]
fn only_the_account_that_started_a_task_invites_and_removes() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    // Bo's Machine invites someone, and removes Ada.
    bo.append_all([invited(task_id(1), 0xc0), removed(task_id(1), ADA)])
        .unwrap();

    ada.ingest_shared(shared_from(&bo, BO, 0)).unwrap();

    for store in [&ada, &bo] {
        let sharing = store.reader().unwrap().sharing(task_id(1)).unwrap();
        assert_eq!(sharing.collaborators.len(), 1);
        assert_eq!(sharing.collaborators[0].account.account, account(BO));
    }
}

fn attached(task: TaskId, path: &str) -> Event {
    Event::Task(TaskEvent::FolderAttached {
        task,
        folder: folder(path),
        mode: FolderMode::ReadAndWrite,
    })
}

fn detached(task: TaskId, path: &str) -> Event {
    Event::Task(TaskEvent::FolderDetached {
        task,
        folder: folder(path),
    })
}

#[test]
fn the_folders_of_a_shared_task_are_the_ones_its_owner_attached() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    ada.append(attached(task_id(1), "/home/ada/Taxes")).unwrap();

    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();

    let bos = bo.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(bos.task.own_folders(), [folder("/home/ada/Taxes")]);
}

#[test]
fn only_the_account_that_started_a_task_changes_its_folders() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    ada.append(attached(task_id(1), "/home/ada/Taxes")).unwrap();
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    // Bo's Machine attaches a Folder of its own and detaches Ada's.
    bo.append_all([
        attached(task_id(1), "/home/bo/Notes"),
        detached(task_id(1), "/home/ada/Taxes"),
    ])
    .unwrap();

    ada.ingest_shared(shared_from(&bo, BO, 0)).unwrap();

    for store in [&ada, &bo] {
        let summary = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();
        assert_eq!(summary.task.own_folders(), [folder("/home/ada/Taxes")]);
    }
}

#[test]
fn a_removed_collaborator_is_kept_and_marked_removed() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    ada.append(removed(task_id(1), BO)).unwrap();

    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();

    for store in [&ada, &bo] {
        let sharing = store.reader().unwrap().sharing(task_id(1)).unwrap();
        assert_eq!(sharing.collaborators.len(), 1);
        assert!(sharing.collaborators[0].removed);
    }
}

#[test]
fn a_task_another_account_shared_cannot_be_started_over_or_take_over_ones_own() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    // Bo's own Task 1, Sandboxed in Ask, then Ada's Machine says it started
    // a Task with that id.
    bo.append(Event::Task(TaskEvent::Created(task(1)))).unwrap();
    adas_shared_task(&mut ada);

    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();

    let reader = bo.reader().unwrap();
    assert_eq!(reader.task(task_id(1)).unwrap().unwrap().task, task(1));
    assert_eq!(reader.sharing(task_id(1)).unwrap().owner, None);
    // An invitation from an Account that didn't start the Task changes
    // nothing either.
    assert_eq!(reader.sharing(task_id(1)).unwrap().collaborators, []);
}

/// Ada's Task 1 on `harness`, shared with Bo.
fn adas_shared_task_on(ada: &mut Store, harness: Harness) {
    let mine = task(1);
    let task = Task::new(
        mine.id(),
        mine.session(),
        Access::new(AccessLevel::FolderAccess),
        ApprovalMode::Ask,
    )
    .with_harness(harness);
    ada.append(Event::Task(TaskEvent::Created(task))).unwrap();
    ada.append(invited(task_id(1), BO)).unwrap();
}

fn session_started(task: TaskId, session: u128) -> Event {
    Event::Task(TaskEvent::SessionStarted {
        task,
        session: SessionId::from_uuid(Uuid::from_u128(session)),
    })
}

#[test]
fn the_thread_a_codex_task_starts_reaches_the_collaborators_copy() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task_on(&mut ada, Harness::Codex);
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    ada.append(session_started(task_id(1), 0x900)).unwrap();

    bo.ingest_shared(shared_from(&ada, ADA, 2)).unwrap();

    let theirs = bo.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(
        theirs.task.session(),
        SessionId::from_uuid(Uuid::from_u128(0x900))
    );
    assert_eq!(theirs.task.harness(), Harness::Codex);
}

#[test]
fn a_collaborator_cannot_point_a_shared_task_at_a_thread_another_task_keeps() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task_on(&mut ada, Harness::Codex);
    bo.append(Event::Task(TaskEvent::Created(task(2)))).unwrap();
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    // Task 2's session is 0x202, which Ada's Machine now names for Task 1.
    ada.append(session_started(task_id(1), 0x202)).unwrap();

    bo.ingest_shared(shared_from(&ada, ADA, 2)).unwrap();

    let reader = bo.reader().unwrap();
    assert_eq!(
        reader.task(task_id(1)).unwrap().unwrap().task.session(),
        task(1).session()
    );
    assert_eq!(
        reader.task(task_id(2)).unwrap().unwrap().task.session(),
        task(2).session()
    );
}

#[test]
fn another_accounts_new_session_is_ignored_for_a_task_not_on_codex() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task_on(&mut ada, Harness::ClaudeCode);
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    ada.append(session_started(task_id(1), 0x900)).unwrap();

    bo.ingest_shared(shared_from(&ada, ADA, 2)).unwrap();

    let theirs = bo.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(theirs.task.session(), task(1).session());
}

#[test]
fn a_collaborators_allow_for_this_task_is_theirs() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    bo.append(Event::Activity(TaskActivity::PermissionAsked {
        task: task_id(1),
        call: None,
        tool: "Bash".to_owned(),
        reason: AskReason::PermanentDelete,
        trigger: Some("rm build".to_owned()),
        deleter: Some("rm".to_owned()),
        outcome: PermissionOutcome::AllowedForTask,
        subagent: None,
    }))
    .unwrap();

    ada.ingest_shared(shared_from(&bo, BO, 0)).unwrap();

    assert_eq!(
        ada.reader().unwrap().allowed_for_task(task_id(1)).unwrap(),
        std::collections::BTreeSet::new()
    );
    assert_eq!(
        bo.reader()
            .unwrap()
            .allowed_for_task(task_id(1))
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn shared_events_arrive_with_gaps_and_again_without_harm() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    let mut events = shared_from(&ada, ADA, 0);
    // The Task's later message is number 5: Ada's Machine wrote 3 and 4 in
    // another Task.
    let later = Replicated {
        id: EventId {
            machine: ada.machine(),
            sequence: 5,
        },
        at: Hlc::from_packed(1_000_000 << 16).unwrap(),
        task: Some(task_id(1)),
        payload: encode_event(&message(task_id(1), "later")).unwrap(),
    };
    events.push(SharedEvent::new(later, account(ADA), email(ADA)));

    let first = bo.ingest_shared(events.clone()).unwrap();
    let again = bo.ingest_shared(events).unwrap();

    assert_eq!(first.added, 3);
    assert_eq!(again.added, 0);
    let names: Vec<_> = bo
        .reader()
        .unwrap()
        .other_accounts_machines()
        .unwrap()
        .into_iter()
        .map(|(machine, account)| (machine, account.email.as_str().to_owned()))
        .collect();
    assert_eq!(names, [(ada.machine(), "ada@example.com".to_owned())]);
}

#[test]
fn rebuilding_folds_another_accounts_events_the_same_way() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    ada.append(Event::Task(TaskEvent::AccessChanged {
        task: task_id(1),
        access: Access::new(AccessLevel::HomeAccess),
    }))
    .unwrap();
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    let before = bo.reader().unwrap().task(task_id(1)).unwrap();

    bo.rebuild_projections().unwrap();

    assert_eq!(bo.reader().unwrap().task(task_id(1)).unwrap(), before);
    assert_eq!(
        bo.reader()
            .unwrap()
            .sharing(task_id(1))
            .unwrap()
            .collaborators
            .len(),
        1
    );
}

#[test]
fn a_deleted_task_remembers_whether_another_account_started_it() {
    let (_ada_dir, mut ada, _) = store_at(1_000);
    let (_bo_dir, mut bo, _) = store_at(1_000);
    adas_shared_task(&mut ada);
    bo.ingest_shared(shared_from(&ada, ADA, 0)).unwrap();
    bo.append(Event::Task(TaskEvent::Created(task(2)))).unwrap();

    for deleted in [1, 2] {
        bo.append(Event::Task(TaskEvent::Deleted {
            task: task_id(deleted),
        }))
        .unwrap();
    }

    let started_elsewhere = |store: &Store| {
        let mut flags: Vec<(TaskId, bool)> = store
            .reader()
            .unwrap()
            .deleted_tasks()
            .unwrap()
            .into_iter()
            .map(|gone| (gone.task.id(), gone.shared_with_this_account))
            .collect();
        flags.sort_by_key(|(task, _)| *task);
        flags
    };
    let expected = [(task_id(1), true), (task_id(2), false)];
    assert_eq!(started_elsewhere(&bo), expected);
    bo.rebuild_projections().unwrap();
    assert_eq!(started_elsewhere(&bo), expected);
}
