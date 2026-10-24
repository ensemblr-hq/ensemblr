//! A diff's hunks, as the daemon sends them, and the map from old lines to
//! new ones that relocates a Review comment across an edit (Builder A).
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder A writes the map; delete this with the last stub"
)]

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
        unimplemented!("{self:?} {old}")
    }

    /// The hunk with index `index`.
    #[must_use]
    pub fn hunk(&self, index: u32) -> Option<&HunkSpan> {
        self.hunks.get(usize::try_from(index).ok()?)
    }
}
