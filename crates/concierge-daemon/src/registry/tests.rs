use std::io;

use concierge_core::{Access, AccessLevel, ApprovalMode, SessionId, Task, TaskId};
use concierge_event::{Event, TaskActivity, TaskEvent};
use concierge_store::{MAX_PAGE, Store};
use uuid::Uuid;

use super::{EXPLANATION_LENGTH, explain, load};
use crate::task::cut_off::{mark_key, recover_turns};

#[derive(Debug, thiserror::Error)]
#[error("couldn't run /usr/bin/claude")]
struct Run(#[source] io::Error);

#[test]
fn a_failed_claude_check_names_the_cause_too() {
    let error = Run(io::Error::new(io::ErrorKind::NotFound, "no such file"));

    assert_eq!(
        explain(&error),
        "couldn't run /usr/bin/claude: no such file"
    );
}

#[test]
fn a_long_explanation_is_cut() {
    let error = io::Error::other("x".repeat(EXPLANATION_LENGTH * 2));

    assert_eq!(explain(&error).chars().count(), EXPLANATION_LENGTH + 1);
}

#[test]
fn work_marked_before_a_loaded_task_records_anything_leaves_earlier_calls_alone() {
    let directory = tempfile::tempdir().unwrap();
    let mut store = Store::open(directory.path().join("concierge.db")).unwrap();
    let task = Task::new(
        TaskId::from_uuid(Uuid::from_u128(1)),
        SessionId::from_uuid(Uuid::from_u128(2)),
        Access::new(AccessLevel::FullAccess),
        ApprovalMode::Auto,
    );
    let id = task.id();
    let called = |call: &str| {
        Event::from(TaskActivity::ToolCalled {
            task: id,
            call: call.to_owned(),
            tool: "Bash".to_owned(),
            input: "{}".to_owned(),
            subagent: None,
        })
    };
    store.append(TaskEvent::Created(task).into()).unwrap();
    // A call an earlier turn left open, as a stopped Subagent's is.
    store.append(called("earlier")).unwrap();
    let initial = load(&store.reader().unwrap(), id).unwrap().unwrap();
    // The actor marks the Task at work before it records anything, as
    // it does for a turn that doesn't begin with a message of its own.
    let since = initial.last_at.to_packed().to_string();
    store
        .append_with_meta([], &[(mark_key(id).as_str(), since.as_str())])
        .unwrap();
    store.append(called("now")).unwrap();

    recover_turns(&mut store).unwrap();

    let failed: Vec<String> = store
        .reader()
        .unwrap()
        .history(id, None, MAX_PAGE)
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|recorded| match recorded.event {
            Event::Activity(TaskActivity::ToolFinished { call, .. }) => Some(call),
            _ => None,
        })
        .collect();
    assert_eq!(failed, ["now"]);
}
