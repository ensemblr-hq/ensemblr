//! Read-only Folders in the projections (ADR 0093): a Project's and a
//! Task's marks follow the log, survive a rebuild, and records from before
//! Folders could be read only read as read and write.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use common::{folder, project, project_id, store, task, task_id};
use concierge_core::{Folder, FolderMode, Project, Task};
use concierge_event::{Event, ProjectEvent, TaskEvent};
use concierge_store::Store;

/// No Folders.
const NONE: [Folder; 0] = [];

fn project_of(store: &Store) -> Project {
    store
        .reader()
        .unwrap()
        .project(project_id(1))
        .unwrap()
        .unwrap()
}

fn task_of(store: &Store) -> Task {
    store
        .reader()
        .unwrap()
        .task(task_id(1))
        .unwrap()
        .unwrap()
        .task
}

#[test]
fn a_projects_read_only_folders_follow_the_log_and_survive_a_rebuild() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(
                project(1, "Photos").with_folder(folder("/home/me/library")),
            )),
            Event::Project(ProjectEvent::FolderAttached {
                project: project_id(1),
                folder: folder("/home/me/reference"),
                mode: FolderMode::ReadOnly,
            }),
            Event::Project(ProjectEvent::FolderModeChanged {
                project: project_id(1),
                folder: folder("/home/me/library"),
                mode: FolderMode::ReadOnly,
            }),
            Event::Project(ProjectEvent::FolderModeChanged {
                project: project_id(1),
                folder: folder("/home/me/reference"),
                mode: FolderMode::ReadAndWrite,
            }),
        ])
        .unwrap();
    let before = project_of(&store);

    store.rebuild_projections().unwrap();

    let after = project_of(&store);
    assert_eq!(after.read_only_folders(), [folder("/home/me/library")]);
    assert_eq!(
        after.folder_mode(&folder("/home/me/reference")),
        FolderMode::ReadAndWrite
    );
    assert_eq!(after, before);
}

#[test]
fn detaching_a_project_folder_forgets_that_it_was_read_only() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Photos"))),
            Event::Project(ProjectEvent::FolderAttached {
                project: project_id(1),
                folder: folder("/home/me/library"),
                mode: FolderMode::ReadOnly,
            }),
            Event::Project(ProjectEvent::FolderDetached {
                project: project_id(1),
                folder: folder("/home/me/library"),
            }),
            Event::Project(ProjectEvent::FolderAttached {
                project: project_id(1),
                folder: folder("/home/me/library"),
                mode: FolderMode::ReadAndWrite,
            }),
        ])
        .unwrap();

    assert_eq!(
        project_of(&store).folder_mode(&folder("/home/me/library")),
        FolderMode::ReadAndWrite
    );
}

#[test]
fn a_tasks_marks_follow_the_log_and_survive_a_rebuild() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(
                project(1, "Photos").with_folder(folder("/home/me/library")),
            )),
            Event::Task(TaskEvent::Created(task(1).in_project(project_id(1)))),
            Event::Task(TaskEvent::FolderAttached {
                task: task_id(1),
                folder: folder("/home/me/notes"),
                mode: FolderMode::ReadOnly,
            }),
            Event::Task(TaskEvent::FolderModeChanged {
                task: task_id(1),
                folder: folder("/home/me/library"),
                mode: FolderMode::ReadOnly,
            }),
        ])
        .unwrap();
    let before = task_of(&store);

    store.rebuild_projections().unwrap();

    let after = task_of(&store);
    assert_eq!(
        after.read_only_marks(),
        [folder("/home/me/notes"), folder("/home/me/library")]
    );
    assert_eq!(after, before);
}

#[test]
fn detaching_a_tasks_folder_keeps_it_read_only_when_it_comes_back() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::FolderAttached {
                task: task_id(1),
                folder: folder("/home/me/notes"),
                mode: FolderMode::ReadOnly,
            }),
            Event::Task(TaskEvent::FolderDetached {
                task: task_id(1),
                folder: folder("/home/me/notes"),
            }),
        ])
        .unwrap();

    let task = task_of(&store);

    assert_eq!(task.own_folders(), NONE);
    assert_eq!(
        task.own_folder_mode(&folder("/home/me/notes")),
        FolderMode::ReadOnly
    );
}

#[test]
fn folders_attached_before_folders_could_be_read_only_read_and_write() {
    let (directory, mut store, clock) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Photos"))),
            Event::Task(TaskEvent::Created(task(1).in_project(project_id(1)))),
        ])
        .unwrap();
    let machine = store.machine();
    drop(store);
    let connection = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();
    for (sequence, task, payload) in [
        (
            3,
            None,
            r#"{"group":"project","kind":"folder_attached","project":"00000000-0000-0000-0000-000000000101","folder":"/home/me/library"}"#,
        ),
        (
            4,
            Some(task_id(1).uuid().into_bytes()),
            r#"{"group":"task","kind":"folder_attached","task":"00000000-0000-0000-0000-000000000001","folder":"/home/me/notes"}"#,
        ),
    ] {
        connection
            .execute(
                "INSERT INTO events (machine, sequence, hlc, task, payload) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![
                    machine.uuid().into_bytes(),
                    sequence,
                    (i64::MAX >> 1) + sequence,
                    task,
                    payload
                ],
            )
            .unwrap();
    }
    drop(connection);

    let mut reopened =
        Store::open_with_clock(directory.path().join("concierge.db"), clock).unwrap();
    reopened.rebuild_projections().unwrap();
    let project = project_of(&reopened);
    let task = task_of(&reopened);

    assert_eq!(project.folders(), [folder("/home/me/library")]);
    assert_eq!(project.read_only_folders(), NONE);
    assert_eq!(task.own_folders(), [folder("/home/me/notes")]);
    assert_eq!(task.read_only_marks(), NONE);
}
