//! `ENSEMBLR_PORT`: the first of a block of [`BLOCK`] ports per Workspace,
//! chosen from its id, stored, and never shared with a sibling (the
//! guide's "Reserved variables", ADR 0236). The range comes from the
//! Channel's port range variable when it is set (ADR 0196).

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::ops::RangeInclusive;

use crate::id::WorkspaceId;

/// The ports Workspaces get unless the port range variable says otherwise.
pub const PORTS: RangeInclusive<u16> = 41000..=41999;

/// How many ports a Workspace holds: `ENSEMBLR_PORT` and the nine after
/// it, so a second and third dev server bind `ENSEMBLR_PORT + 1` and `+ 2`
/// without meeting a sibling's (ADR 0236).
pub const BLOCK: u16 = 10;

/// A port range variable that doesn't read as `FROM-TO`, or holds fewer
/// than [`BLOCK`] ports.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{value:?} isn't a port range of at least ten ports, such as 41000-41999")]
pub struct InvalidRange {
    /// The value it holds.
    pub value: OsString,
}

/// The ports Workspaces get, from the port range variable's `value`:
/// [`PORTS`] when it is unset or empty, else `FROM-TO`, both ends included,
/// neither 0, and at least [`BLOCK`] ports wide, such as `41000-41999`.
///
/// # Errors
///
/// [`InvalidRange`] when it is set to anything else.
pub fn ports_from(value: Option<&OsStr>) -> Result<RangeInclusive<u16>, InvalidRange> {
    let Some(value) = value.filter(|value| !value.is_empty()) else {
        return Ok(PORTS);
    };
    value
        .to_str()
        .and_then(|text| {
            let (from, to) = text.split_once('-')?;
            let from: u16 = from.trim().parse().ok()?;
            let to: u16 = to.trim().parse().ok()?;
            (from > 0 && to.checked_sub(from)? >= BLOCK - 1).then_some(from..=to)
        })
        .ok_or_else(|| InvalidRange {
            value: value.to_owned(),
        })
}

/// `workspace`'s port: the first of the block of [`BLOCK`] ports its id
/// points at in `ports`, or of the next free block after it, wrapping.
///
/// The range splits into whole blocks from its first port, and ports left
/// over past the last whole block go unused. Each port of `taken` holds
/// the [`BLOCK`] ports from it, so a port allocated before blocks, at any
/// offset, keeps its nine neighbours too. When no block is free, which
/// only ports from before blocks can cause, it falls back to a single port
/// no other Workspace holds, whose neighbours may then be a sibling's; only
/// a port with [`BLOCK`] - 1 ports after it still in `ports` is considered,
/// so `ENSEMBLR_PORT` + 1 to + 9 never leave the range. The arithmetic is in `u32` because a range as wide as 1-65535 overflows
/// `u16` on the way.
///
/// Returns `None` when no port is left.
#[must_use]
pub fn allocate(
    workspace: WorkspaceId,
    ports: &RangeInclusive<u16>,
    taken: &BTreeSet<u16>,
) -> Option<u16> {
    let first = u32::from(*ports.start());
    let count = u32::from(*ports.end()).checked_sub(first)? + 1;
    let size = u32::from(BLOCK);
    search(workspace, first, count / size, size, |start| {
        free(start, BLOCK - 1, taken)
    })
    .or_else(|| {
        let singles = count.saturating_sub(size - 1);
        search(workspace, first, singles, 1, |port| free(port, 0, taken))
    })
}

/// The first of `slots` slots of `size` ports from `first` that `fits`,
/// starting at the one `workspace`'s id points at and wrapping; `None`
/// when there are no slots or none fits.
fn search(
    workspace: WorkspaceId,
    first: u32,
    slots: u32,
    size: u32,
    fits: impl Fn(u16) -> bool,
) -> Option<u16> {
    let offset = u32::try_from(workspace.uuid().as_u128() % u128::from(slots.max(1))).ok()?;
    (0..slots)
        .filter_map(|step| u16::try_from(first + ((offset + step) % slots) * size).ok())
        .find(|&start| fits(start))
}

/// Whether the ports from `start` to `start + above` meet none that a port
/// of `taken` holds: no taken port lies from `BLOCK - 1` below `start` to
/// `above` past it.
fn free(start: u16, above: u16, taken: &BTreeSet<u16>) -> bool {
    taken
        .range(start.saturating_sub(BLOCK - 1)..=start.saturating_add(above))
        .next()
        .is_none()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::OsStr;

    use super::{InvalidRange, PORTS, allocate, ports_from};
    use crate::WorkspaceId;

    /// A Workspace whose id ends in `n`.
    fn id(n: u16) -> WorkspaceId {
        format!("00000000-0000-0000-0000-{n:012x}").parse().unwrap()
    }

    #[test]
    fn a_workspace_gets_the_block_its_id_points_at_every_time() {
        assert_eq!(allocate(id(42), &PORTS, &BTreeSet::new()), Some(41420));
        assert_eq!(allocate(id(42), &PORTS, &BTreeSet::new()), Some(41420));
    }

    #[test]
    fn a_block_holding_a_taken_port_is_skipped() {
        let taken = BTreeSet::from([41000]);

        assert_eq!(allocate(id(0), &PORTS, &taken), Some(41010));
    }

    #[test]
    fn a_port_taken_before_blocks_keeps_its_nine_neighbours() {
        let taken = BTreeSet::from([41005]);

        assert_eq!(allocate(id(0), &PORTS, &taken), Some(41020));
    }

    #[test]
    fn the_search_wraps_past_the_end_of_the_range() {
        let taken = BTreeSet::from([41990]);

        assert_eq!(allocate(id(99), &PORTS, &taken), Some(41000));
    }

    #[test]
    fn no_port_is_left_when_every_block_is_taken() {
        let taken: BTreeSet<u16> = PORTS.step_by(10).collect();

        assert_eq!(allocate(id(99), &PORTS, &taken), None);
    }

    #[test]
    fn a_workspace_gets_its_block_from_the_range_it_is_given() {
        assert_eq!(
            allocate(id(1), &(8000..=8019), &BTreeSet::new()),
            Some(8010)
        );
        assert_eq!(
            allocate(id(42), &(8000..=8009), &BTreeSet::new()),
            Some(8000)
        );
    }

    #[test]
    fn with_no_block_free_a_port_no_one_holds_is_given() {
        let taken = BTreeSet::from([41005, 41013]);

        assert_eq!(allocate(id(0), &(41000..=41019), &taken), Some(41000));
    }

    #[test]
    fn a_single_port_fallback_keeps_its_nine_successors_in_the_range() {
        let taken: BTreeSet<u16> = (8000..=8004).collect();

        assert_eq!(allocate(id(0), &(8000..=8019), &taken), None);
    }

    #[test]
    fn the_widest_range_wraps_to_its_first_block() {
        let taken = BTreeSet::from([65525]);

        assert_eq!(
            allocate(id(6552), &(1..=65535), &BTreeSet::new()),
            Some(65521)
        );
        assert_eq!(allocate(id(6552), &(1..=65535), &taken), Some(1));
    }

    #[test]
    fn an_unset_or_empty_range_is_the_default_one() {
        assert_eq!(ports_from(None), Ok(PORTS));
        assert_eq!(ports_from(Some(OsStr::new(""))), Ok(PORTS));
    }

    #[test]
    fn a_range_reads_as_from_and_to_both_included() {
        assert_eq!(
            ports_from(Some(OsStr::new("50000-50099"))),
            Ok(50000..=50099)
        );
        assert_eq!(
            ports_from(Some(OsStr::new(" 8080 - 8089 "))),
            Ok(8080..=8089)
        );
    }

    #[test]
    fn a_range_that_does_not_read_is_refused() {
        for value in [
            "50000",
            "8000-8008",
            "8080-8080",
            "50099-50000",
            "0-100",
            "50000-70000",
            "50000..50099",
            "a-b",
            "-",
        ] {
            assert_eq!(
                ports_from(Some(OsStr::new(value))),
                Err(InvalidRange {
                    value: value.into()
                }),
                "{value}"
            );
        }
    }
}
