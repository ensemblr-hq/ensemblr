//! Machines and the Pairings between them (ADR 0009).

use std::error::Error;
use std::fmt;

use crate::id::MachineId;
use crate::name::Name;

/// One computer running Concierge.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Machine {
    id: MachineId,
    name: Name,
}

impl Machine {
    /// The Machine `id`, called `name`.
    #[must_use]
    pub const fn new(id: MachineId, name: Name) -> Self {
        Self { id, name }
    }

    /// The Machine's id.
    #[must_use]
    pub const fn id(&self) -> MachineId {
        self.id
    }

    /// What the user calls the Machine.
    #[must_use]
    pub const fn name(&self) -> &Name {
        &self.name
    }
}

/// Two Machines that trust each other and sync.
///
/// It doesn't matter which Machine started the Pairing: the Pairing of `a`
/// with `b` equals the Pairing of `b` with `a`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pairing {
    lower: MachineId,
    higher: MachineId,
}

impl Pairing {
    /// The Pairing of `a` and `b`.
    ///
    /// # Errors
    ///
    /// [`PairingWithItself`] when `a` and `b` are the same Machine.
    pub fn new(a: MachineId, b: MachineId) -> Result<Self, PairingWithItself> {
        match a.cmp(&b) {
            std::cmp::Ordering::Less => Ok(Self {
                lower: a,
                higher: b,
            }),
            std::cmp::Ordering::Greater => Ok(Self {
                lower: b,
                higher: a,
            }),
            std::cmp::Ordering::Equal => Err(PairingWithItself(a)),
        }
    }

    /// Both Machines, in a fixed order.
    #[must_use]
    pub const fn machines(self) -> [MachineId; 2] {
        [self.lower, self.higher]
    }

    /// Whether `machine` is one of the two.
    #[must_use]
    pub fn includes(self, machine: MachineId) -> bool {
        machine == self.lower || machine == self.higher
    }

    /// The Machine that `machine` is paired with, or `None` when `machine`
    /// isn't in this Pairing.
    #[must_use]
    pub fn other(self, machine: MachineId) -> Option<MachineId> {
        if machine == self.lower {
            Some(self.higher)
        } else if machine == self.higher {
            Some(self.lower)
        } else {
            None
        }
    }
}

/// A Pairing refused because both sides were the same Machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairingWithItself(pub MachineId);

impl fmt::Display for PairingWithItself {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "machine {} can't pair with itself", self.0)
    }
}

impl Error for PairingWithItself {}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::{Machine, Pairing, PairingWithItself};
    use crate::id::MachineId;
    use crate::name::Name;

    const MAC: MachineId = MachineId::from_uuid(Uuid::from_u128(1));
    const LINUX: MachineId = MachineId::from_uuid(Uuid::from_u128(2));
    const OTHER: MachineId = MachineId::from_uuid(Uuid::from_u128(3));

    #[test]
    fn a_machine_has_an_id_and_a_name() {
        let machine = Machine::new(MAC, Name::new("Studio").unwrap());

        assert_eq!(machine.id(), MAC);
        assert_eq!(machine.name().as_str(), "Studio");
    }

    #[test]
    fn a_pairing_is_the_same_whichever_machine_starts_it() {
        assert_eq!(Pairing::new(MAC, LINUX), Pairing::new(LINUX, MAC));
    }

    #[test]
    fn a_machine_cannot_pair_with_itself() {
        assert_eq!(Pairing::new(MAC, MAC), Err(PairingWithItself(MAC)));
    }

    #[test]
    fn each_side_of_a_pairing_finds_the_other() {
        let pairing = Pairing::new(LINUX, MAC).unwrap();

        assert_eq!(pairing.other(MAC), Some(LINUX));
        assert_eq!(pairing.other(LINUX), Some(MAC));
        assert_eq!(pairing.other(OTHER), None);
        assert!(pairing.includes(MAC));
        assert!(!pairing.includes(OTHER));
    }
}
