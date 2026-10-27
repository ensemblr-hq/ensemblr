//! What the composer adds to a Task: the model the user picked and the
//! Attachments on a message.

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

use common::{store, task, task_id};
use concierge_core::{Harness, Model, SessionId, ThinkingLevel};
use concierge_event::{Author, Event, TaskActivity, TaskEvent};
use uuid::Uuid;

fn opus() -> Model {
    Model::new("opus").unwrap()
}

#[test]
fn a_task_keeps_the_model_picked_for_it_through_a_rebuild() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::ModelChanged {
                task: task_id(1),
                model: Some(opus()),
            }),
        ])
        .unwrap();

    let before = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();
    store.rebuild_projections().unwrap();
    let after = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();

    assert_eq!(before.task.model(), Some(&opus()));
    assert_eq!(after.task.model(), Some(&opus()));
}

#[test]
fn going_back_to_the_default_model_clears_it() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1).with_model(Some(opus())))),
            Event::Task(TaskEvent::ModelChanged {
                task: task_id(1),
                model: None,
            }),
        ])
        .unwrap();

    let summary = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();

    assert_eq!(summary.task.model(), None);
}

#[test]
fn a_task_keeps_its_thinking_level_through_a_rebuild_and_clears_it_back_to_the_default() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(
                task(1).with_thinking_level(Some(ThinkingLevel::Low)),
            )),
            Event::Task(TaskEvent::ThinkingLevelChanged {
                task: task_id(1),
                level: Some(ThinkingLevel::Max),
            }),
            Event::Task(TaskEvent::Created(
                task(2).with_thinking_level(Some(ThinkingLevel::High)),
            )),
            Event::Task(TaskEvent::ThinkingLevelChanged {
                task: task_id(2),
                level: None,
            }),
        ])
        .unwrap();

    let level = |store: &concierge_store::Store, id| {
        store
            .reader()
            .unwrap()
            .task(task_id(id))
            .unwrap()
            .unwrap()
            .task
            .thinking_level()
    };
    let before = (level(&store, 1), level(&store, 2));
    store.rebuild_projections().unwrap();
    let after = (level(&store, 1), level(&store, 2));

    assert_eq!(before, (Some(ThinkingLevel::Max), None));
    assert_eq!(after, before);
}

#[test]
fn a_codex_task_keeps_its_harness_and_the_session_codex_started_for_it_through_a_rebuild() {
    let (_directory, mut store, _) = store();
    let thread = SessionId::from_uuid(Uuid::from_u128(0xC0DE));
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1).with_harness(Harness::Codex))),
            Event::Task(TaskEvent::SessionStarted {
                task: task_id(1),
                session: thread,
            }),
        ])
        .unwrap();

    let read = |store: &concierge_store::Store| {
        let summary = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();
        (summary.task.harness(), summary.task.session())
    };
    let before = read(&store);
    store.rebuild_projections().unwrap();
    let after = read(&store);

    assert_eq!(before, (Harness::Codex, thread));
    assert_eq!(after, before);
}

#[test]
fn a_session_starting_is_not_activity_in_its_task() {
    let (_directory, mut store, _) = store();
    store
        .append_all([Event::Task(TaskEvent::Created(task(1)))])
        .unwrap();
    let before = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();

    store
        .append_all([Event::Task(TaskEvent::SessionStarted {
            task: task_id(1),
            session: SessionId::from_uuid(Uuid::from_u128(0xC0DE)),
        })])
        .unwrap();
    let after = store.reader().unwrap().task(task_id(1)).unwrap().unwrap();

    assert_eq!(after.last_activity, before.last_activity);
}

#[test]
fn a_message_keeps_its_attachments_in_history() {
    let (_directory, mut store, _) = store();
    let attachments: Vec<PathBuf> = vec!["/scratch/attachments/receipt.pdf".into()];
    let message = Event::Activity(TaskActivity::Message {
        task: task_id(1),
        author: Author::User,
        text: "File this".to_owned(),
        attachments: attachments.clone(),
        mentions: Vec::new(),
        subagent: None,
    });
    store
        .append_all([Event::Task(TaskEvent::Created(task(1))), message.clone()])
        .unwrap();

    let page = store
        .reader()
        .unwrap()
        .history(task_id(1), None, 10)
        .unwrap();

    assert!(
        page.entries
            .iter()
            .any(|recorded| recorded.event == message),
        "{:?}",
        page.entries
    );
}
