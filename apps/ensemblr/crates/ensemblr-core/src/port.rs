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
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn allocate(workspace: WorkspaceId, taken: &BTreeSet<u16>) -> Option<u16> {
    let _ = (workspace, taken);
    unimplemented!()
}
