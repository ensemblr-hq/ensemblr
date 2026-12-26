//! Reads a unified diff or a patch into compact diff lines, as both apps
//! show an edit (Codex's `Edit`, a raw `apply_patch`).

use super::model::{DiffLine, DiffSide};

/// The lines of `text`, a unified diff or a patch, its headers left out.
/// Inside a hunk a line starting `--- ` or `+++ ` is a change (a removed `-- `
/// comment, an added `++ ` line), unless the two are a file's `--- ` and
/// `+++ ` headers: after the lines the hunk's ranges declare, or, for a hunk
/// that declares none, before a `@@` line. A patch's file lines are followed
/// by its changes, and a hunk goes on past "\ No newline".
#[must_use]
pub fn unified_lines(text: &str) -> Vec<DiffLine> {
    let mut lines = text.lines();
    let mut in_hunk = false;
    let mut left = None;
    let mut kept = Vec::new();
    while let Some(text) = lines.next() {
        if opens_file(text, lines.clone(), in_hunk, left) {
            lines.next();
            (in_hunk, left) = (false, None);
            continue;
        }
        let changes = in_hunk && (text.starts_with("--- ") || text.starts_with("+++ "));
        if !changes && is_header(text) {
            if !(in_hunk && text.starts_with('\\')) {
                in_hunk = text.starts_with("@@") || text.starts_with("***");
                left = declared(text);
            }
            continue;
        }
        let (side, rest) = match text.split_at_checked(1) {
            Some(("+", rest)) => (DiffSide::Added, rest),
            Some(("-", rest)) => (DiffSide::Removed, rest),
            Some((" ", rest)) => (DiffSide::Context, rest),
            _ => (DiffSide::Context, text),
        };
        left = left.map(|(old, new): (usize, usize)| {
            (
                old.saturating_sub(usize::from(side != DiffSide::Added)),
                new.saturating_sub(usize::from(side != DiffSide::Removed)),
            )
        });
        kept.push(DiffLine {
            side,
            text: rest.to_owned().into(),
        });
    }
    kept
}

/// The old and new line counts the hunk header `text` declares; `None` for
/// another line, or a `@@` with no ranges, as `apply_patch` writes.
fn declared(text: &str) -> Option<(usize, usize)> {
    let mut ranges = text.strip_prefix("@@ -")?.split(' ');
    let count = |range: &str| {
        range
            .split_once(',')
            .map_or(Some(1), |(_, count)| count.parse().ok())
    };
    let old = count(ranges.next()?)?;
    let new = count(ranges.next()?.strip_prefix('+')?)?;
    Some((old, new))
}

/// Whether `text` and the line first in `after` are a file's `--- ` and `+++ `
/// headers. `left` is what the hunk's ranges still owe, and `in_hunk` tells,
/// for a hunk with none, whether changes may still follow.
fn opens_file<'a>(
    text: &str,
    mut after: impl Iterator<Item = &'a str>,
    in_hunk: bool,
    left: Option<(usize, usize)>,
) -> bool {
    text.starts_with("--- ")
        && after.next().is_some_and(|next| next.starts_with("+++ "))
        && left.map_or_else(
            || !in_hunk || after.next().is_some_and(|next| next.starts_with("@@")),
            |left| left == (0, 0),
        )
}

/// Whether `text` is a diff's or a patch's header rather than a line.
fn is_header(text: &str) -> bool {
    [
        "@@",
        "--- ",
        "+++ ",
        "diff ",
        "index ",
        "***",
        "\\ No newline",
    ]
    .iter()
    .any(|head| text.starts_with(head))
}
