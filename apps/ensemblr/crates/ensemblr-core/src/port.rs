//! `ENSEMBLR_PORT`: one port per Workspace, chosen from its id, stored, and
//! never shared with a sibling (the guide's "Reserved variables"). The
//! range comes from the Channel's port range variable when it is set
//! (ADR 0196).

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

/// `workspace`'s port: the one its id points at in `ports`, or the next
/// free one after it, wrapping. `None` when all of them are `taken`.
#[must_use]
pub fn allocate(
    workspace: WorkspaceId,
    ports: &RangeInclusive<u16>,
    taken: &BTreeSet<u16>,
) -> Option<u16> {
    // In u32: a range as wide as 1-65535 overflows u16 on the way.
    let first = u32::from(*ports.start());
    let count = u32::from(*ports.end()).checked_sub(first)? + 1;
    let offset = u32::try_from(workspace.uuid().as_u128() % u128::from(count)).ok()?;
    (0..count)
        .filter_map(|step| u16::try_from(first + (offset + step) % count).ok())
        .find(|port| !taken.contains(port))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ffi::OsStr;

    use super::{InvalidRange, PORTS, allocate, ports_from};
    use crate::WorkspaceId;

    /// Its id ends in 0x3e7, 999: the last port of the range.
    fn last() -> WorkspaceId {
        "00000000-0000-0000-0000-0000000003e7".parse().unwrap()
    }

    #[test]
    fn a_workspace_gets_the_port_its_id_points_at_every_time() {
        let id: WorkspaceId = "00000000-0000-0000-0000-00000000002a".parse().unwrap();

        assert_eq!(allocate(id, &PORTS, &BTreeSet::new()), Some(41042));
        assert_eq!(allocate(id, &PORTS, &BTreeSet::new()), Some(41042));
    }

    #[test]
    fn a_taken_port_is_skipped() {
        let taken = BTreeSet::from([41000]);
        let id: WorkspaceId = "00000000-0000-0000-0000-000000000000".parse().unwrap();

        assert_eq!(allocate(id, &PORTS, &taken), Some(41001));
    }

    #[test]
    fn the_search_wraps_past_the_end_of_the_range() {
        let taken = BTreeSet::from([41999]);

        assert_eq!(allocate(last(), &PORTS, &taken), Some(41000));
    }

    #[test]
    fn no_port_is_left_when_every_one_is_taken() {
        let taken: BTreeSet<u16> = PORTS.collect();

        assert_eq!(allocate(last(), &PORTS, &taken), None);
    }

    #[test]
    fn a_workspace_gets_its_port_from_the_range_it_is_given() {
        let id: WorkspaceId = "00000000-0000-0000-0000-00000000002a".parse().unwrap();

        // 42 % 10 points at the third port of 8000-8009.
        assert_eq!(allocate(id, &(8000..=8009), &BTreeSet::new()), Some(8002));
    }

    #[test]
    fn the_widest_range_wraps_to_its_first_port() {
        // 0xfffe % 65535 is 65534: the last port of 1-65535.
        let id: WorkspaceId = "00000000-0000-0000-0000-00000000fffe".parse().unwrap();
        let taken = BTreeSet::from([65535]);

        assert_eq!(allocate(id, &(1..=65535), &taken), Some(1));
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
