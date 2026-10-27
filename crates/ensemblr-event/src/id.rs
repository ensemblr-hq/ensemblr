//! How an event is identified across every Machine.

use std::fmt;

use ensemblr_base::MachineId;

/// Identifies one event across every Machine: the Machine that wrote it and
/// its place in that Machine's own numbering, which starts at 1 and has no
/// gaps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EventId {
    /// The Machine that wrote the event.
    pub machine: MachineId,
    /// The event's number among the events that Machine wrote.
    pub sequence: u64,
}

impl fmt::Display for EventId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{}", self.machine, self.sequence)
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_base::MachineId;
    use uuid::Uuid;

    use super::EventId;

    #[test]
    fn an_event_id_reads_as_its_machine_and_number() {
        let id = EventId {
            machine: MachineId::from_uuid(Uuid::from_u128(1)),
            sequence: 7,
        };

        assert_eq!(id.to_string(), "00000000-0000-0000-0000-000000000001#7");
    }
}
