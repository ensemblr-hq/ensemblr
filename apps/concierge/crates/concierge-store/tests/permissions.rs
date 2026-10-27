//! What the store keeps of a Task's permission prompts (ADR 0084).

#![expect(
    clippy::unwrap_used,
    reason = "helpers outside #[test] functions fail the test by panicking"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of this module"
)]
mod common;

use std::collections::BTreeSet;

use common::{store, task, task_id};
use concierge_core::AskReason;
use concierge_event::{Event, PermissionOutcome, TaskActivity, TaskEvent};

fn asked(n: u128, deleter: Option<&str>, outcome: PermissionOutcome) -> Event {
    Event::Activity(TaskActivity::PermissionAsked {
        task: task_id(n),
        call: Some("call-1".to_owned()),
        tool: "Bash".to_owned(),
        reason: AskReason::PermanentDelete,
        trigger: Some("rm -rf /tmp/x".to_owned()),
        deleter: deleter.map(str::to_owned),
        outcome,
        subagent: None,
    })
}

#[test]
fn only_deletes_allowed_for_the_rest_of_the_task_count_and_only_for_that_task() {
    let (_directory, mut store, _) = store();
    store
        .append_all([
            Event::Task(TaskEvent::Created(task(1))),
            Event::Task(TaskEvent::Created(task(2))),
            asked(1, Some("rm"), PermissionOutcome::AllowedForTask),
            asked(1, Some("find -delete"), PermissionOutcome::Allowed),
            asked(1, Some("shred"), PermissionOutcome::Denied),
            asked(1, Some("git clean"), PermissionOutcome::Withdrawn),
            asked(1, None, PermissionOutcome::AllowedForTask),
            asked(1, Some("rm"), PermissionOutcome::AllowedForTask),
            asked(
                2,
                Some("mcp__drive__delete_file"),
                PermissionOutcome::AllowedForTask,
            ),
        ])
        .unwrap();

    let reader = store.reader().unwrap();

    assert_eq!(
        reader.allowed_for_task(task_id(1)).unwrap(),
        BTreeSet::from(["rm".to_owned()])
    );
    assert_eq!(
        reader.allowed_for_task(task_id(2)).unwrap(),
        BTreeSet::from(["mcp__drive__delete_file".to_owned()])
    );
    assert_eq!(
        reader.allowed_for_task(task_id(3)).unwrap(),
        BTreeSet::new()
    );
}

#[test]
fn a_permission_prompt_shows_in_the_tasks_history() {
    let (_directory, mut store, _) = store();
    let prompt = asked(1, Some("rm"), PermissionOutcome::Denied);
    store
        .append_all([Event::Task(TaskEvent::Created(task(1))), prompt.clone()])
        .unwrap();

    let page = store
        .reader()
        .unwrap()
        .history(task_id(1), None, 10)
        .unwrap();

    assert_eq!(page.entries[0].event, prompt);
}
