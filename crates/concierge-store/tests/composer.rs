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
use concierge_core::Model;
use concierge_store::{Author, Event, TaskActivity, TaskEvent};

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
fn a_message_keeps_its_attachments_in_history() {
    let (_directory, mut store, _) = store();
    let attachments: Vec<PathBuf> = vec!["/scratch/attachments/receipt.pdf".into()];
    let message = Event::Activity(TaskActivity::Message {
        task: task_id(1),
        author: Author::User,
        text: "File this".to_owned(),
        attachments: attachments.clone(),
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
