//! What Concierge's events are about, as `ensemblr-event` names it.
//!
//! Concierge's envelope names one kind of thing, the Task an event belongs
//! to: the `task` column of the store's `events`, `Replicated::task` and
//! the wire's `task`. It is [`TASK`] here. Nothing on disk or on the wire
//! spells the kind; it is only what the shared crates call it.

use concierge_core::TaskId;
use ensemblr_event::{Subject, SubjectKind};

use crate::event::Event;

/// A Task, the one thing Concierge's envelope says an event is about.
pub const TASK: SubjectKind = SubjectKind::new("concierge/task");

/// `task` as a subject.
#[must_use]
pub const fn task(task: TaskId) -> Subject {
    Subject {
        kind: TASK,
        id: task.uuid(),
    }
}

/// What `event` is about: its Task, if it belongs to one (see
/// [`Event::task`]).
#[must_use]
pub fn of(event: &Event) -> Option<Subject> {
    event.task().map(task)
}
