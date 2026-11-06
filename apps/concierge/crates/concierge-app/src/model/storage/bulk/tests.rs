use std::path::PathBuf;

use concierge_client::{StorageItem, StorageItemKind, TaskStorage};
use concierge_core::{OutputChange, TaskId};

use super::{BulkDeletion, deleted_line, failed_line, selectable, selection_line};

fn id(n: u8) -> TaskId {
    format!("0190f0e2-6c1e-7b1a-9f00-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn item(path: &str, kind: StorageItemKind, size: u64, cleanup: bool) -> StorageItem {
    StorageItem {
        path: PathBuf::from(path),
        kind,
        exists: true,
        directory: false,
        size,
        removable: true,
        cleanup,
    }
}

fn scratch(n: u8, size: u64, deleted: bool) -> StorageItem {
    item(
        &format!("/s/{n}"),
        StorageItemKind::Scratch { attachments: 0 },
        size,
        deleted,
    )
}

fn session(n: u8, size: u64, deleted: bool) -> StorageItem {
    item(
        &format!("/c/{n}.jsonl"),
        StorageItemKind::ClaudeCode,
        size,
        deleted,
    )
}

/// A file Task `n` made in the home directory, which never goes with it.
fn notes(n: u8) -> StorageItem {
    let kind = StorageItemKind::Output {
        change: OutputChange::Created,
        in_scratch: false,
    };
    item(&format!("/home/ada/{n}.md"), kind, 9_000, false)
}

fn task(n: u8, deleted: bool, items: Vec<StorageItem>) -> TaskStorage {
    TaskStorage {
        id: id(n),
        title: Some(format!("Task {n}")),
        project: None,
        project_name: None,
        created: 0,
        last_activity: 0,
        deleted: deleted.then_some(1),
        size: 0,
        items,
        removable_from_server: false,
    }
}

fn live(n: u8) -> TaskStorage {
    task(
        n,
        false,
        vec![scratch(n, 2_000, false), notes(n), session(n, 1_000, false)],
    )
}

fn deleted(n: u8) -> TaskStorage {
    task(
        n,
        true,
        vec![scratch(n, 4_000, true), notes(n), session(n, 1_000, true)],
    )
}

#[test]
fn a_live_task_can_always_be_picked_and_a_deleted_one_while_its_scratch_or_session_is_left() {
    let gone = StorageItem {
        exists: false,
        ..scratch(3, 0, true)
    };

    assert!(selectable(&task(1, false, Vec::new())));
    assert!(selectable(&deleted(2)));
    assert!(!selectable(&task(3, true, vec![notes(3), gone])));
}

#[test]
fn live_tasks_are_deleted_and_deleted_ones_give_up_only_their_scratch_and_session() {
    let (first, second) = (live(1), deleted(2));
    let bulk = BulkDeletion::of(&[&first, &second]);

    assert_eq!(bulk.live, [id(1)]);
    assert_eq!(
        bulk.leftovers,
        [PathBuf::from("/s/2"), PathBuf::from("/c/2.jsonl")]
    );
    let sizes: Vec<u64> = bulk.tasks.iter().map(|goes| goes.size).collect();
    assert_eq!(sizes, [3_000, 5_000]);
    assert_eq!(bulk.summary(), "2 Tasks, 8.0 KB");
}

#[test]
fn a_task_that_cant_be_picked_is_left_out() {
    let left = task(3, true, vec![notes(3)]);
    let bulk = BulkDeletion::of(&[&left]);

    assert!(bulk.is_empty());
    assert_eq!(bulk.leftovers, Vec::<PathBuf>::new());
}

#[test]
fn one_live_task_is_asked_about_by_its_title() {
    let only = live(1);
    let (title, description) = BulkDeletion::of(&[&only]).question();

    assert_eq!(title, "Delete “Task 1”?");
    assert_eq!(
        description,
        "Its conversation goes, and its Scratch and session files (3.0 KB) move to the \
         trash. Files it made in your Folders or home directory stay."
    );
}

#[test]
fn several_tasks_are_counted_and_the_deleted_ones_said_to_have_only_files_left() {
    let (first, second, third) = (live(1), deleted(2), live(3));
    let (title, description) = BulkDeletion::of(&[&first, &second, &third]).question();

    assert_eq!(title, "Delete 3 Tasks?");
    assert_eq!(
        description,
        "Their conversations go, and their Scratch and session files (11 KB) move to the \
         trash. 1 of them was deleted already and has only its files left. Files they made \
         in your Folders or home directory stay."
    );
}

#[test]
fn deleted_tasks_alone_lose_only_their_files() {
    let (first, second) = (deleted(1), deleted(2));
    let (_, description) = BulkDeletion::of(&[&first, &second]).question();

    assert_eq!(
        description,
        "They were deleted already. Their Scratch and session files (10 KB) move to the \
         trash. Files they made in your Folders or home directory stay."
    );
}

#[test]
fn the_selection_row_offers_all_until_something_is_picked() {
    let first = live(1);

    assert_eq!(selection_line(&BulkDeletion::default(), 4), "Select all");
    assert_eq!(
        selection_line(&BulkDeletion::of(&[&first]), 4),
        "1 of 4 selected · 3.0 KB"
    );
}

#[test]
fn the_outcome_counts_the_tasks_deleted_and_those_that_werent() {
    assert_eq!(deleted_line(0), None);
    assert_eq!(deleted_line(1).as_deref(), Some("Deleted 1 Task."));
    assert_eq!(deleted_line(3).as_deref(), Some("Deleted 3 Tasks."));
    assert_eq!(
        failed_line(1, 1, "unknown Task"),
        "Couldn't delete the Task. (unknown Task)"
    );
    assert_eq!(
        failed_line(2, 5, "unknown Task"),
        "Couldn't delete 2 of 5 Tasks. (unknown Task)"
    );
}
