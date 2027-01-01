//! Turns cut off by a crash: what the history says about them.
//!
//! The history doesn't record where a turn ends, so a turn that a dying
//! `claude` or a dying daemon cut short would end on tool calls without
//! results and nothing saying why. A `claude` that exits mid-turn is
//! handled by the Task's actor as it happens. For a daemon that dies, the
//! actor keeps a mark in the store's meta while the Task is at work, and
//! the next daemon finds the marks it left and records the cut-off turns
//! before any Task runs.

use std::collections::HashSet;

use concierge_core::TaskId;
use concierge_event::{Event, Hlc, TaskActivity};
use concierge_store::{Cursor, MAX_PAGE, Reader, Store, StoreError};

/// What a call the dying daemon left without a result returns.
const CUT_OFF_RESULT: &str = "Concierge stopped before this step finished.";

/// What the history says about a turn the dying daemon left unfinished,
/// while `agent` worked on it.
fn cut_off_notice(agent: &str) -> String {
    format!("Send a message to continue. Concierge stopped while {agent} was working.")
}

/// How many pages of a Task's history are searched for the calls its
/// cut-off turn left open, at most.
const MAX_PAGES: usize = 20;

/// What every meta key [`mark_key`] makes starts with.
const MARK_PREFIX: &str = "at-work:";

/// The meta key that marks `task` at work on this Machine. Its value is
/// when the work began: the reading of the history's clock, as
/// [`Hlc::to_packed`] spells it, of the last event before it. Empty, the key
/// is removed.
pub(crate) fn mark_key(task: TaskId) -> String {
    format!("{MARK_PREFIX}{task}")
}

/// Records the turns a daemon that died while they ran left unfinished.
///
/// It runs before any Task's actor does, when the store opens. Each Task
/// still marked at work gets a failed result for every call the work left
/// without one and a notice saying the turn was cut off, and its mark goes
/// in the same transaction, so this happens once. The Task itself reads
/// idle: nothing runs in it, and its next message resumes the session. A
/// mark whose Task is gone, or that names none, just goes.
///
/// `store` is the daemon's, just opened.
///
/// # Errors
///
/// Returns what reading the marks and Tasks, or appending, fails with.
pub(crate) fn recover_turns(store: &mut Store) -> Result<(), StoreError> {
    let marks = store.meta_with_prefix(MARK_PREFIX)?;
    if marks.is_empty() {
        return Ok(());
    }
    let reader = store.reader()?;
    let mut count = 0_usize;
    for (key, mark) in marks {
        let task = key
            .strip_prefix(MARK_PREFIX)
            .and_then(|task| task.parse::<TaskId>().ok());
        let events = if let Some(task) = task
            && let Some(summary) = reader.task(task)?
        {
            count += 1;
            let agent = summary.task.harness().agent();
            cut_off(&reader, task, began(&mark), agent)?
        } else {
            Vec::new()
        };
        store.append_with_meta(events, &[(key.as_str(), "")])?;
    }
    if count > 0 {
        tracing::info!(
            count,
            "recorded the turns the last daemon left unfinished as cut off"
        );
    }
    Ok(())
}

/// When the work a mark's value, `mark`, stands for began. A mark that
/// can't be read says it began some time; every page searched counts.
fn began(mark: &str) -> Hlc {
    mark.parse()
        .ok()
        .and_then(Hlc::from_packed)
        .unwrap_or(Hlc::ZERO)
}

/// What `task`'s history gets for the work that began after `since` and
/// that the dying daemon cut off: a failed result for each call it left open, in
/// the order they were made, then the notice.
fn cut_off(
    reader: &Reader,
    task: TaskId,
    since: Hlc,
    agent: &str,
) -> Result<Vec<Event>, StoreError> {
    let open = open_calls(reader, task, since)?;
    let results = open
        .into_iter()
        .map(|(call, subagent)| TaskActivity::ToolFinished {
            task,
            call,
            output: CUT_OFF_RESULT.to_owned(),
            failed: true,
            refused: false,
            subagent,
            cause: None,
        });
    let notice = TaskActivity::Notice {
        task,
        text: cut_off_notice(agent),
        remedy: None,
        cause: None,
    };
    Ok(results.chain([notice]).map(Event::from).collect())
}

/// The calls made in `task` after `since`, with their Subagents, that have
/// no result, oldest first. Questions answered stand for their call's
/// result. The event at `since` is the last one before the work, so its
/// call, if it is one, belongs to an earlier turn.
fn open_calls(
    reader: &Reader,
    task: TaskId,
    since: Hlc,
) -> Result<Vec<(String, Option<String>)>, StoreError> {
    let mut finished = HashSet::new();
    let mut open = Vec::new();
    let mut before: Option<Cursor> = None;
    for _ in 0..MAX_PAGES {
        let page = reader.history(task, before, MAX_PAGE)?;
        for recorded in page.entries {
            if recorded.at <= since {
                open.reverse();
                return Ok(open);
            }
            let Event::Activity(activity) = recorded.event else {
                continue;
            };
            match activity {
                TaskActivity::ToolFinished { call, .. }
                | TaskActivity::QuestionsAnswered {
                    call: Some(call), ..
                } => {
                    finished.insert(call);
                }
                TaskActivity::ToolCalled { call, subagent, .. } if !finished.contains(&call) => {
                    open.push((call, subagent));
                }
                _ => {}
            }
        }
        match page.older {
            Some(older) => before = Some(older),
            None => break,
        }
    }
    open.reverse();
    Ok(open)
}

#[cfg(test)]
mod tests {
    use concierge_core::{Access, AccessLevel, ApprovalMode, SessionId, Task, TaskId};
    use concierge_event::{Author, Event, TaskActivity, TaskEvent};
    use uuid::Uuid;

    use super::*;

    fn store() -> (tempfile::TempDir, Store) {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::open(directory.path().join("concierge.db")).unwrap();
        (directory, store)
    }

    fn create(store: &mut Store, n: u128) -> TaskId {
        let task = Task::new(
            TaskId::from_uuid(Uuid::from_u128(n)),
            SessionId::from_uuid(Uuid::from_u128(n + 100)),
            Access::new(AccessLevel::FullAccess),
            ApprovalMode::Auto,
        );
        let id = task.id();
        store.append(Event::Task(TaskEvent::Created(task))).unwrap();
        id
    }

    fn said(task: TaskId, text: &str) -> Event {
        Event::from(TaskActivity::Message {
            task,
            author: Author::User,
            text: text.to_owned(),
            attachments: Vec::new(),
            mentions: Vec::new(),
            subagent: None,
        })
    }

    fn called(task: TaskId, call: &str, subagent: Option<&str>) -> Event {
        Event::from(TaskActivity::ToolCalled {
            task,
            call: call.to_owned(),
            tool: "Bash".to_owned(),
            input: "{}".to_owned(),
            subagent: subagent.map(str::to_owned),
        })
    }

    fn finished(task: TaskId, call: &str) -> Event {
        Event::from(TaskActivity::ToolFinished {
            task,
            call: call.to_owned(),
            output: "done".to_owned(),
            failed: false,
            refused: false,
            subagent: None,
            cause: None,
        })
    }

    /// Marks `task` at work from now on, as its actor does.
    fn mark(store: &mut Store, task: TaskId) {
        let since = store
            .append(said(task, "go"))
            .unwrap()
            .at
            .to_packed()
            .to_string();
        store
            .append_with_meta([], &[(mark_key(task).as_str(), since.as_str())])
            .unwrap();
    }

    fn activities(store: &Store, task: TaskId) -> Vec<TaskActivity> {
        let mut entries = store
            .reader()
            .unwrap()
            .history(task, None, MAX_PAGE)
            .unwrap()
            .entries;
        entries.reverse();
        entries
            .into_iter()
            .filter_map(|recorded| match recorded.event {
                Event::Activity(activity) => Some(activity),
                _ => None,
            })
            .collect()
    }

    fn cut_off_result(task: TaskId, call: &str, subagent: Option<&str>) -> TaskActivity {
        TaskActivity::ToolFinished {
            task,
            call: call.to_owned(),
            output: CUT_OFF_RESULT.to_owned(),
            failed: true,
            refused: false,
            subagent: subagent.map(str::to_owned),
            cause: None,
        }
    }

    fn notice(task: TaskId) -> TaskActivity {
        TaskActivity::Notice {
            task,
            text: cut_off_notice("Claude"),
            remedy: None,
            cause: None,
        }
    }

    /// A call an earlier turn left open, as a stopped Subagent's is, is that
    /// turn's and stays as it is.
    #[test]
    fn a_turn_left_at_work_gets_its_open_calls_failed_and_a_notice() {
        let (_directory, mut store) = store();
        let task = create(&mut store, 1);
        store.append(called(task, "earlier", None)).unwrap();
        mark(&mut store, task);
        store
            .append_all([
                called(task, "done", None),
                finished(task, "done"),
                called(task, "agent", None),
                called(task, "inside", Some("agent")),
            ])
            .unwrap();

        recover_turns(&mut store).unwrap();

        let recorded = activities(&store, task);
        assert_eq!(
            recorded[recorded.len() - 3..],
            [
                cut_off_result(task, "agent", None),
                cut_off_result(task, "inside", Some("agent")),
                notice(task),
            ]
        );
        assert!(!recorded.contains(&cut_off_result(task, "earlier", None)));
        assert_eq!(store.meta(&mark_key(task)).unwrap(), None);
    }

    #[test]
    fn recovering_twice_records_the_cut_off_once() {
        let (_directory, mut store) = store();
        let task = create(&mut store, 1);
        mark(&mut store, task);
        store.append(called(task, "call", None)).unwrap();

        recover_turns(&mut store).unwrap();
        let once = activities(&store, task);
        recover_turns(&mut store).unwrap();

        assert_eq!(activities(&store, task), once);
        assert_eq!(
            once[once.len() - 2..],
            [cut_off_result(task, "call", None), notice(task)]
        );
    }

    #[test]
    fn a_task_that_was_not_at_work_is_left_alone() {
        let (_directory, mut store) = store();
        let task = create(&mut store, 1);
        store
            .append_all([said(task, "go"), called(task, "call", None)])
            .unwrap();
        let before = activities(&store, task);

        recover_turns(&mut store).unwrap();

        assert_eq!(activities(&store, task), before);
    }

    #[test]
    fn a_mark_whose_task_is_gone_is_cleared() {
        let (_directory, mut store) = store();
        let gone = mark_key(TaskId::from_uuid(Uuid::from_u128(9)));
        let unreadable = format!("{MARK_PREFIX}not a task");
        store
            .append_with_meta([], &[(gone.as_str(), "1"), (unreadable.as_str(), "1")])
            .unwrap();

        recover_turns(&mut store).unwrap();

        assert_eq!(store.meta_with_prefix(MARK_PREFIX).unwrap(), []);
    }

    #[test]
    fn every_task_marked_at_work_is_recovered() {
        let (_directory, mut store) = store();
        let first = create(&mut store, 1);
        let second = create(&mut store, 2);
        let idle = create(&mut store, 3);
        for task in [first, second] {
            mark(&mut store, task);
            store.append(called(task, "call", None)).unwrap();
        }
        store.append(called(idle, "call", None)).unwrap();

        recover_turns(&mut store).unwrap();

        for task in [first, second] {
            let recorded = activities(&store, task);
            assert_eq!(
                recorded[recorded.len() - 2..],
                [cut_off_result(task, "call", None), notice(task)]
            );
        }
        assert!(!activities(&store, idle).contains(&notice(idle)));
        assert_eq!(store.meta_with_prefix(MARK_PREFIX).unwrap(), []);
    }
}
