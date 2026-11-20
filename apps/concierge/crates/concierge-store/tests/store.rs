//! The store's behaviour through its public API.

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use common::{TestClock, folder, name, project, project_id, store, task, task_id};
use concierge_core::{
    Access, AccessLevel, ApprovalMode, Automation, AutomationId, Folder, FolderMode, Grant,
    MachineId, Output, OutputChange, Project, Run, RunCause, RunId, RunMachines, TaskDefinition,
    Trigger, TriggerKind,
};
use concierge_event::{
    AnsweredQuestion, Author, AutomationEvent, Event, Hlc, ProjectEvent, Recorded, TaskActivity,
    TaskEvent,
};
use concierge_store::{Cursor, SnippetPart, Store, StoreError};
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

fn automation(n: u128, home: MachineId) -> Automation {
    let definition = TaskDefinition::new(
        "Summarise my inbox",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    Automation::new(
        AutomationId::from_uuid(Uuid::from_u128(0x300 + n)),
        name("Inbox digest"),
        definition,
        Trigger::LoginOrWake,
        RunMachines::one(home),
    )
}

#[test]
fn a_database_keeps_its_machine_id_across_reopening() {
    let (directory, store, _) = store();
    let machine = store.machine();
    drop(store);

    let reopened = Store::open(directory.path().join("concierge.db")).unwrap();

    assert_eq!(reopened.machine(), machine);
}

#[test]
fn two_databases_belong_to_different_machines() {
    let (_first_directory, first, _) = store();
    let (_second_directory, second, _) = store();

    assert_ne!(first.machine(), second.machine());
}

#[test]
fn events_are_numbered_from_one_without_gaps_and_carry_on_after_reopening() {
    let (directory, mut store, clock) = store();
    let first = store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            message(1, "hello"),
        ])
        .unwrap();
    drop(store);

    let mut reopened =
        Store::open_with_clock(directory.path().join("concierge.db"), clock).unwrap();
    let next = reopened.append(message(1, "again")).unwrap();

    let sequences: Vec<u64> = first.iter().map(|recorded| recorded.id.sequence).collect();
    assert_eq!(sequences, [1, 2]);
    assert_eq!(next.id.sequence, 3);
    assert_eq!(next.id.machine, reopened.machine());
}

#[test]
fn timestamps_only_go_up_even_when_the_clock_goes_back() {
    let (directory, mut store, clock) = store();
    let first = store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    clock.set(1_000);
    let second = store
        .append(message(1, "after the clock jumped back"))
        .unwrap();
    drop(store);

    let mut reopened =
        Store::open_with_clock(directory.path().join("concierge.db"), TestClock::at(1_000))
            .unwrap();
    let third = reopened.append(message(1, "after reopening")).unwrap();

    assert!(second.at > first.at);
    assert!(third.at > second.at);
}

#[test]
fn a_timestamp_follows_the_clock_when_it_moves_forward() {
    let (_directory, mut store, clock) = store();
    clock.set(1_800_000_000_000);

    let recorded = store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();

    assert_eq!(recorded.at, Hlc::new(1_800_000_000_000, 0));
}

#[test]
fn a_task_shows_its_changes() {
    let (_directory, mut store, _) = store();
    let access = Access::new(AccessLevel::FullAccess)
        .with_grant(Grant::ComputerUse)
        .unwrap();

    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1).in_project(project_id(1)))),
            Event::Task(TaskEvent::Renamed {
                task: task_id(1),
                title: name("Tax return"),
            }),
            Event::Task(TaskEvent::FolderAttached {
                task: task_id(1),
                folder: folder("/home/me/taxes"),
                mode: FolderMode::ReadAndWrite,
            }),
            Event::Task(TaskEvent::FolderAttached {
                task: task_id(1),
                folder: folder("/home/me/receipts"),
                mode: FolderMode::ReadAndWrite,
            }),
            Event::Task(TaskEvent::FolderDetached {
                task: task_id(1),
                folder: folder("/home/me/taxes"),
            }),
            Event::Task(TaskEvent::AccessChanged {
                task: task_id(1),
                access,
            }),
            Event::Task(TaskEvent::ApprovalModeChanged {
                task: task_id(1),
                approval_mode: ApprovalMode::Auto,
            }),
            Event::Task(TaskEvent::Archived { task: task_id(1) }),
        ])
        .unwrap();

    let summary = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(summary.title, Some(name("Tax return")));
    assert!(summary.archived);
    assert_eq!(summary.task.project(), Some(project_id(1)));
    assert_eq!(summary.task.own_folders(), [folder("/home/me/receipts")]);
    assert_eq!(summary.task.access(), access);
    assert_eq!(summary.task.approval_mode(), ApprovalMode::Auto);
}

#[test]
fn tasks_list_the_most_recently_active_first() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::Created(task(2))),
            message(1, "back to the first one"),
        ])
        .unwrap();

    let order: Vec<_> = store
        .reader()
        .unwrap()
        .tasks()
        .unwrap()
        .into_iter()
        .map(|summary| summary.task.id())
        .collect();

    assert_eq!(order, [task_id(1), task_id(2)]);
}

#[test]
fn archiving_does_not_count_as_activity() {
    let (_directory, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    let before = store
        .reader()
        .unwrap()
        .task(task_id(1))
        .unwrap()
        .unwrap()
        .last_activity;

    store
        .append(Event::Task(TaskEvent::Archived { task: task_id(1) }))
        .unwrap();
    store
        .append(Event::Task(TaskEvent::Unarchived { task: task_id(1) }))
        .unwrap();

    let summary = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert!(!summary.archived);
    assert_eq!(summary.last_activity, before);
}

#[test]
fn titling_pinning_and_moving_do_not_count_as_activity() {
    let (_directory, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    let before = store
        .reader()
        .unwrap()
        .task(task_id(1))
        .unwrap()
        .unwrap()
        .last_activity;

    let filed = [
        Event::Task(TaskEvent::Renamed {
            task: task_id(1),
            title: name("Receipts"),
        }),
        Event::Task(TaskEvent::Pinned {
            task: task_id(1),
            rank: 7,
        }),
        Event::Task(TaskEvent::Moved {
            task: task_id(1),
            project: Some(project_id(1)),
        }),
    ];
    for event in &filed {
        assert!(!event.is_activity(), "{event:?}");
    }
    store.append_all(filed).unwrap();

    let summary = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    assert_eq!(summary.last_activity, before);
    assert!(message(1, "work").is_activity());
}

#[test]
fn a_task_pins_moves_and_unpins_and_survives_a_rebuild() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1).in_project(project_id(1)))),
            Event::Task(TaskEvent::Created(task(2))),
            Event::Task(TaskEvent::Pinned {
                task: task_id(1),
                rank: 20,
            }),
            Event::Task(TaskEvent::Pinned {
                task: task_id(2),
                rank: 10,
            }),
            Event::Task(TaskEvent::Pinned {
                task: task_id(1),
                rank: 5,
            }),
            Event::Task(TaskEvent::Unpinned { task: task_id(2) }),
            Event::Task(TaskEvent::Moved {
                task: task_id(1),
                project: None,
            }),
            Event::Task(TaskEvent::Moved {
                task: task_id(2),
                project: Some(project_id(2)),
            }),
        ])
        .unwrap();
    let before = store.reader().unwrap().tasks().unwrap();

    store.rebuild_projections().unwrap();

    let reader = store.reader().unwrap();
    let first = reader.task(task_id(1)).unwrap().unwrap();
    let second = reader.task(task_id(2)).unwrap().unwrap();
    assert_eq!(first.pinned, Some(5));
    assert_eq!(first.task.project(), None);
    assert_eq!(second.pinned, None);
    assert_eq!(second.task.project(), Some(project_id(2)));
    assert_eq!(reader.tasks().unwrap(), before);
}

#[test]
fn a_project_shows_its_name_and_folders() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(
                project(1, "Taxes").with_folder(folder("/home/me/taxes")),
            )),
            Event::Project(ProjectEvent::Created(project(2, "Garden"))),
            Event::Project(ProjectEvent::Renamed {
                project: project_id(1),
                name: name("Taxes 2026"),
            }),
            Event::Project(ProjectEvent::FolderAttached {
                project: project_id(1),
                folder: folder("/home/me/receipts"),
                mode: FolderMode::ReadAndWrite,
            }),
            Event::Project(ProjectEvent::FolderAttached {
                project: project_id(1),
                folder: folder("/home/me/receipts"),
                mode: FolderMode::ReadAndWrite,
            }),
        ])
        .unwrap();

    let projects = store.reader().unwrap().projects().unwrap();

    assert_eq!(
        projects,
        [
            project(2, "Garden"),
            project(1, "Taxes 2026")
                .with_folder(folder("/home/me/taxes"))
                .with_folder(folder("/home/me/receipts")),
        ]
    );
}

#[test]
fn a_project_is_read_back_by_its_id() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Taxes"))),
            Event::Project(ProjectEvent::FolderAttached {
                project: project_id(1),
                folder: folder("/home/me/taxes"),
                mode: FolderMode::ReadAndWrite,
            }),
        ])
        .unwrap();
    let reader = store.reader().unwrap();

    assert_eq!(
        reader.project(project_id(1)).unwrap(),
        Some(project(1, "Taxes").with_folder(folder("/home/me/taxes")))
    );
    assert_eq!(reader.project(project_id(2)).unwrap(), None);
}

#[test]
fn an_event_about_something_unknown_changes_nothing() {
    let (_directory, mut store, _) = store();

    store
        .append_all([
            Event::Project(ProjectEvent::Renamed {
                project: project_id(9),
                name: name("Ghost"),
            }),
            Event::Task(TaskEvent::Archived { task: task_id(9) }),
        ])
        .unwrap();

    assert_eq!(store.reader().unwrap().projects().unwrap(), Vec::new());
    assert_eq!(store.reader().unwrap().tasks().unwrap(), Vec::new());
}

#[test]
fn a_file_the_task_created_stays_created_after_it_changes() {
    let (_directory, mut store, _) = store();
    let output = |path: &str, change| {
        Event::Activity(TaskActivity::OutputRecorded {
            task: task_id(1),
            output: Output::new(path, change).unwrap(),
        })
    };

    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            output("/home/me/b.md", OutputChange::Created),
            output("/home/me/b.md", OutputChange::Changed),
            output("/home/me/a.md", OutputChange::Changed),
        ])
        .unwrap();

    assert_eq!(
        store.reader().unwrap().outputs(task_id(1)).unwrap(),
        [
            Output::new("/home/me/a.md", OutputChange::Changed).unwrap(),
            Output::new("/home/me/b.md", OutputChange::Created).unwrap(),
        ]
    );
}

#[test]
fn a_deleted_automation_goes_but_its_runs_stay() {
    let (_directory, mut store, _) = store();
    let automation = automation(1, store.machine());
    let run = Run::new(
        RunId::from_uuid(Uuid::from_u128(0x400)),
        automation.id(),
        task_id(1),
        RunCause::Trigger(TriggerKind::LoginOrWake),
    );

    store
        .append_all([
            Event::Automation(AutomationEvent::Saved(automation.clone())),
            Event::Automation(AutomationEvent::RunStarted(run)),
            Event::Task(TaskEvent::Created(task(1))),
        ])
        .unwrap();
    assert_eq!(
        store.reader().unwrap().automations().unwrap(),
        std::slice::from_ref(&automation)
    );

    store
        .append(Event::Automation(AutomationEvent::Deleted {
            automation: automation.id(),
        }))
        .unwrap();

    assert_eq!(store.reader().unwrap().automations().unwrap(), Vec::new());
    assert_eq!(
        store.reader().unwrap().runs(automation.id()).unwrap(),
        [run]
    );
}

#[test]
fn history_pages_go_from_newest_to_oldest_without_gaps_or_repeats() {
    let (_directory, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    store
        .append(Event::Task(TaskEvent::Created(task(2))))
        .unwrap();
    for n in 0..25 {
        store
            .append_all([message(1, &format!("one {n}")), message(2, "other task")])
            .unwrap();
    }

    let mut pages = Vec::new();
    let mut all = Vec::new();
    let mut before = None;
    loop {
        let page = store
            .reader()
            .unwrap()
            .history(task_id(1), before, 10)
            .unwrap();
        pages.push(page.entries.len());
        all.extend(page.entries);
        before = page.older;
        if before.is_none() {
            break;
        }
    }

    assert_eq!(pages, [10, 10, 6]);
    assert_eq!(all.len(), 26);
    assert!(all.windows(2).all(|pair| pair[0].at > pair[1].at));
    assert!(
        all.iter()
            .all(|recorded| recorded.event.task() == Some(task_id(1)))
    );
    assert_eq!(all[0].event, message(1, "one 24"));
    assert_eq!(all[25].event, Event::Task(TaskEvent::Created(task(1))));
}

#[test]
fn the_access_before_an_event_is_the_one_its_task_was_created_with_or_last_changed_to() {
    let (_directory, mut store, _) = store();
    let full = Access::new(AccessLevel::FullAccess);
    let computer_use = full.with_grant(Grant::ComputerUse).unwrap();
    let recorded = store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            message(1, "hello"),
            Event::Task(TaskEvent::AccessChanged {
                task: task_id(1),
                access: full,
            }),
            Event::Task(TaskEvent::Created(task(2))),
            Event::Task(TaskEvent::AccessChanged {
                task: task_id(2),
                access: Access::new(AccessLevel::Sandboxed),
            }),
            message(1, "access_changed"),
            Event::Task(TaskEvent::AccessChanged {
                task: task_id(1),
                access: computer_use,
            }),
        ])
        .unwrap();
    let reader = store.reader().unwrap();
    let before = |recorded: &Recorded| {
        reader
            .access_before(
                task_id(1),
                Cursor {
                    at: recorded.at,
                    id: recorded.id,
                },
            )
            .unwrap()
    };

    assert_eq!(before(&recorded[0]), None);
    assert_eq!(before(&recorded[1]), Some(task(1).access()));
    assert_eq!(before(&recorded[2]), Some(task(1).access()));
    assert_eq!(before(&recorded[5]), Some(full));
    assert_eq!(before(&recorded[6]), Some(full));
}

#[test]
fn a_notice_shows_in_the_tasks_history_but_not_in_search() {
    let (_directory, mut store, _) = store();
    let notice = Event::Activity(TaskActivity::Notice {
        task: task_id(1),
        text: "MCP server ledger did not start".to_owned(),
        remedy: None,
    });
    store
        .append_all([Event::Task(TaskEvent::Created(task(1))), notice.clone()])
        .unwrap();

    let reader = store.reader().unwrap();
    let page = reader.history(task_id(1), None, 10).unwrap();

    assert_eq!(page.entries[0].event, notice);
    assert_eq!(reader.search("ledger", 10).unwrap(), Vec::new());
}

#[test]
fn answered_questions_show_in_the_tasks_history_and_in_search() {
    let (_directory, mut store, _) = store();
    let answered = Event::Activity(TaskActivity::QuestionsAnswered {
        task: task_id(1),
        call: Some("toolu_1".to_owned()),
        questions: vec![
            AnsweredQuestion {
                header: "Format".to_owned(),
                question: "Which format should the report use?".to_owned(),
                answer: Some("Spreadsheet".to_owned()),
                notes: Some("Totals per quarter".to_owned()),
            },
            AnsweredQuestion {
                header: "Audience".to_owned(),
                question: "Who reads it?".to_owned(),
                answer: None,
                notes: None,
            },
        ],
        declined: false,
    });
    store
        .append_all([Event::Task(TaskEvent::Created(task(1))), answered.clone()])
        .unwrap();

    let reader = store.reader().unwrap();
    let page = reader.history(task_id(1), None, 10).unwrap();

    assert_eq!(page.entries[0].event, answered);
    for words in ["spreadsheet", "quarter", "audience reads"] {
        let hits = reader.search(words, 10).unwrap();
        let expected = usize::from(words != "audience reads");
        assert_eq!(hits.len(), expected, "{words}");
    }
    assert_eq!(reader.search("who reads", 10).unwrap().len(), 1);
}

#[test]
fn a_page_that_ends_exactly_at_the_oldest_event_says_there_is_no_older_page() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            message(1, "only message"),
        ])
        .unwrap();

    let page = store
        .reader()
        .unwrap()
        .history(task_id(1), None, 2)
        .unwrap();

    assert_eq!(page.entries.len(), 2);
    assert_eq!(page.older, None);
}

#[test]
fn search_finds_messages_and_tool_output_with_the_match_picked_out() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            message(1, "Please draft the quarterly report for the board"),
            Event::Activity(TaskActivity::ToolCalled {
                task: task_id(1),
                call: "call-1".to_owned(),
                tool: "Read".to_owned(),
                input: r#"{"file_path":"/home/me/quarterly.csv"}"#.to_owned(),
                subagent: None,
            }),
            Event::Activity(TaskActivity::ToolFinished {
                task: task_id(1),
                call: "call-1".to_owned(),
                output: "Revenue rose in the quarterly figures".to_owned(),
                failed: false,
                refused: false,
                subagent: None,
            }),
            message(1, "Nothing relevant here"),
        ])
        .unwrap();

    let hits = store.reader().unwrap().search("quarterly", 10).unwrap();

    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|hit| hit.task == task_id(1)));
    assert!(hits.iter().all(|hit| {
        hit.snippet
            .contains(&SnippetPart::Match("quarterly".to_owned()))
    }));
}

#[test]
fn search_matches_the_start_of_the_last_word_and_needs_every_word() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            message(1, "the quarterly report"),
            message(1, "the quarterly forecast"),
        ])
        .unwrap();

    assert_eq!(
        store
            .reader()
            .unwrap()
            .search("quarterly rep", 10)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        store.reader().unwrap().search("quart", 10).unwrap().len(),
        2
    );
    assert_eq!(
        store
            .reader()
            .unwrap()
            .search("report forecast", 10)
            .unwrap(),
        Vec::new()
    );
}

#[test]
fn a_very_common_word_is_ranked_among_its_most_recent_matches() {
    let (_directory, mut store, _) = store();
    let events = std::iter::once(message(1, "alpha alpha alpha alpha unusual"))
        .chain((0..2_100).map(|n| message(1, &format!("alpha number {n}"))));
    let oldest = store.append_all(events).unwrap()[0].id;

    let common = store.reader().unwrap().search("alpha", 20).unwrap();
    let rare = store.reader().unwrap().search("alpha unusual", 20).unwrap();

    // The oldest message is the best match for "alpha", but it is too old
    // to be ranked for a word this common.
    assert_eq!(common.len(), 20);
    assert!(common.iter().all(|hit| hit.event != oldest));
    let rare: Vec<_> = rare.iter().map(|hit| hit.event).collect();
    assert_eq!(rare, [oldest]);
}

#[test]
fn search_reads_fts_syntax_as_plain_words() {
    let (_directory, mut store, _) = store();
    store
        .append(message(1, "this is NOT a drill OR is it"))
        .unwrap();

    assert_eq!(
        store
            .reader()
            .unwrap()
            .search(r#"NOT "drill OR"#, 10)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(store.reader().unwrap().search("*", 10).unwrap(), Vec::new());
    assert_eq!(store.reader().unwrap().search("", 10).unwrap(), Vec::new());
}

#[test]
fn search_ignores_diacritics_and_case() {
    let (_directory, mut store, _) = store();
    store.append(message(1, "Meeting at the Café")).unwrap();

    assert_eq!(store.reader().unwrap().search("cafe", 10).unwrap().len(), 1);
}

#[test]
fn a_batch_with_an_unwritable_event_writes_nothing() {
    let (_directory, mut store, _) = store();
    let unwritable = Folder::new(OsStr::from_bytes(b"/home/me/\xff")).unwrap();

    let error = store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::FolderAttached {
                task: task_id(1),
                folder: unwritable,
                mode: FolderMode::ReadAndWrite,
            }),
        ])
        .unwrap_err();
    let next = store
        .append(Event::Task(TaskEvent::Created(task(2))))
        .unwrap();

    assert!(matches!(error, StoreError::Unwritable { .. }));
    assert_eq!(store.reader().unwrap().task(task_id(1)).unwrap(), None);
    assert_eq!(next.id.sequence, 1);
}

#[test]
fn the_log_refuses_changes_to_written_events() {
    let (directory, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    drop(store);
    let connection = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();

    let update = connection.execute("UPDATE events SET payload = '{}'", []);
    let delete = connection.execute("DELETE FROM events", []);

    assert!(update.is_err());
    assert!(delete.is_err());
}

#[test]
fn an_event_of_a_kind_from_a_newer_version_is_kept_but_skipped() {
    let (directory, mut store, clock) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    let machine = store.machine();
    drop(store);
    let connection = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();
    connection
        .execute(
            "INSERT INTO events (machine, sequence, hlc, task, payload) VALUES (?1, 2, ?2, ?3, ?4)",
            rusqlite::params![
                machine.uuid().into_bytes(),
                i64::MAX >> 1,
                task_id(1).uuid().into_bytes(),
                r#"{"group":"task","kind":"tagged","task":"00000000-0000-0000-0000-000000000001"}"#,
            ],
        )
        .unwrap();
    drop(connection);

    let mut reopened =
        Store::open_with_clock(directory.path().join("concierge.db"), clock).unwrap();
    reopened.rebuild_projections().unwrap();
    let page = reopened
        .reader()
        .unwrap()
        .history(task_id(1), None, 10)
        .unwrap();
    let next = reopened.append(message(1, "after")).unwrap();

    assert_eq!(page.entries.len(), 1);
    assert_eq!(
        page.entries[0].event,
        Event::Task(TaskEvent::Created(task(1)))
    );
    assert_eq!(next.id.sequence, 3);
}

#[test]
fn an_event_with_a_value_from_a_newer_version_is_kept_but_skipped() {
    let (directory, mut store, clock) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    let machine = store.machine();
    drop(store);
    let connection = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();
    connection
        .execute(
            "INSERT INTO events (machine, sequence, hlc, task, payload) VALUES (?1, 2, ?2, ?3, ?4)",
            rusqlite::params![
                machine.uuid().into_bytes(),
                i64::MAX >> 1,
                task_id(1).uuid().into_bytes(),
                r#"{"group":"activity","kind":"message","task":"00000000-0000-0000-0000-000000000001","author":"system","text":"hello"}"#,
            ],
        )
        .unwrap();
    drop(connection);

    let mut reopened =
        Store::open_with_clock(directory.path().join("concierge.db"), clock).unwrap();
    reopened.rebuild_projections().unwrap();
    let reader = reopened.reader().unwrap();

    assert_eq!(
        reader.history(task_id(1), None, 10).unwrap().entries.len(),
        1
    );
    assert_eq!(reader.search("hello", 10).unwrap(), Vec::new());
}

#[test]
fn projections_folded_by_an_older_version_are_rebuilt_on_open() {
    let (directory, mut store, clock) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    drop(store);
    let connection = rusqlite::Connection::open(directory.path().join("concierge.db")).unwrap();
    connection
        .execute_batch("DELETE FROM tasks; UPDATE meta SET value = '0' WHERE key = 'projections';")
        .unwrap();
    drop(connection);

    let reopened = Store::open_with_clock(directory.path().join("concierge.db"), clock).unwrap();

    assert!(
        reopened
            .reader()
            .unwrap()
            .task(task_id(1))
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_reader_sees_what_the_store_commits_after_it_opened() {
    let (_directory, mut store, _) = store();
    let reader = store.reader().unwrap();

    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();

    assert!(reader.task(task_id(1)).unwrap().is_some());
}

#[test]
fn a_reader_reads_from_another_thread() {
    let (_directory, mut store, _) = store();
    store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    let reader = store.reader().unwrap();

    let tasks = std::thread::spawn(move || reader.tasks().unwrap().len())
        .join()
        .unwrap();

    assert_eq!(tasks, 1);
}

#[test]
fn tool_output_holding_the_snippet_markers_still_splits_cleanly() {
    let (_directory, mut store, _) = store();
    store
        .append(Event::Activity(TaskActivity::ToolFinished {
            task: task_id(1),
            call: "call-1".to_owned(),
            output: "binary \u{2}junk\u{3} then budget".to_owned(),
            failed: false,
            refused: false,
            subagent: None,
        }))
        .unwrap();

    let hits = store.reader().unwrap().search("budget", 10).unwrap();

    let matches: Vec<_> = hits[0]
        .snippet
        .iter()
        .filter(|part| matches!(part, SnippetPart::Match(_)))
        .collect();
    assert_eq!(matches, [&SnippetPart::Match("budget".to_owned())]);
}

#[test]
fn a_task_is_placed_by_its_start_its_users_messages_and_where_it_was_dragged() {
    let (_directory, mut store, _) = store();
    let created = store
        .append(Event::Task(TaskEvent::Created(task(1))))
        .unwrap();
    let place = |store: &Store| {
        store
            .reader()
            .unwrap()
            .task(task_id(1))
            .unwrap()
            .unwrap()
            .place
    };
    assert_eq!(
        Event::Task(TaskEvent::Created(task(1))).place(created.at),
        Some(place(&store))
    );

    let placed = Event::Task(TaskEvent::Placed {
        task: task_id(1),
        place: 3,
    });
    assert!(!placed.is_activity());
    store.append(placed).unwrap();
    assert_eq!(place(&store), 3);

    // Claude's work doesn't move it; the user writing in it does.
    store
        .append(Event::Activity(TaskActivity::Message {
            task: task_id(1),
            author: Author::Claude,
            text: "Done".to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: None,
        }))
        .unwrap();
    assert_eq!(place(&store), 3);
    let written = store.append(message(1, "again")).unwrap();
    assert_eq!(message(1, "again").place(written.at), Some(place(&store)));
    assert!(place(&store) > 3);

    let before = store.reader().unwrap().tasks().unwrap();
    store.rebuild_projections().unwrap();
    assert_eq!(store.reader().unwrap().tasks().unwrap(), before);
}

#[test]
fn a_deleted_task_leaves_the_task_list_and_search_but_storage_keeps_it_with_its_outputs() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::Created(task(2))),
            message(1, "the invoice from Basel"),
            message(2, "the invoice from Bern"),
            Event::Activity(TaskActivity::OutputRecorded {
                task: task_id(1),
                output: Output::new("/home/me/out.md", OutputChange::Created).unwrap(),
            }),
        ])
        .unwrap();
    let deleted = Event::Task(TaskEvent::Deleted { task: task_id(1) });
    assert!(!deleted.is_activity());
    assert_eq!(deleted.task(), Some(task_id(1)));

    store.append(deleted).unwrap();

    let check = |store: &Store| {
        let reader = store.reader().unwrap();
        assert_eq!(reader.task(task_id(1)).unwrap(), None);
        let listed: Vec<_> = reader
            .tasks()
            .unwrap()
            .iter()
            .map(|summary| summary.task.id())
            .collect();
        assert_eq!(listed, [task_id(2)]);
        let deleted = reader.deleted_tasks().unwrap();
        assert_eq!(deleted.len(), 1);
        assert_eq!(deleted[0].task, task(1));
        assert!(deleted[0].deleted >= deleted[0].last_activity);
        assert!(deleted[0].last_activity >= deleted[0].created);
        assert_eq!(
            reader.outputs(task_id(1)).unwrap(),
            [Output::new("/home/me/out.md", OutputChange::Created).unwrap()]
        );
        let hits: Vec<_> = reader
            .search("invoice", 10)
            .unwrap()
            .iter()
            .map(|hit| hit.task)
            .collect();
        assert_eq!(hits, [task_id(2)]);
    };
    check(&store);
    store.rebuild_projections().unwrap();
    check(&store);
}

#[test]
fn a_message_written_after_a_task_was_deleted_is_not_searchable() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::Deleted { task: task_id(1) }),
            message(1, "the invoice from Basel"),
        ])
        .unwrap();

    assert_eq!(
        store.reader().unwrap().search("invoice", 10).unwrap().len(),
        0
    );
    store.rebuild_projections().unwrap();
    assert_eq!(
        store.reader().unwrap().search("invoice", 10).unwrap().len(),
        0
    );
}

#[test]
fn projects_go_by_the_users_order_then_by_name_and_a_deleted_one_leaves_the_list() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Project(ProjectEvent::Created(project(1, "Garden"))),
            Event::Project(ProjectEvent::Created(project(2, "accounts"))),
            Event::Project(ProjectEvent::Created(project(3, "Trip"))),
            Event::Project(ProjectEvent::Created(project(4, "Budget"))),
        ])
        .unwrap();
    let ranks = |store: &Store| store.reader().unwrap().project_ranks().unwrap();
    assert_eq!(
        ranks(&store),
        [
            (project_id(2), None),
            (project_id(4), None),
            (project_id(1), None),
            (project_id(3), None)
        ]
    );

    store
        .append_all([
            Event::Project(ProjectEvent::Placed {
                project: project_id(3),
                rank: 0,
            }),
            Event::Project(ProjectEvent::Placed {
                project: project_id(1),
                rank: -5,
            }),
            Event::Project(ProjectEvent::Deleted {
                project: project_id(4),
            }),
        ])
        .unwrap();

    let check = |store: &Store| {
        let reader = store.reader().unwrap();
        assert_eq!(
            ranks(store),
            [
                (project_id(1), Some(-5)),
                (project_id(3), Some(0)),
                (project_id(2), None)
            ]
        );
        let listed: Vec<_> = reader.projects().unwrap().iter().map(Project::id).collect();
        assert_eq!(listed, [project_id(1), project_id(3), project_id(2)]);
        assert_eq!(reader.project(project_id(4)).unwrap(), None);
        assert_eq!(reader.every_project().unwrap().len(), 4);
    };
    check(&store);
    store.rebuild_projections().unwrap();
    check(&store);
}

fn named_automation(n: u128, called: &str, home: MachineId) -> Automation {
    let definition = TaskDefinition::new(
        "Summarise my inbox",
        Access::new(AccessLevel::Sandboxed),
        ApprovalMode::Auto,
    )
    .unwrap();
    Automation::new(
        AutomationId::from_uuid(Uuid::from_u128(0x300 + n)),
        name(called),
        definition,
        Trigger::LoginOrWake,
        RunMachines::one(home),
    )
}

#[test]
fn automations_go_by_the_users_order_then_by_name_and_a_save_keeps_the_place() {
    let (_directory, mut store, _) = store();
    let machine = store.machine();
    let saved = |n: u128, called: &str| {
        Event::Automation(AutomationEvent::Saved(named_automation(n, called, machine)))
    };
    let id = |n: u128| AutomationId::from_uuid(Uuid::from_u128(0x300 + n));
    store
        .append_all([
            saved(1, "Garden"),
            saved(2, "accounts"),
            saved(3, "Trip"),
            saved(4, "Budget"),
        ])
        .unwrap();
    let ranks = |store: &Store| store.reader().unwrap().automation_ranks().unwrap();
    assert_eq!(
        ranks(&store),
        [(id(2), None), (id(4), None), (id(1), None), (id(3), None)]
    );

    store
        .append_all([
            Event::Automation(AutomationEvent::Placed {
                automation: id(3),
                rank: 0,
            }),
            Event::Automation(AutomationEvent::Placed {
                automation: id(1),
                rank: -5,
            }),
            // Renamed and turned off: neither moves it.
            Event::Automation(AutomationEvent::Saved(
                named_automation(3, "Away", machine).with_enabled(false),
            )),
        ])
        .unwrap();

    let check = |store: &Store| {
        assert_eq!(
            ranks(store),
            [
                (id(1), Some(-5)),
                (id(3), Some(0)),
                (id(2), None),
                (id(4), None)
            ]
        );
        let listed: Vec<_> = store
            .reader()
            .unwrap()
            .automations()
            .unwrap()
            .iter()
            .map(Automation::id)
            .collect();
        assert_eq!(listed, [id(1), id(3), id(2), id(4)]);
    };
    check(&store);
    store.rebuild_projections().unwrap();
    check(&store);
}
