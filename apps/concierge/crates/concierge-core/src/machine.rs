//! Machines (ADR 0065).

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

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::Machine;
    use crate::id::MachineId;
    use crate::name::Name;

    const MAC: MachineId = MachineId::from_uuid(Uuid::from_u128(1));

    #[test]
    fn a_machine_has_an_id_and_a_name() {
        let machine = Machine::new(MAC, Name::new("Studio").unwrap());

        assert_eq!(machine.id(), MAC);
        assert_eq!(machine.name().as_str(), "Studio");
    }
}
