//! Who sent a message, in a Task shared between Accounts (ADR 0066): a
//! user's message another Account's Machine wrote is named by that
//! Account's address.

use std::collections::HashMap;

use concierge_core::MachineId;
use concierge_event::Recorded;
use concierge_protocol::{Author, Entry, EntryKind};
use concierge_store::SharingAccount;

/// The address of each other Account's Machine whose events this log holds.
/// This Account's own Machines aren't in it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Senders(HashMap<MachineId, String>);

impl Senders {
    /// The Machines `machines` names, as the store lists them.
    pub(crate) fn of(machines: Vec<(MachineId, SharingAccount)>) -> Self {
        Self(
            machines
                .into_iter()
                .map(|(machine, account)| (machine, account.email.as_str().to_owned()))
                .collect(),
        )
    }

    /// Whether `machine` is another Account's.
    pub(crate) fn is_other(&self, machine: MachineId) -> bool {
        self.0.contains_key(&machine)
    }

    /// `entry`, from `recorded`, with its sender named when it is a user's
    /// message another Account's Machine wrote.
    pub(crate) fn name(&self, mut entry: Entry, recorded: &Recorded) -> Entry {
        if let EntryKind::Message {
            author: Author::User,
            sender,
            ..
        } = &mut entry.kind
        {
            *sender = self.0.get(&recorded.id.machine).cloned();
        }
        entry
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use concierge_core::{MachineId, TaskId};
    use concierge_event::{Author, Event, EventId, Hlc, Recorded, TaskActivity};
    use concierge_protocol::EntryKind;
    use uuid::Uuid;

    use super::Senders;
    use crate::task::outputs::Roots;
    use crate::task::record;

    fn message(machine: MachineId, author: Author) -> Recorded {
        Recorded {
            id: EventId {
                machine,
                sequence: 1,
            },
            at: Hlc::new(1_700_000_000_000, 0),
            event: Event::Activity(TaskActivity::Message {
                task: TaskId::from_uuid(Uuid::from_u128(1)),
                author,
                text: "hello".to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                subagent: None,
            }),
        }
    }

    fn sender(senders: &Senders, recorded: &Recorded) -> Option<String> {
        let entry = record::entry(recorded, None, &Roots::default()).unwrap();
        match senders.name(entry, recorded).kind {
            EntryKind::Message { sender, .. } => sender,
            other => panic!("not a message: {other:?}"),
        }
    }

    fn senders(machine: MachineId) -> Senders {
        Senders(HashMap::from([(machine, "bo@example.com".to_owned())]))
    }

    #[test]
    fn a_message_another_accounts_machine_wrote_names_that_account() {
        let theirs = MachineId::from_uuid(Uuid::from_u128(9));
        let senders = senders(theirs);

        assert_eq!(
            sender(&senders, &message(theirs, Author::User)).as_deref(),
            Some("bo@example.com")
        );
    }

    #[test]
    fn this_accounts_messages_and_claudes_name_nobody() {
        let theirs = MachineId::from_uuid(Uuid::from_u128(9));
        let ours = MachineId::from_uuid(Uuid::from_u128(2));
        let senders = senders(theirs);

        assert_eq!(sender(&senders, &message(ours, Author::User)), None);
        assert_eq!(sender(&senders, &message(theirs, Author::Claude)), None);
    }
}
