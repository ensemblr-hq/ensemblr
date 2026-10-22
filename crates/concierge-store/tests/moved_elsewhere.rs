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

use common::{project, store, store_at, task_id};
use concierge_core::{AccountChoice, AccountId, MachineId, Skill, SkillName};
use concierge_event::{
    Author, Event, ProjectEvent, Replicated, SkillEvent, TaskActivity, TaskEvent, is_tombstone,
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
fn a_move_made_elsewhere_lives_where_its_copy_came_through_and_takes_the_writes() {
    let (_mover_directory, mover, _directory, mut store) = a_task_moved_elsewhere();

    // The copy arrives through Account 2 while Account 1's server still
    // holds the originals.
    deliver_via(&mover, &mut store, account(2));

    let task = Thing::Task(task_id(1));
    assert_eq!(store.home(&task).unwrap(), Some(in_account(2)));
    let written = store.append(said(1, "Book the flights")).unwrap();
    assert_eq!(written.id.machine, stream(&store, in_account(2)));
    assert_eq!(
        live(&store, stream(&store, in_account(1))),
        Vec::<String>::new(),
        "nothing reaches the Account the Task left"
    );

    // Whatever order a rebuild meets the two starts in, the copy wins.
    store.rebuild_projections().unwrap();
    assert_eq!(store.home(&task).unwrap(), Some(in_account(2)));

    // Account 1's server removes its originals; the copy stays.
    assert!(store.remove_task_from(task_id(1), account(1)).unwrap());
    assert_eq!(store.home(&task).unwrap(), Some(in_account(2)));
    assert_eq!(messages(&store, 1), ["Book the flights", "Plan the trip"]);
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
