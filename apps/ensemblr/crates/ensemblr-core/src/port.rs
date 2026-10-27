//! `ENSEMBLR_PORT`: one port per Workspace, chosen from its id, stored, and
//! never shared with a sibling (the guide's "Reserved variables").

use std::collections::BTreeSet;
use std::ops::RangeInclusive;

use crate::id::WorkspaceId;

/// The ports Workspaces get.
pub const PORTS: RangeInclusive<u16> = 41000..=41999;

/// `workspace`'s port: the one its id points at in [`PORTS`], or the next
/// free one after it, wrapping. `None` when all of them are `taken`.
#[must_use]
pub fn allocate(workspace: WorkspaceId, taken: &BTreeSet<u16>) -> Option<u16> {
    let first = *PORTS.start();
    let count = PORTS.end() - first + 1;
    let offset = u16::try_from(workspace.uuid().as_u128() % u128::from(count)).ok()?;
    (0..count)
        .map(|step| first + (offset + step) % count)
        .find(|port| !taken.contains(port))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{PORTS, allocate};
    use crate::WorkspaceId;

    /// Its id ends in 0x3e7, 999: the last port of the range.
    fn last() -> WorkspaceId {
        "00000000-0000-0000-0000-0000000003e7".parse().unwrap()
    }

    #[test]
    fn a_workspace_gets_the_port_its_id_points_at_every_time() {
        let id: WorkspaceId = "00000000-0000-0000-0000-00000000002a".parse().unwrap();

        assert_eq!(allocate(id, &BTreeSet::new()), Some(41042));
        assert_eq!(allocate(id, &BTreeSet::new()), Some(41042));
    }

    #[test]
    fn a_taken_port_is_skipped() {
        let taken = BTreeSet::from([41000]);
        let id: WorkspaceId = "00000000-0000-0000-0000-000000000000".parse().unwrap();

        assert_eq!(allocate(id, &taken), Some(41001));
    }

    #[test]
    fn the_search_wraps_past_the_end_of_the_range() {
        let taken = BTreeSet::from([41999]);

        assert_eq!(allocate(last(), &taken), Some(41000));
    }

    #[test]
    fn no_port_is_left_when_every_one_is_taken() {
        let taken: BTreeSet<u16> = PORTS.collect();

        assert_eq!(allocate(last(), &taken), None);
    }
}
