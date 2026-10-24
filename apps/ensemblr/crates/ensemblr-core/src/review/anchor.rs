//! Where a Review comment sits, and how it follows the file when the file
//! changes (Builder A; Builder B's comments use it). An anchor is written
//! once, in the comment's event; where the comment is now is worked out
//! again on each Machine from its own files (ADR 0113).
#![expect(
    clippy::unimplemented,
    reason = "step 0: Builder A writes these; delete this with the last stub"
)]

use serde::{Deserialize, Serialize};

use super::hunks::LineMap;
use super::{ContentHash, LineHash};

/// The longest excerpt an anchor keeps, in characters.
pub const EXCERPT_MAX: usize = 200;

/// How many lines on each side of the commented one an anchor hashes.
pub const CONTEXT_LINES: usize = 2;

/// Which side of a diff a comment is on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// The old side: a removed line, in the `AllChanges` source's base.
    Old,
    /// The new side: the worktree.
    #[default]
    New,
}

/// Where a comment was written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Anchor {
    /// The side.
    pub side: Side,
    /// The line, 0-based; `None` for a comment on the whole file.
    pub line: Option<u32>,
    /// The side's content then.
    pub content: ContentHash,
    /// The line's hash; `None` for a file comment.
    pub line_hash: Option<LineHash>,
    /// The hashes of up to [`CONTEXT_LINES`] lines above it, nearest last.
    pub before: Vec<LineHash>,
    /// The hashes of up to [`CONTEXT_LINES`] lines below it, nearest first.
    pub after: Vec<LineHash>,
    /// The line itself, at most [`EXCERPT_MAX`] characters, which an
    /// outdated comment shows.
    pub excerpt: String,
}

/// Where a comment is now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "placement", rename_all = "snake_case")]
pub enum Placement {
    /// On this line of its side, 0-based.
    At {
        /// The line.
        line: u32,
    },
    /// On the whole file.
    File,
    /// Its line can't be placed any more: shown with its excerpt, in the
    /// Checks list only.
    Outdated,
}

/// The anchor of a comment on `line` (`None`: the file) of `side`, whose
/// text is `lines` and content `content`.
#[must_use]
pub fn anchor(side: Side, line: Option<u32>, content: ContentHash, lines: &[&str]) -> Anchor {
    unimplemented!("{side:?} {line:?} {content} {lines:?}")
}

/// Where `anchor` sits in a side whose text is now `lines`. `last` is where
/// it sat last; `map` is the diff from the text it sat in then to this one,
/// when that text is still known. An unchanged line maps exactly; a changed
/// one looks for its hash in its hunk, nearest first. Without a map, the
/// whole file is searched: a candidate needs at least two context matches,
/// or to be the one exact match, and is scored by them and its closeness to
/// `last`. Otherwise it is outdated: better outdated than wrong.
#[must_use]
pub fn relocate(
    anchor: &Anchor,
    last: Option<u32>,
    map: Option<&LineMap>,
    lines: &[&str],
) -> Placement {
    unimplemented!("{anchor:?} {last:?} {map:?} {lines:?}")
}
