//! Where a Review comment sits, and how it follows the file when the file
//! changes (Builder A; Builder B's comments use it). An anchor is written
//! once, in the comment's event; where the comment is now is worked out
//! again on each Machine from its own files (ADR 0113).

use serde::{Deserialize, Serialize};

use super::hunks::{LineMap, Mapped};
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
    let at = line.and_then(|line| usize::try_from(line).ok());
    let hash = |index: usize| lines.get(index).map(|text| LineHash::of(text));
    let (before, after) = at.map_or_else(Default::default, |at| {
        (
            (at.saturating_sub(CONTEXT_LINES)..at)
                .filter_map(hash)
                .collect(),
            (at.saturating_add(1)..=at.saturating_add(CONTEXT_LINES))
                .filter_map(hash)
                .collect(),
        )
    });
    Anchor {
        side,
        line,
        content,
        line_hash: at.and_then(hash),
        before,
        after,
        excerpt: at
            .and_then(|at| lines.get(at))
            .map(|text| {
                text.trim_end_matches(['\r', '\n'])
                    .chars()
                    .take(EXCERPT_MAX)
                    .collect()
            })
            .unwrap_or_default(),
    }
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
    let (Some(line), Some(hash)) = (anchor.line, anchor.line_hash) else {
        return if anchor.line.is_none() {
            Placement::File
        } else {
            Placement::Outdated
        };
    };
    let matches = |index: u32| {
        usize::try_from(index)
            .ok()
            .and_then(|index| lines.get(index))
            .is_some_and(|text| LineHash::of(text) == hash)
    };
    let (Some(map), Some(last)) = (map, last) else {
        return search(anchor, hash, last.unwrap_or(line), lines);
    };
    let found = match map.map(last) {
        Mapped::Line(new) => matches(new).then_some(new),
        Mapped::InHunk(index) => map.hunk(index).and_then(|hunk| {
            let expected = hunk.new.start.saturating_add(last - hunk.old.start);
            nearest(hunk.new.clone(), expected, matches)
        }),
    };
    found.map_or(Placement::Outdated, |line| Placement::At { line })
}

/// The line of `range` nearest `expected` that `matches`, the earlier of
/// two as near.
fn nearest(
    range: std::ops::Range<u32>,
    expected: u32,
    matches: impl Fn(u32) -> bool,
) -> Option<u32> {
    let expected = expected.clamp(range.start, range.end.saturating_sub(1).max(range.start));
    (0..range.end.saturating_sub(range.start)).find_map(|distance| {
        [
            expected.checked_sub(distance),
            expected.checked_add(distance),
        ]
        .into_iter()
        .flatten()
        .find(|&line| range.contains(&line) && matches(line))
    })
}

/// The whole-file search: the lines whose hash is `hash`, the one exact
/// match or the best with at least two context matches, nearer `near` on a
/// tie.
fn search(anchor: &Anchor, hash: LineHash, near: u32, lines: &[&str]) -> Placement {
    let hashes: Vec<LineHash> = lines.iter().map(|text| LineHash::of(text)).collect();
    let candidates: Vec<usize> = hashes
        .iter()
        .enumerate()
        .filter(|(_, line)| **line == hash)
        .map(|(at, _)| at)
        .collect();
    let near = usize::try_from(near).unwrap_or(usize::MAX);
    let best = match candidates.as_slice() {
        [only] => Some(*only),
        _ => candidates
            .into_iter()
            .map(|at| (context_score(anchor, &hashes, at), at))
            .filter(|&(score, _)| score >= 2)
            .min_by_key(|&(score, at)| (std::cmp::Reverse(score), at.abs_diff(near), at))
            .map(|(_, at)| at),
    };
    best.and_then(|at| u32::try_from(at).ok())
        .map_or(Placement::Outdated, |line| Placement::At { line })
}

/// How many of the anchor's context hashes the lines around `at` match.
fn context_score(anchor: &Anchor, hashes: &[LineHash], at: usize) -> usize {
    let above = anchor
        .before
        .iter()
        .rev()
        .enumerate()
        .filter(|&(distance, hash)| {
            at.checked_sub(distance + 1)
                .and_then(|line| hashes.get(line))
                == Some(hash)
        })
        .count();
    let below = anchor
        .after
        .iter()
        .enumerate()
        .filter(|&(distance, hash)| hashes.get(at + distance + 1) == Some(hash))
        .count();
    above + below
}

#[cfg(test)]
mod tests {
    use super::{Anchor, Placement, Side, anchor, relocate};
    use crate::review::hunks::{HunkSpan, LineMap};
    use crate::review::{ContentHash, LineHash};

    const CONTENT: ContentHash = ContentHash::from_bytes([7; 20]);

    fn on(lines: &[&str], line: u32) -> Anchor {
        anchor(Side::New, Some(line), CONTENT, lines)
    }

    #[test]
    fn an_anchor_hashes_its_line_and_two_on_each_side() {
        let lines = ["a", "b", "c", "d", "e"];
        let at = on(&lines, 1);

        assert_eq!(at.line_hash, Some(LineHash::of("b")));
        assert_eq!(at.before, [LineHash::of("a")]);
        assert_eq!(at.after, [LineHash::of("c"), LineHash::of("d")]);
        assert_eq!(at.excerpt, "b");
        let file = anchor(Side::Old, None, CONTENT, &lines);
        assert_eq!((file.line_hash, file.excerpt.as_str()), (None, ""));
        assert_eq!(relocate(&file, None, None, &lines), Placement::File);
    }

    #[test]
    fn the_excerpt_keeps_two_hundred_characters() {
        let long = "é".repeat(300);
        assert_eq!(on(&[&long], 0).excerpt.chars().count(), 200);
    }

    #[test]
    fn a_line_moved_by_an_insertion_above_follows_through_the_map() {
        let before = ["fn a() {}", "", "fn b() {}"];
        let after = ["// new", "// new", "fn a() {}", "", "fn b() {}"];
        let at = on(&before, 2);
        let map = LineMap::from_hunks(&[HunkSpan {
            old: 0..0,
            new: 0..2,
        }]);

        assert_eq!(
            relocate(&at, Some(2), Some(&map), &after),
            Placement::At { line: 4 }
        );
        assert_eq!(
            relocate(&at, None, None, &after),
            Placement::At { line: 4 },
            "the whole-file search finds the one exact match"
        );
    }

    #[test]
    fn an_edited_line_is_outdated_and_one_moved_in_its_hunk_is_found() {
        let before = ["a", "target", "z"];
        let at = on(&before, 1);
        let map = LineMap::from_hunks(&[HunkSpan {
            old: 1..2,
            new: 1..3,
        }]);

        let edited = ["a", "target!", "other", "z"];
        assert_eq!(
            relocate(&at, Some(1), Some(&map), &edited),
            Placement::Outdated
        );
        let moved = ["a", "other", "target", "z"];
        assert_eq!(
            relocate(&at, Some(1), Some(&map), &moved),
            Placement::At { line: 2 }
        );
    }

    #[test]
    fn a_deleted_line_is_outdated() {
        let at = on(&["a", "gone", "z"], 1);

        assert_eq!(
            relocate(&at, Some(1), None, &["a", "z"]),
            Placement::Outdated
        );
        assert_eq!(relocate(&at, Some(1), None, &[]), Placement::Outdated);
    }

    #[test]
    fn duplicate_lines_need_their_context_and_ties_go_to_the_nearest() {
        let lines = ["fn a() {", "    one", "}", "fn b() {", "    two", "}"];
        let at = on(&lines, 5);
        // Lines inserted at the top: both `}` match; only the second has
        // its context.
        let moved = [
            "// x", "fn a() {", "    one", "}", "fn b() {", "    two", "}",
        ];
        assert_eq!(
            relocate(&at, Some(5), None, &moved),
            Placement::At { line: 6 }
        );

        // Two copies with the same context: the one nearer where it sat.
        let twice = ["fn b() {", "    two", "}", "fn b() {", "    two", "}"];
        assert_eq!(
            relocate(&at, Some(5), None, &twice),
            Placement::At { line: 5 }
        );
        assert_eq!(
            relocate(&at, Some(1), None, &twice),
            Placement::At { line: 2 }
        );

        // Many matches, none with context: better outdated than wrong.
        let bare = ["}", "x", "}", "y", "}"];
        assert_eq!(relocate(&at, Some(5), None, &bare), Placement::Outdated);
    }
}
