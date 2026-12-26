//! Machines (ADR 0065).

use crate::MachineId;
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
