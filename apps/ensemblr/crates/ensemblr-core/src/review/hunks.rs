//! A diff's hunks, as the daemon sends them, and the map from old lines to
//! new ones that relocates a Review comment across an edit (Builder A).

use std::ops::Range;

use serde::{Deserialize, Serialize};

/// One hunk: lines `old` of the old side became lines `new` of the new.
/// Line numbers are 0-based and half-open; either range may be empty (a
/// pure insertion or deletion), at the position it happened.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HunkSpan {
    /// The old side's lines.
    pub old: Range<u32>,
    /// The new side's lines.
    pub new: Range<u32>,
}

/// Where an old line went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mapped {
    /// It is unchanged, at this new line.
    Line(u32),
    /// It is inside the hunk with this index, which changed it.
    InHunk(u32),
}

/// Old lines to new ones across one diff, from its hunks in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LineMap {
    hunks: Vec<HunkSpan>,
}

impl LineMap {
    /// The map `hunks` make; they are in order and don't overlap.
    #[must_use]
    pub fn from_hunks(hunks: &[HunkSpan]) -> Self {
        Self {
            hunks: hunks.to_vec(),
        }
    }

    /// Where the old side's line `old` went.
    #[must_use]
    pub fn map(&self, old: u32) -> Mapped {
        // Hunks ending at or before `old` (an insertion at `old` included)
        // come before it.
        let before = self.hunks.partition_point(|hunk| hunk.old.end <= old);
        if let Some(hunk) = self.hunks.get(before)
            && hunk.old.contains(&old)
        {
            return Mapped::InHunk(u32::try_from(before).unwrap_or(u32::MAX));
        }
        Mapped::Line(
            match before.checked_sub(1).and_then(|last| self.hunks.get(last)) {
                Some(hunk) => (old - hunk.old.end).saturating_add(hunk.new.end),
                None => old,
            },
        )
    }

    /// The hunk with index `index`.
    #[must_use]
    pub fn hunk(&self, index: u32) -> Option<&HunkSpan> {
        self.hunks.get(usize::try_from(index).ok()?)
    }
}

#[cfg(test)]
mod tests {
    use super::{HunkSpan, LineMap, Mapped};

    fn map(hunks: &[(std::ops::Range<u32>, std::ops::Range<u32>)]) -> LineMap {
        let hunks: Vec<HunkSpan> = hunks
            .iter()
            .map(|(old, new)| HunkSpan {
                old: old.clone(),
                new: new.clone(),
            })
            .collect();
        LineMap::from_hunks(&hunks)
    }

    #[test]
    fn lines_outside_hunks_shift_by_what_came_before_them() {
        // Two lines inserted before old line 2, old lines 5..7 replaced by
        // one, old line 9 deleted.
        let map = map(&[(2..2, 2..4), (5..7, 7..8), (9..10, 10..10)]);

        assert_eq!(map.map(0), Mapped::Line(0));
        assert_eq!(map.map(1), Mapped::Line(1));
        assert_eq!(map.map(2), Mapped::Line(4), "an insertion pushes it down");
        assert_eq!(map.map(4), Mapped::Line(6));
        assert_eq!(map.map(5), Mapped::InHunk(1));
        assert_eq!(map.map(6), Mapped::InHunk(1));
        assert_eq!(map.map(7), Mapped::Line(8));
        assert_eq!(map.map(9), Mapped::InHunk(2));
        assert_eq!(map.map(10), Mapped::Line(10));
        assert_eq!(
            map.hunk(1),
            Some(&HunkSpan {
                old: 5..7,
                new: 7..8
            })
        );
        assert_eq!(map.hunk(3), None);
    }

    #[test]
    fn no_hunks_map_every_line_to_itself() {
        assert_eq!(LineMap::default().map(41), Mapped::Line(41));
    }
}
