//! What the log says about Folders, files and Outputs on each Machine
//! (ADR 0074, 0075, 0076).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

use std::path::PathBuf;

use crate::common::drop_schemas_10_to_12;
use crate::common::{deliver, folder, project, project_id, store_at, task, task_id};
use concierge_core::{FolderMode, MachineId, Output, OutputChange, SessionId};
use concierge_event::{
    BlobHash, BlobRef, BlobSeal, Event, EventId, FileContent, FilesEvent, Hlc, ProjectEvent,
    ProjectFile, ProjectFileRoot, Replicated, ScratchFile, TaskActivity, TaskEvent,
};
use concierge_store::{FolderPlace, RecordedOutput};
use uuid::Uuid;

fn blob(content: &str) -> BlobRef {
    BlobRef {
        hash: BlobHash::of(content.as_bytes()),
        size: u64::try_from(content.len()).unwrap(),
        seal: Some(BlobSeal {
            name: BlobHash::of(format!("sealed {content}").as_bytes()),
            key: [u8::try_from(content.len()).unwrap(); 32],
        }),
    }
}

fn scratch(n: u128, files: &[(&str, FileContent)]) -> Event {
    Event::Files(FilesEvent::ScratchStored {
        task: task_id(n),
        files: files
            .iter()
            .map(|(path, content)| ScratchFile {
                path: PathBuf::from(path),
                content: *content,
            })
            .collect(),
    })
}

fn session_part(n: u128, session: u128, part: u32, content: &str) -> Event {
    Event::Files(FilesEvent::SessionStored {
        task: task_id(n),
        session: SessionId::from_uuid(Uuid::from_u128(session)),
        part,
        blob: blob(content),
    })
}

fn project_file(root: ProjectFileRoot, path: &str, content: FileContent) -> Event {
    Event::Files(FilesEvent::ProjectFileStored {
        project: project_id(1),
        file: ProjectFile {
            root,
            path: PathBuf::from(path),
        },
        content,
        base: None,
    })
}

fn place(attached: &str, attached_on: MachineId, path: Option<&str>) -> FolderPlace {
    FolderPlace {
        folder: folder(attached),
        attached_on,
        path: path.map(folder),
    }
}

fn mapped(path: Option<&str>) -> Event {
    Event::Project(ProjectEvent::FolderMapped {
        project: project_id(1),
        folder: folder("/home/ann/docs"),
        path: path.map(folder),
    })
}

#[test]
fn a_folder_is_at_its_own_path_on_the_machine_that_attached_it() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append(Event::Project(ProjectEvent::Created(
        project(1, "Taxes").with_folder(folder("/home/ann/docs")),
    )))
    .unwrap();
    deliver(&a, &mut b);

    let reader = b.reader().unwrap();

    assert_eq!(
        reader
            .project_folder_places(project_id(1), a.machine())
            .unwrap(),
        [place("/home/ann/docs", a.machine(), Some("/home/ann/docs"))]
    );
    assert_eq!(
        reader
            .project_folder_places(project_id(1), b.machine())
            .unwrap(),
        [place("/home/ann/docs", a.machine(), None)]
    );
}

#[test]
fn a_machine_maps_a_folder_to_its_own_path() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append(Event::Project(ProjectEvent::Created(
        project(1, "Taxes").with_folder(folder("/home/ann/docs")),
    )))
    .unwrap();
    deliver(&a, &mut b);
    b.append(mapped(Some("/Users/bo/Documents"))).unwrap();
    deliver(&b, &mut a);

    for store in [&a, &b] {
        let reader = store.reader().unwrap();
        assert_eq!(
            reader
                .project_folder_places(project_id(1), b.machine())
                .unwrap(),
            [place(
                "/home/ann/docs",
                a.machine(),
                Some("/Users/bo/Documents")
            )]
        );
        assert_eq!(
            reader
                .project_folder_places(project_id(1), a.machine())
                .unwrap(),
            [place("/home/ann/docs", a.machine(), Some("/home/ann/docs"))]
        );
    }
}

#[test]
fn a_machine_forgets_a_mapping() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append(Event::Project(ProjectEvent::Created(
        project(1, "Taxes").with_folder(folder("/home/ann/docs")),
    )))
    .unwrap();
    deliver(&a, &mut b);
    b.append_all([mapped(Some("/Users/bo/Documents")), mapped(None)])
        .unwrap();

    assert_eq!(
        b.reader()
            .unwrap()
            .project_folder_places(project_id(1), b.machine())
            .unwrap(),
        [place("/home/ann/docs", a.machine(), None)]
    );
}

#[test]
fn detaching_a_folder_drops_it_on_every_machine() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append(Event::Project(ProjectEvent::Created(
        project(1, "Taxes").with_folder(folder("/home/ann/docs")),
    )))
    .unwrap();
    deliver(&a, &mut b);
    b.append(mapped(Some("/Users/bo/Documents"))).unwrap();
    deliver(&b, &mut a);
    a.append(Event::Project(ProjectEvent::FolderDetached {
        project: project_id(1),
        folder: folder("/home/ann/docs"),
    }))
    .unwrap();
    deliver(&a, &mut b);

    for store in [&a, &b] {
        assert_eq!(
            store
                .reader()
                .unwrap()
                .project_folder_places(project_id(1), b.machine())
                .unwrap(),
            []
        );
    }
}

#[test]
fn folders_come_in_the_order_they_were_attached() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        Event::Project(ProjectEvent::Created(
            project(1, "Taxes")
                .with_folder(folder("/home/ann/z"))
                .with_folder(folder("/home/ann/a")),
        )),
        Event::Project(ProjectEvent::FolderAttached {
            project: project_id(1),
            folder: folder("/home/ann/m"),
            mode: FolderMode::ReadAndWrite,
        }),
        // Attached already: it keeps its place.
        Event::Project(ProjectEvent::FolderAttached {
            project: project_id(1),
            folder: folder("/home/ann/z"),
            mode: FolderMode::ReadAndWrite,
        }),
    ])
    .unwrap();

    let folders: Vec<PathBuf> = a
        .reader()
        .unwrap()
        .project_folder_places(project_id(1), a.machine())
        .unwrap()
        .into_iter()
        .map(|place| place.folder.path().to_owned())
        .collect();

    assert_eq!(
        folders,
        [
            PathBuf::from("/home/ann/z"),
            PathBuf::from("/home/ann/a"),
            PathBuf::from("/home/ann/m")
        ]
    );
}

#[test]
fn a_folder_nobody_attached_cant_be_mapped() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
        mapped(Some("/home/ann/elsewhere")),
    ])
    .unwrap();

    assert_eq!(
        a.reader()
            .unwrap()
            .project_folder_places(project_id(1), a.machine())
            .unwrap(),
        []
    );
}

#[test]
fn a_task_keeps_the_folders_it_attached_itself() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append_all([
        Event::Task(TaskEvent::Created(
            task(1).with_folder(folder("/home/ann/start")),
        )),
        Event::Task(TaskEvent::FolderAttached {
            task: task_id(1),
            folder: folder("/home/ann/later"),
            mode: FolderMode::ReadAndWrite,
        }),
    ])
    .unwrap();
    deliver(&a, &mut b);
    b.append(Event::Task(TaskEvent::FolderMapped {
        task: task_id(1),
        folder: folder("/home/ann/later"),
        path: Some(folder("/Users/bo/later")),
    }))
    .unwrap();

    assert_eq!(
        b.reader()
            .unwrap()
            .task_folder_places(task_id(1), b.machine())
            .unwrap(),
        [
            place("/home/ann/start", a.machine(), None),
            place("/home/ann/later", a.machine(), Some("/Users/bo/later")),
        ]
    );
    assert_eq!(
        b.reader()
            .unwrap()
            .project_folder_places(project_id(1), b.machine())
            .unwrap(),
        []
    );
}

#[test]
fn a_scratch_file_is_what_the_latest_event_says() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        scratch(
            1,
            &[
                ("b/draft.md", FileContent::Stored(blob("v1"))),
                ("keep.md", FileContent::Stored(blob("keep"))),
            ],
        ),
        scratch(
            1,
            &[
                ("b/draft.md", FileContent::Stored(blob("v2"))),
                ("old.md", FileContent::Removed),
            ],
        ),
    ])
    .unwrap();

    let files = a.reader().unwrap().scratch_files(task_id(1)).unwrap();

    let summary: Vec<_> = files
        .iter()
        .map(|file| (file.path.clone(), file.content, file.machine))
        .collect();
    assert_eq!(
        summary,
        [
            (
                PathBuf::from("b/draft.md"),
                FileContent::Stored(blob("v2")),
                a.machine()
            ),
            (
                PathBuf::from("keep.md"),
                FileContent::Stored(blob("keep")),
                a.machine()
            ),
            (PathBuf::from("old.md"), FileContent::Removed, a.machine()),
        ]
    );
    assert!(files[0].at > files[1].at);
}

#[test]
fn a_scratch_file_too_large_to_store_says_which_machine_it_is_on() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    a.append(scratch(
        1,
        &[("video.mov", FileContent::TooLarge { size: 9_000_000 })],
    ))
    .unwrap();
    deliver(&a, &mut b);

    let files = b.reader().unwrap().scratch_files(task_id(1)).unwrap();

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].content, FileContent::TooLarge { size: 9_000_000 });
    assert_eq!(files[0].machine, a.machine());
}

#[test]
fn a_task_without_scratch_events_has_no_scratch_files() {
    let (_a, a, _) = store_at(1_000);

    assert_eq!(a.reader().unwrap().scratch_files(task_id(1)).unwrap(), []);
}

#[test]
fn a_transcript_is_the_parts_that_follow_each_other() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        session_part(1, 0x200, 0, "zero"),
        session_part(1, 0x200, 1, "one"),
        session_part(1, 0x200, 2, "two"),
    ])
    .unwrap();

    let parts = a
        .reader()
        .unwrap()
        .session_parts(task_id(1))
        .unwrap()
        .unwrap();

    assert_eq!(parts.session, SessionId::from_uuid(Uuid::from_u128(0x200)));
    assert_eq!(parts.parts, [blob("zero"), blob("one"), blob("two")]);
}

#[test]
fn a_part_that_is_not_the_next_one_is_ignored() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        session_part(1, 0x200, 0, "zero"),
        session_part(1, 0x200, 2, "skipped ahead"),
        session_part(1, 0x200, 1, "one"),
        session_part(1, 0x200, 1, "one again"),
        session_part(1, 0x999, 2, "other session"),
        session_part(1, 0x200, 2, "two"),
    ])
    .unwrap();

    let parts = a
        .reader()
        .unwrap()
        .session_parts(task_id(1))
        .unwrap()
        .unwrap();

    assert_eq!(parts.parts, [blob("zero"), blob("one"), blob("two")]);
}

#[test]
fn part_zero_starts_the_transcript_over() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        session_part(1, 0x200, 0, "zero"),
        session_part(1, 0x200, 1, "one"),
        session_part(1, 0x777, 0, "again"),
        session_part(1, 0x777, 1, "next"),
    ])
    .unwrap();

    let parts = a
        .reader()
        .unwrap()
        .session_parts(task_id(1))
        .unwrap()
        .unwrap();

    assert_eq!(parts.session, SessionId::from_uuid(Uuid::from_u128(0x777)));
    assert_eq!(parts.parts, [blob("again"), blob("next")]);
}

#[test]
fn a_transcript_with_no_first_part_has_no_parts() {
    let (_a, mut a, _) = store_at(1_000);
    a.append(session_part(1, 0x200, 1, "one")).unwrap();

    assert_eq!(a.reader().unwrap().session_parts(task_id(1)).unwrap(), None);
}

#[test]
fn two_machines_that_append_the_same_part_keep_the_first_in_the_log() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(1_000);
    let (_c, mut c, _) = store_at(9_000);
    a.append_all([
        session_part(1, 0x200, 0, "zero"),
        session_part(1, 0x200, 1, "from a"),
    ])
    .unwrap();
    deliver(&a, &mut b);
    b.append(session_part(1, 0x200, 2, "from b")).unwrap();
    a.append(session_part(1, 0x200, 2, "from a too")).unwrap();
    deliver(&a, &mut c);
    deliver(&b, &mut c);
    deliver(&b, &mut a);
    deliver(&a, &mut b);

    let ends: Vec<Vec<BlobRef>> = [&a, &b, &c]
        .iter()
        .map(|store| {
            store
                .reader()
                .unwrap()
                .session_parts(task_id(1))
                .unwrap()
                .unwrap()
                .parts
        })
        .collect();

    assert_eq!(ends[0].len(), 3);
    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
}

#[test]
fn a_project_file_is_what_the_latest_event_says_and_keeps_its_base() {
    let (_a, mut a, _) = store_at(1_000);
    a.append_all([
        project_file(
            ProjectFileRoot::Directory,
            "CLAUDE.md",
            FileContent::Stored(blob("one")),
        ),
        project_file(
            ProjectFileRoot::Memory,
            "CLAUDE.md",
            FileContent::Stored(blob("memory")),
        ),
        Event::Files(FilesEvent::ProjectFileStored {
            project: project_id(1),
            file: ProjectFile {
                root: ProjectFileRoot::Directory,
                path: PathBuf::from("CLAUDE.md"),
            },
            content: FileContent::Stored(blob("two")),
            base: Some(blob("one").hash),
        }),
        project_file(
            ProjectFileRoot::Directory,
            "CLAUDE.conflict-bo.md",
            FileContent::Removed,
        ),
    ])
    .unwrap();

    let files = a.reader().unwrap().project_files(project_id(1)).unwrap();

    let summary: Vec<_> = files
        .iter()
        .map(|entry| {
            (
                entry.file.root,
                entry.file.path.clone(),
                entry.content,
                entry.base,
                entry.machine,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                ProjectFileRoot::Directory,
                PathBuf::from("CLAUDE.conflict-bo.md"),
                FileContent::Removed,
                None,
                a.machine()
            ),
            (
                ProjectFileRoot::Directory,
                PathBuf::from("CLAUDE.md"),
                FileContent::Stored(blob("two")),
                Some(blob("one").hash),
                a.machine()
            ),
            (
                ProjectFileRoot::Memory,
                PathBuf::from("CLAUDE.md"),
                FileContent::Stored(blob("memory")),
                None,
                a.machine()
            ),
        ]
    );
    assert!(files[1].at > files[2].at);
    // The version a merge starts from is still found by what it held.
    let reader = a.reader().unwrap();
    assert_eq!(
        reader
            .project_blob(project_id(1), &blob("one").hash)
            .unwrap(),
        Some(blob("one"))
    );
    assert_eq!(
        reader
            .project_blob(project_id(1), &blob("three").hash)
            .unwrap(),
        None
    );
}

#[test]
fn every_version_of_a_projects_files_is_read_back_newest_first_whichever_machine_made_it() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(5_000);
    let index = |content, base: Option<&str>| {
        Event::Files(FilesEvent::ProjectFileStored {
            project: project_id(1),
            file: ProjectFile {
                root: ProjectFileRoot::Memory,
                path: PathBuf::from("MEMORY.md"),
            },
            content,
            base: base.map(|base| blob(base).hash),
        })
    };
    a.append_all([
        index(FileContent::Stored(blob("one")), None),
        project_file(
            ProjectFileRoot::Memory,
            "tone.md",
            FileContent::Stored(blob("tone")),
        ),
    ])
    .unwrap();
    deliver(&a, &mut b);
    b.append(index(FileContent::Stored(blob("two")), Some("one")))
        .unwrap();
    b.append(index(FileContent::Removed, Some("two"))).unwrap();
    deliver(&b, &mut a);

    let reader = a.reader().unwrap();
    let versions = reader.project_file_versions(project_id(1)).unwrap();

    let summary: Vec<_> = versions
        .iter()
        .map(|version| {
            (
                version.file.path.to_str().unwrap(),
                version.content,
                version.base,
                version.machine,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            (
                "MEMORY.md",
                FileContent::Removed,
                Some(blob("two").hash),
                b.machine()
            ),
            (
                "MEMORY.md",
                FileContent::Stored(blob("two")),
                Some(blob("one").hash),
                b.machine()
            ),
            (
                "tone.md",
                FileContent::Stored(blob("tone")),
                None,
                a.machine()
            ),
            (
                "MEMORY.md",
                FileContent::Stored(blob("one")),
                None,
                a.machine()
            ),
        ]
    );
    assert_eq!(reader.project_file_versions(project_id(2)).unwrap(), []);
}

#[test]
fn a_files_event_with_a_path_that_leaves_its_directory_changes_nothing() {
    let (_a, mut a, _) = store_at(1_000);
    let task = task_id(1).uuid();
    let payload = format!(
        r#"{{"group":"files","kind":"scratch_stored","task":"{task}","files":[{{"path":"../outside","content":{{"state":"removed"}}}}]}}"#
    );

    let ingested = a
        .ingest(vec![Replicated {
            id: EventId {
                machine: MachineId::from_uuid(Uuid::from_u128(0x900)),
                sequence: 1,
            },
            at: Hlc::new(5_000, 0),
            task: Some(task_id(1)),
            payload,
        }])
        .unwrap();

    assert_eq!(ingested.added, 1);
    assert_eq!(ingested.recorded, []);
    assert_eq!(a.reader().unwrap().scratch_files(task_id(1)).unwrap(), []);
}

#[test]
fn an_output_says_which_machine_recorded_it_last() {
    let (_a, mut a, _) = store_at(1_000);
    let (_b, mut b, _) = store_at(2_000);
    let output = |change| {
        Event::Activity(TaskActivity::OutputRecorded {
            task: task_id(1),
            output: Output::new("/home/ann/report.md", change).unwrap(),
        })
    };
    a.append_all([
        Event::Task(TaskEvent::Created(task(1))),
        output(OutputChange::Created),
    ])
    .unwrap();
    deliver(&a, &mut b);
    let first = b
        .reader()
        .unwrap()
        .outputs_with_machines(task_id(1))
        .unwrap();
    b.append(output(OutputChange::Changed)).unwrap();
    let second = b
        .reader()
        .unwrap()
        .outputs_with_machines(task_id(1))
        .unwrap();

    let report = |change| Output::new("/home/ann/report.md", change).unwrap();
    assert_eq!(
        first,
        [RecordedOutput {
            output: report(OutputChange::Created),
            machine: a.machine()
        }]
    );
    assert_eq!(
        second,
        [RecordedOutput {
            output: report(OutputChange::Created),
            machine: b.machine()
        }]
    );
    assert_eq!(
        b.reader().unwrap().outputs(task_id(1)).unwrap(),
        [report(OutputChange::Created)]
    );
}

/// Schema 9 had none of what schemas 10 to 12 added, and projections folded
/// the way fold 10 did.
#[test]
fn a_database_from_before_replication_takes_it_on_and_fills_it_from_the_log() {
    let (directory, mut store, _) = store_at(1_000);
    let machine = store.machine();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(
                project(1, "Taxes").with_folder(folder("/home/ann/docs")),
            )),
            Event::Task(TaskEvent::Created(task(1))),
            Event::Activity(TaskActivity::OutputRecorded {
                task: task_id(1),
                output: Output::new("/home/ann/report.md", OutputChange::Created).unwrap(),
            }),
            scratch(1, &[("a.md", FileContent::Stored(blob("a")))]),
            session_part(1, 0x200, 0, "zero"),
            project_file(
                ProjectFileRoot::Memory,
                "MEMORY.md",
                FileContent::Stored(blob("memory")),
            ),
        ])
        .unwrap();
    drop(store);
    let path = directory.path().join("concierge.db");
    let connection = rusqlite::Connection::open(&path).unwrap();
    drop_schemas_10_to_12(&connection);
    connection
        .execute_batch(
            "UPDATE meta SET value = '10' WHERE key = 'projections';
             PRAGMA user_version = 9;",
        )
        .unwrap();
    drop(connection);

    let store = concierge_store::Store::open(&path).unwrap();
    let reader = store.reader().unwrap();

    assert_eq!(
        reader
            .project_folder_places(project_id(1), machine)
            .unwrap(),
        [place("/home/ann/docs", machine, Some("/home/ann/docs"))]
    );
    assert_eq!(
        reader.outputs_with_machines(task_id(1)).unwrap()[0].machine,
        machine
    );
    assert_eq!(reader.scratch_files(task_id(1)).unwrap().len(), 1);
    assert_eq!(
        reader.session_parts(task_id(1)).unwrap().unwrap().parts,
        [blob("zero")]
    );
    assert_eq!(reader.project_files(project_id(1)).unwrap().len(), 1);
}
