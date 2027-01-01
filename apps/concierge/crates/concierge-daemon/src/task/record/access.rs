//! What a change of a Task's Access says in its history.
//!
//! The log records the Access level and Grants a Task has after each
//! change, not what the user changed. The history tells the two apart by
//! the Access the Task had just before, so switching Computer use on reads
//! as that, not as a change to the Access level the Task already had.

use concierge_core::{Access, Grant, TaskId};
use concierge_event::{Event, Recorded, TaskEvent};
use concierge_protocol::EntryKind;
use concierge_store::{Cursor, Reader, StoreError};

/// Where each of `recorded` sits in the log when it changes the Task's
/// Access, `None` for the rest: what [`accesses_before`] looks up.
pub(crate) fn changes(recorded: &[Recorded]) -> Vec<Option<Cursor>> {
    recorded
        .iter()
        .map(|recorded| {
            matches!(recorded.event, Event::Task(TaskEvent::AccessChanged { .. })).then_some(
                Cursor {
                    at: recorded.at,
                    id: recorded.id,
                },
            )
        })
        .collect()
}

/// The Task's Access just before each change in `changes`, in the same
/// order: `None` where there is no change, and where the store holds
/// nothing earlier.
///
/// # Errors
///
/// What the store fails with.
pub(crate) fn accesses_before(
    reader: &Reader,
    task: TaskId,
    changes: &[Option<Cursor>],
) -> Result<Vec<Option<Access>>, StoreError> {
    changes
        .iter()
        .map(|change| match change {
            Some(cursor) => reader.access_before(task, *cursor),
            None => Ok(None),
        })
        .collect()
}

/// What a change to `access` says, given `before`, the Access the Task had
/// just before it: the Grants switched on and off when only they changed,
/// the Access level otherwise. A change from an Access the store doesn't
/// hold says the level, as does one that changed nothing.
pub(crate) fn entry_kind(access: Access, before: Option<Access>) -> EntryKind {
    match before {
        Some(before) if before.level() == access.level() && before.grants() != access.grants() => {
            EntryKind::GrantsChanged {
                switched_on: added(before, access),
                switched_off: added(access, before),
            }
        }
        _ => EntryKind::AccessChanged {
            access: access.level(),
            grants: access.grants().iter().collect(),
        },
    }
}

/// The Grants `to` holds that `from` doesn't.
fn added(from: Access, to: Access) -> Vec<Grant> {
    to.grants()
        .iter()
        .filter(|grant| !from.grants().contains(*grant))
        .collect()
}

#[cfg(test)]
mod tests {
    use concierge_core::{Access, AccessLevel, Grant, MachineId, TaskId};
    use concierge_event::{Event, EventId, Hlc, Recorded, TaskActivity, TaskEvent};
    use concierge_protocol::EntryKind;

    use super::{changes, entry_kind};

    fn full() -> Access {
        Access::new(AccessLevel::FullAccess)
    }

    fn with(access: Access, grants: &[Grant]) -> Access {
        grants
            .iter()
            .try_fold(access, |access, grant| access.with_grant(*grant))
            .unwrap()
    }

    #[test]
    fn switching_a_grant_on_says_so_and_not_that_the_level_changed() {
        let kind = entry_kind(with(full(), &[Grant::ComputerUse]), Some(full()));

        assert_eq!(
            kind,
            EntryKind::GrantsChanged {
                switched_on: vec![Grant::ComputerUse],
                switched_off: Vec::new(),
            }
        );
    }

    #[test]
    fn switching_a_grant_off_says_so() {
        let before = with(full(), &[Grant::BrowserControl, Grant::ComputerUse]);

        let kind = entry_kind(with(full(), &[Grant::BrowserControl]), Some(before));

        assert_eq!(
            kind,
            EntryKind::GrantsChanged {
                switched_on: Vec::new(),
                switched_off: vec![Grant::ComputerUse],
            }
        );
    }

    #[test]
    fn a_new_level_says_the_level_whatever_happened_to_the_grants() {
        let lowered = entry_kind(
            Access::new(AccessLevel::HomeAccess),
            Some(with(full(), &[Grant::ComputerUse])),
        );
        let raised = entry_kind(
            with(full(), &[Grant::BrowserControl]),
            Some(with(
                Access::new(AccessLevel::FolderAccess),
                &[Grant::BrowserControl],
            )),
        );

        assert_eq!(
            lowered,
            EntryKind::AccessChanged {
                access: AccessLevel::HomeAccess,
                grants: Vec::new(),
            }
        );
        assert_eq!(
            raised,
            EntryKind::AccessChanged {
                access: AccessLevel::FullAccess,
                grants: vec![Grant::BrowserControl],
            }
        );
    }

    #[test]
    fn a_change_from_an_unknown_access_or_to_the_same_one_says_the_level() {
        let access = with(full(), &[Grant::ComputerUse]);
        let level = EntryKind::AccessChanged {
            access: AccessLevel::FullAccess,
            grants: vec![Grant::ComputerUse],
        };

        assert_eq!(entry_kind(access, None), level);
        assert_eq!(entry_kind(access, Some(access)), level);
    }

    #[test]
    fn only_access_changes_are_looked_up() {
        let task: TaskId = "0190f0e2-6c1e-7b1a-9f00-000000000001".parse().unwrap();
        let machine: MachineId = "0190f0e2-6c1e-7b1a-9f00-0000000000aa".parse().unwrap();
        let recorded = |sequence: u64, event: Event| Recorded {
            id: EventId { machine, sequence },
            at: Hlc::new(1_700_000_000_000 + sequence, 0),
            event,
        };
        let notice = recorded(
            1,
            Event::Activity(TaskActivity::Notice {
                task,
                text: "Hello".to_owned(),
                remedy: None,
                cause: None,
            }),
        );
        let change = recorded(
            2,
            Event::Task(TaskEvent::AccessChanged {
                task,
                access: full(),
            }),
        );

        let looked_up = changes(&[notice, change.clone()]);

        assert_eq!(looked_up.len(), 2);
        assert_eq!(looked_up[0], None);
        assert_eq!(looked_up[1].map(|cursor| cursor.id), Some(change.id));
    }
}
