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

/// A port range variable that doesn't read as `FROM-TO`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{value:?} isn't a port range such as 41000-41999")]
pub struct InvalidRange {
    /// The value it holds.
    pub value: OsString,
}

/// The ports Workspaces get, from the port range variable's `value`:
/// [`PORTS`] when it is unset or empty, else `FROM-TO`, both ends included
/// and neither 0, such as `41000-41999`.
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
            (from > 0 && from <= to).then_some(from..=to)
        })
        .ok_or_else(|| InvalidRange {
            value: value.to_owned(),
        })
}

/// How many ports a Workspace holds: `ENSEMBLR_PORT` and the nine after
/// it, so a second and third dev server bind `ENSEMBLR_PORT + 1` and `+ 2`
/// without meeting a sibling's (ADR 0236).
pub const BLOCK: u16 = 10;

/// `workspace`'s port: the first of the block of [`BLOCK`] ports its id
/// points at in `ports`, or of the next free block after it, wrapping.
///
/// The range splits into whole blocks from its first port; a range
/// narrower than [`BLOCK`] is one block, and ports left over past the last
/// whole block go unused. Each port of `taken` holds the block it starts,
/// so a port allocated before blocks, at any offset, keeps its nine
/// neighbours too. The arithmetic is in `u32` because a range as wide as
/// 1-65535 overflows `u16` on the way.
///
/// Returns `None` when every block meets a `taken` one.
#[must_use]
pub fn allocate(
    workspace: WorkspaceId,
    ports: &RangeInclusive<u16>,
    taken: &BTreeSet<u16>,
) -> Option<u16> {
    let first = u32::from(*ports.start());
    let count = u32::from(*ports.end()).checked_sub(first)? + 1;
    let size = count.min(u32::from(BLOCK));
    let blocks = count / size;
    let offset = u32::try_from(workspace.uuid().as_u128() % u128::from(blocks)).ok()?;
    (0..blocks)
        .filter_map(|step| u16::try_from(first + ((offset + step) % blocks) * size).ok())
        .find(|&start| free(start, size, taken))
}

/// Whether the block of `size` ports from `start` meets no block a port
/// of `taken` starts: no taken port lies within `size - 1` below it or
/// inside it.
fn free(start: u16, size: u32, taken: &BTreeSet<u16>) -> bool {
    let reach = u16::try_from(size - 1).unwrap_or(u16::MAX);
    taken
        .range(start.saturating_sub(reach)..=start.saturating_add(reach))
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
    fn a_range_narrower_than_a_block_is_one_block() {
        let range = 8000..=8004;

        assert_eq!(allocate(id(3), &range, &BTreeSet::new()), Some(8000));
        assert_eq!(allocate(id(3), &range, &BTreeSet::from([8003])), None);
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
            ports_from(Some(OsStr::new(" 8080 - 8080 "))),
            Ok(8080..=8080)
        );
    }

    #[test]
    fn a_range_that_does_not_read_is_refused() {
        for value in [
            "50000",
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
