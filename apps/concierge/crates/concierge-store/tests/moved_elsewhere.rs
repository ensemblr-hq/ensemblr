//! A thing another Machine moved between Accounts, as a Machine signed in
//! to both sees it, events that still come through the first Account after
//! a move, and what signing out would lose (ADR 0097).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{project, project_id, store, store_at, task_id};
use concierge_core::{AccountChoice, AccountId, EmailAddress, MachineId, Skill, SkillName};
use concierge_event::{
    Author, Event, ProjectEvent, Replicated, SkillEvent, TaskActivity, TaskEvent, is_tombstone,
};
use concierge_store::{SealedKey, Store, StoreError, Thing};
use uuid::Uuid;

const HERE: AccountChoice = AccountChoice::ThisMachineOnly;

fn account(n: u128) -> AccountId {
    AccountId::from_uuid(Uuid::from_u128(0xa00 + n))
}

fn in_account(n: u128) -> AccountChoice {
    AccountChoice::Account(account(n))
}

fn said(task: u128, text: &str) -> Event {
    Event::Activity(TaskActivity::Message {
        task: task_id(task),
        author: Author::User,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        subagent: None,
    })
}

fn created(task: u128) -> Event {
    Event::Task(TaskEvent::Created(common::task(task)))
}

fn skill_saved(name: &str) -> Event {
    Event::Skill(SkillEvent::Saved(
        Skill::parse(format!(
            "---\nname: {name}\ndescription: Does {name}\n---\nBody\n"
        ))
        .unwrap(),
    ))
}

fn stream(store: &Store, account: AccountChoice) -> MachineId {
    store.stream_for(account).unwrap()
}

fn events_of(store: &Store, stream: MachineId) -> Vec<Replicated> {
    store
        .stream_events_after(stream, 0, usize::MAX, usize::MAX)
        .unwrap()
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
fn deliver_via(from: &Store, to: &mut Store, account: AccountId) {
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
    let ingested = to.ingest_via(account, events).unwrap();
    assert_eq!(ingested.refused, 0);
}

/// The texts of `task`'s messages, the newest first.
fn messages(store: &Store, task: u128) -> Vec<String> {
    store
        .reader()
        .unwrap()
        .history(task_id(task), None, 100)
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|recorded| match recorded.event {
            Event::Activity(TaskActivity::Message { text, .. }) => Some(text),
            _ => None,
        })
        .collect()
}

/// Two Machines signed in to Accounts 1 and 2. The first starts Task 1 in
/// Account 1, the second gets it, then the first moves it to Account 2.
fn a_task_moved_elsewhere() -> (tempfile::TempDir, Store, tempfile::TempDir, Store) {
    let (mover_directory, mut mover, _) = store_at(1_700_000_500_000);
    let (directory, mut store, _) = store();
    for one in [&mut mover, &mut store] {
        one.add_stream(account(1)).unwrap();
        one.add_stream(account(2)).unwrap();
    }
    mover.append_in(in_account(1), [created(1)], &[]).unwrap();
    mover.append(said(1, "Plan the trip")).unwrap();
    deliver_via(&mover, &mut store, account(1));
    assert_eq!(
        store.home(&Thing::Task(task_id(1))).unwrap(),
        Some(in_account(1))
    );
    mover
        .move_to(&Thing::Task(task_id(1)), in_account(2))
        .unwrap();
    (mover_directory, mover, directory, store)
}

#[test]
fn a_move_made_elsewhere_keeps_what_this_machine_wrote_before_the_first_account_removed_it() {
    let (_mover_directory, mover, _directory, mut store) = a_task_moved_elsewhere();

    // The copy arrives through Account 2 while Account 1's server still
    // holds the originals. Nothing tells the two apart, so the Task stays
    // where it came first, and this Machine goes on writing there.
    deliver_via(&mover, &mut store, account(2));
    let task = Thing::Task(task_id(1));
    assert_eq!(store.home(&task).unwrap(), Some(in_account(1)));
    assert!(
        store
            .reader()
            .unwrap()
            .held_beyond(&task, account(1))
            .unwrap()
    );
    let written = store.append(said(1, "Book the flights")).unwrap();
    assert_eq!(written.id.machine, stream(&store, in_account(1)));
    store.rebuild_projections().unwrap();
    assert_eq!(store.home(&task).unwrap(), Some(in_account(1)));

    // Account 1's server removes its originals: what this Machine wrote
    // there goes to Account 2 first, once, and the Task lives on there.
    assert!(store.remove_task_from(task_id(1), account(1)).unwrap());
    assert_eq!(store.home(&task).unwrap(), Some(in_account(2)));
    assert_eq!(messages(&store, 1), ["Book the flights", "Plan the trip"]);
    let carried = live(&store, stream(&store, in_account(2)));
    assert_eq!(carried.len(), 1, "only what the copy lacked: {carried:?}");
    assert_eq!(
        live(&store, stream(&store, in_account(1))),
        Vec::<String>::new()
    );
    assert!(
        !store
            .reader()
            .unwrap()
            .held_beyond(&task, account(2))
            .unwrap()
    );
}

#[test]
fn originals_that_arrive_after_the_copy_dont_take_the_thing_back() {
    let (_mover_directory, mover, _directory, store) = a_task_moved_elsewhere();
    let (_late_directory, mut late, _) = store_at(1_700_000_900_000);
    late.add_stream(account(2)).unwrap();
    late.add_stream(account(1)).unwrap();

    // This Machine hears of the copy first, and of Account 1's originals
    // only later.
    deliver_via(&mover, &mut late, account(2));
    // Account 1's server still holds the mover's originals, as `store` does.
    let originals = store
        .stream_events_after(
            mover.stream_for(in_account(1)).unwrap(),
            0,
            usize::MAX,
            usize::MAX,
        )
        .unwrap();
    assert!(originals.iter().all(|event| !is_tombstone(&event.payload)));
    let ingested = late.ingest_via(account(1), originals).unwrap();
    assert_eq!(ingested.refused, 0);
    let task = Thing::Task(task_id(1));
    assert_eq!(late.home(&task).unwrap(), Some(in_account(2)));
    let written = late.append(said(1, "Book the flights")).unwrap();
    assert_eq!(written.id.machine, stream(&late, in_account(2)));
    late.rebuild_projections().unwrap();
    assert_eq!(late.home(&task).unwrap(), Some(in_account(2)));
}

#[test]
fn an_event_written_through_the_first_account_after_a_move_follows_the_thing() {
    let (_mover_directory, mut mover, _) = store_at(1_700_000_500_000);
    let (_desk_directory, mut desk, _) = store_at(1_700_000_900_000);
    mover.add_stream(account(1)).unwrap();
    mover.add_stream(account(2)).unwrap();
    desk.add_stream(account(1)).unwrap();
    mover.append_in(in_account(1), [created(1)], &[]).unwrap();
    mover.append(said(1, "Plan the trip")).unwrap();
    deliver_via(&mover, &mut desk, account(1));
    mover
        .move_to(&Thing::Task(task_id(1)), in_account(2))
        .unwrap();

    // A Machine in Account 1 only writes before the server's removal.
    desk.append(said(1, "Pack the bags")).unwrap();
    deliver_via(&desk, &mut mover, account(1));

    let copied = live(&mover, stream(&mover, in_account(2)));
    assert!(
        copied
            .iter()
            .any(|payload| payload.contains("Pack the bags")),
        "{copied:?}"
    );
    assert_eq!(messages(&mover, 1), ["Pack the bags", "Plan the trip"]);

    // The removal from Account 1 leaves it in the copy.
    assert!(mover.remove_task_from(task_id(1), account(1)).unwrap());
    assert_eq!(messages(&mover, 1), ["Pack the bags", "Plan the trip"]);
}

#[test]
fn a_skill_moves_without_another_accounts_skill_of_the_same_name() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.add_stream(account(2)).unwrap();
    store
        .append_in(in_account(1), [skill_saved("tidy")], &[])
        .unwrap();
    store
        .append_in(in_account(2), [skill_saved("tidy")], &[])
        .unwrap();
    let tidy = Thing::Skill(SkillName::new("tidy").unwrap());
    assert_eq!(store.home(&tidy).unwrap(), Some(in_account(2)));

    store.move_to(&tidy, HERE).unwrap();

    assert_eq!(live(&store, stream(&store, in_account(1))).len(), 1);
    assert_eq!(
        live(&store, stream(&store, in_account(2))),
        Vec::<String>::new()
    );
    assert_eq!(live(&store, store.machine()).len(), 1);
}

#[test]
fn signing_out_would_lose_what_the_accounts_server_does_not_hold() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store
        .append_in(
            in_account(1),
            [Event::Project(ProjectEvent::Created(project(1, "Taxes")))],
            &[],
        )
        .unwrap();
    store.append_in(HERE, [created(2)], &[]).unwrap();

    let reader = store.reader().unwrap();
    assert_eq!(reader.unsent(account(1), 0).unwrap(), 1);
    assert_eq!(reader.unsent(account(1), 1).unwrap(), 0);
    assert_eq!(reader.unsent(account(9), 0).unwrap(), 0);
}

#[test]
fn a_store_that_had_account_streams_never_hands_this_machine_only_to_one() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    store.append_in(HERE, [created(2)], &[]).unwrap();
    let local = store.machine();

    let refused = store.adopt_stream(local, account(2));

    assert!(matches!(refused, Err(StoreError::Unwritable { .. })));
    assert_eq!(store.machine(), local);
    assert_eq!(store.stream_for(in_account(2)), None);
}

#[test]
fn a_left_over_stream_retires_so_the_account_can_be_signed_in_to_again() {
    let (_directory, mut store, _) = store();
    store.add_stream(account(1)).unwrap();
    let taxes = project(1, "Taxes");
    store
        .append_in(
            in_account(1),
            [Event::Project(ProjectEvent::Created(taxes.clone()))],
            &[],
        )
        .unwrap();
    let old = stream(&store, in_account(1));
    let on_the_server = events_of(&store, old);
    assert!(store.add_stream(account(1)).is_err());

    store.retire_stream(old).unwrap();
    let new = store.add_stream(account(1)).unwrap();

    assert_ne!(new, old);
    let thing = Thing::Project(taxes.id());
    assert_eq!(store.home(&thing).unwrap(), Some(in_account(1)));
    let renamed = store
        .append(Event::Project(ProjectEvent::Renamed {
            project: taxes.id(),
            name: common::name("Receipts"),
        }))
        .unwrap();
    assert_eq!(renamed.id.machine, new);
    // The old stream's events come back from the server as any Machine's.
    let back = store.ingest_via(account(1), on_the_server).unwrap();
    assert_eq!((back.added, back.refused), (0, 0));
    // Only an Account's live stream retires.
    assert!(store.retire_stream(old).is_err());
    assert!(store.retire_stream(store.machine()).is_err());
}

#[test]
fn a_new_stream_takes_over_what_a_left_over_one_never_sent() {
    let (_directory, mut store, _) = store();
    let old = store.add_stream(account(1)).unwrap();
    for n in 1..=3 {
        store
            .append_in(
                in_account(1),
                [Event::Project(ProjectEvent::Created(project(n, "Taxes")))],
                &[],
            )
            .unwrap();
    }
    let new = MachineId::from_uuid(Uuid::from_u128(0x77));

    // The server holds the first of the three.
    let taken = store.take_over_stream(old, new, account(1), 1).unwrap();

    assert_eq!(taken.carried, 2);
    assert_eq!(taken.tasks, []);
    assert_eq!(store.stream_for(in_account(1)), Some(new));
    assert_eq!(live(&store, new).len(), 2);
    assert_eq!(live(&store, old).len(), 1);
    let reader = store.reader().unwrap();
    for n in 1..=3 {
        let thing = Thing::Project(project_id(n));
        assert_eq!(reader.home(&thing).unwrap(), Some(in_account(1)), "{n}");
        assert!(reader.project(project_id(n)).unwrap().is_some());
    }
    assert_eq!(reader.projects().unwrap().len(), 3);
    // The old stream counts as one of the Account's Machines now.
    assert!(store.holds_for(account(1)).unwrap().contains(&(old, 3)));
    // Only the Account's live stream is taken over, by an id never seen.
    assert!(
        store
            .take_over_stream(
                old,
                MachineId::from_uuid(Uuid::from_u128(0x78)),
                account(1),
                0
            )
            .is_err()
    );
    assert!(store.take_over_stream(new, old, account(1), 0).is_err());
}

#[test]
fn a_takeover_resets_the_mark_of_what_the_server_held_with_it_or_not_at_all() {
    let (_directory, mut store, _) = store();
    let old = store.add_stream(account(1)).unwrap();
    for n in 1..=2 {
        store
            .append_in(
                in_account(1),
                [Event::Project(ProjectEvent::Created(project(n, "Taxes")))],
                &[],
            )
            .unwrap();
    }
    store.append_with_meta([], &[("held", "100")]).unwrap();
    let reset = [("held".to_owned(), String::new())];
    let new = MachineId::from_uuid(Uuid::from_u128(0x77));

    // A note the store refuses undoes the takeover, and the mark stays.
    let refused = [reset[0].clone(), ("machine".to_owned(), "x".to_owned())];
    assert!(
        store
            .take_over_stream_noting(old, new, account(1), 0, &refused)
            .is_err()
    );
    assert_eq!(store.stream_for(in_account(1)), Some(old));
    assert_eq!(store.meta("held").unwrap().as_deref(), Some("100"));
    store
        .take_over_stream_noting(old, new, account(1), 0, &reset)
        .unwrap();

    let reader = store.reader().unwrap();
    let (held, unsent) = reader
        .snapshot(|reader| Ok((reader.meta("held")?, reader.unsent(account(1), 0)?)))
        .unwrap();
    assert_eq!((held, unsent), (None, 2));
}

#[test]
fn a_snapshot_sees_no_commit_made_while_it_reads() {
    let (_directory, mut store, _) = store();
    store.append_with_meta([], &[("held", "1")]).unwrap();
    let reader = store.reader().unwrap();

    let (first, second) = reader
        .snapshot(|reader| {
            let first = reader.meta("held")?;
            store.append_with_meta([], &[("held", "2")]).unwrap();
            Ok((first, reader.meta("held")?))
        })
        .unwrap();

    assert_eq!(
        (first.as_deref(), second.as_deref()),
        (Some("1"), Some("1"))
    );
    assert_eq!(reader.meta("held").unwrap().as_deref(), Some("2"));
}

#[test]
fn a_new_stream_takes_over_what_each_unsent_event_was_sealed_and_marked_with() {
    let (directory, mut store, _) = store();
    let old = store.add_stream(account(1)).unwrap();
    // The first message moves the Task from This Machine only into the
    // Account's stream, marking the copies as moved in.
    store
        .append_in(
            in_account(1),
            [
                Event::Task(TaskEvent::Created(common::task(1))),
                said(1, "hi"),
            ],
            &[],
        )
        .unwrap();
    let sealed = [SealedKey {
        account: account(2),
        epoch: 0,
        key: "c2VhbGVk".to_owned(),
    }];
    store
        .append_sealed(
            Event::Task(TaskEvent::CollaboratorInvited {
                task: task_id(1),
                account: account(2),
                email: EmailAddress::parse("bo@example.com").unwrap(),
                public_key: Some("cGs=".to_owned()),
            }),
            &sealed,
        )
        .unwrap();
    // The removal is sealed under the epoch it ends, which Bo still holds.
    store
        .append(Event::Task(TaskEvent::CollaboratorRemoved {
            task: task_id(1),
            account: account(2),
            email: EmailAddress::parse("bo@example.com").unwrap(),
            epoch: None,
        }))
        .unwrap();
    // The Task's creation, its Account pick and its message were written
    // before keys were noted, as by a build before migration 17: no seal,
    // though the Task is at epoch 1. The trigger comes back before the
    // takeover, which must not update a row either.
    let raw = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();
    let trigger: String = raw
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'events_are_never_updated'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    raw.execute_batch("DROP TRIGGER events_are_never_updated")
        .unwrap();
    let legacy = raw
        .execute(
            "UPDATE events SET seal = NULL
             WHERE machine = ?1 AND payload NOT LIKE '%collaborator%'",
            [old.uuid().into_bytes()],
        )
        .unwrap();
    assert_eq!(legacy, 3);
    raw.execute_batch(&trigger).unwrap();
    let beside = |store: &Store, stream| {
        store
            .reader()
            .unwrap()
            .outgoing_after(stream, 0, usize::MAX, usize::MAX)
            .unwrap()
            .into_iter()
            .map(|sent| (sent.event.payload, sent.seal, sent.sealed, sent.moved_in))
            .collect::<Vec<_>>()
    };
    let before = beside(&store, old);
    assert!(before.iter().any(|(.., moved_in)| *moved_in), "{before:?}");
    assert!(
        before.iter().any(|(_, _, keys, _)| *keys == sealed),
        "{before:?}"
    );
    let (removal, ..) = before.last().unwrap();
    assert!(removal.contains("collaborator_removed"), "{before:?}");
    assert_eq!(before.last().unwrap().1.as_deref(), Some("task:0"));
    assert!(
        before.iter().any(|(_, seal, ..)| seal.is_none()),
        "{before:?}"
    );
    let new = MachineId::from_uuid(Uuid::from_u128(0x77));

    store.take_over_stream(old, new, account(1), 0).unwrap();

    assert_eq!(beside(&store, new), before);
}

#[test]
fn a_removal_the_thing_came_back_from_takes_only_the_events_before_it_came_back() {
    // The other Machine is signed in to Accounts 1 and 2, ours to 1 alone.
    let (_mover_directory, mut mover, _) = store_at(1_700_000_500_000);
    let (_directory, mut store, _) = store();
    mover.add_stream(account(1)).unwrap();
    mover.add_stream(account(2)).unwrap();
    store.add_stream(account(1)).unwrap();
    mover
        .append_in(
            in_account(1),
            [Event::Project(ProjectEvent::Created(project(1, "Nix")))],
            &[],
        )
        .unwrap();
    mover
        .append_in(
            in_account(1),
            [Event::Task(TaskEvent::Created(
                common::task(1).in_project(project_id(1)),
            ))],
            &[],
        )
        .unwrap();
    mover.append(said(1, "Before")).unwrap();
    deliver_via(&mover, &mut store, account(1));
    assert_eq!(messages(&store, 1), ["Before"]);

    // It moves the Project out of Account 1 and back, which Account 1's
    // server removed it for meanwhile, up to here of each Machine's events.
    mover
        .move_to(&Thing::Project(project_id(1)), in_account(2))
        .unwrap();
    let through = [(
        stream(&mover, in_account(1)),
        mover.last_sequence(stream(&mover, in_account(1))),
    )];
    mover
        .move_to(&Thing::Project(project_id(1)), in_account(1))
        .unwrap();
    mover.append(said(1, "After")).unwrap();
    deliver_via(&mover, &mut store, account(1));

    let no_skill = |_: &str| Uuid::nil();
    store
        .remove_scope_from_through(project_id(1).uuid(), account(1), &no_skill, &through)
        .unwrap();
    let still = store
        .remove_task_from_through(task_id(1), account(1), &through)
        .unwrap();

    assert!(still);
    assert_eq!(messages(&store, 1), ["After", "Before"], "once each");
    let reader = store.reader().unwrap();
    assert_eq!(reader.projects().unwrap().len(), 1);
    assert_eq!(
        reader.home(&Thing::Project(project_id(1))).unwrap(),
        Some(in_account(1))
    );
    assert_eq!(
        reader.home(&Thing::Task(task_id(1))).unwrap(),
        Some(in_account(1))
    );
}
