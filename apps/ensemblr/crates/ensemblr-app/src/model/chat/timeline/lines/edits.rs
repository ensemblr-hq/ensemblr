//! What an edit changed, as a compact −/+ diff, from the input each
//! Harness gives its edit tools: Claude Code's `Edit` (`old_string`,
//! `new_string`) and `MultiEdit` (`edits`), Pi's `MultiEdit` (translated
//! the same way), Codex's `Edit` (a unified `diff`), a `Write`'s
//! `content`, and a raw `apply_patch`.

use ensemblr_ui::timeline::{DiffLine, DiffSide};
use serde_json::Value;

/// The −/+ lines a call of `tool` with `input` makes; `None` for a call
/// that edits nothing.
pub(super) fn diff(tool: &str, input: &Value) -> Option<Vec<DiffLine>> {
    let field = |name: &str| input.get(name).and_then(Value::as_str);
    match tool {
        "Edit" | "edit" => field("diff").map(unified).or_else(|| {
            let old = field("old_string").or_else(|| field("oldText"))?;
            let new = field("new_string")
                .or_else(|| field("newText"))
                .unwrap_or_default();
            Some(replaced(old, new))
        }),
        "MultiEdit" => Some(
            input
                .get("edits")
                .and_then(Value::as_array)?
                .iter()
                .flat_map(|edit| {
                    let side = |name: &str| edit.get(name).and_then(Value::as_str);
                    replaced(
                        side("old_string").unwrap_or_default(),
                        side("new_string").unwrap_or_default(),
                    )
                })
                .collect(),
        ),
        "Write" | "write" => field("content").map(|content| {
            content
                .lines()
                .map(|text| line(DiffSide::Added, text))
                .collect()
        }),
        "apply_patch" => field("input").or_else(|| field("patch")).map(unified),
        _ => None,
    }
}

/// How many lines `lines` adds and removes.
pub(super) fn counts(lines: &[DiffLine]) -> (usize, usize) {
    lines
        .iter()
        .fold((0, 0), |(added, removed), line| match line.side {
            DiffSide::Added => (added + 1, removed),
            DiffSide::Removed => (added, removed + 1),
            DiffSide::Context => (added, removed),
        })
}

/// `old` replaced by `new`: the lines they share at either end dropped,
/// the rest removed then added.
fn replaced(old: &str, new: &str) -> Vec<DiffLine> {
    let old: Vec<&str> = old.lines().collect();
    let new: Vec<&str> = new.lines().collect();
    let head = old
        .iter()
        .zip(&new)
        .take_while(|(old, new)| old == new)
        .count();
    let (old, new) = (
        old.get(head..).unwrap_or_default(),
        new.get(head..).unwrap_or_default(),
    );
    let tail = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take_while(|(old, new)| old == new)
        .count();
    let removed = old.get(..old.len() - tail).unwrap_or_default();
    let added = new.get(..new.len() - tail).unwrap_or_default();
    removed
        .iter()
        .map(|text| line(DiffSide::Removed, text))
        .chain(added.iter().map(|text| line(DiffSide::Added, text)))
        .collect()
}

/// The lines of `text`, a unified diff or a patch, its headers left out.
/// Inside a hunk a line starting `--- ` or `+++ ` is a change (a removed `-- `
/// comment, an added `++ ` line), unless the two are a file's `--- ` and
/// `+++ ` headers: after the lines the hunk's ranges declare, or, for a hunk
/// that declares none, before a `@@` line. A patch's file lines are followed
/// by its changes, and a hunk goes on past "\ No newline".
fn unified(text: &str) -> Vec<DiffLine> {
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
        kept.push(line(side, rest));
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

/// A diff line of `side` holding `text`.
fn line(side: DiffSide, text: &str) -> DiffLine {
    DiffLine {
        side,
        text: text.to_owned().into(),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_ui::timeline::DiffSide;
    use serde_json::json;

    use super::{counts, diff};

    /// The side and text of each line `tool`'s `input` edits.
    fn sides(tool: &str, input: &serde_json::Value) -> Vec<(DiffSide, String)> {
        diff(tool, input)
            .unwrap_or_default()
            .into_iter()
            .map(|line| (line.side, line.text.to_string()))
            .collect()
    }

    #[test]
    fn a_claude_edit_drops_the_lines_both_sides_share() {
        let input = json!({"old_string": "a\nb\nc", "new_string": "a\nB\nc"});
        assert_eq!(
            sides("Edit", &input),
            [
                (DiffSide::Removed, "b".to_owned()),
                (DiffSide::Added, "B".to_owned())
            ]
        );
    }

    #[test]
    fn every_harness_edit_counts_the_same_way() {
        let claude = json!({"file_path": "a.rs", "old_string": "x", "new_string": "y\nz"});
        let pi = json!({"file_path": "a.rs", "edits": [{"old_string": "x", "new_string": "y\nz"}]});
        let codex = json!({"file_path": "a.rs", "diff": "@@ -1 +1,2 @@\n-x\n+y\n+z"});
        let count = |tool, input| counts(&diff(tool, input).unwrap_or_default());
        assert_eq!(count("Edit", &claude), (2, 1));
        assert_eq!(count("MultiEdit", &pi), (2, 1));
        assert_eq!(count("Edit", &codex), (2, 1));
    }

    #[test]
    fn a_hunk_line_that_starts_like_a_header_is_a_change() {
        let diff = "--- a/q.sql\n+++ b/q.sql\n@@ -1,2 +1,2 @@\n--- old note\n \
                    SELECT 1;\n+++ new\n--- a/r.sql\n+++ b/r.sql\n@@ -1 +1 @@\n-x\n+y";
        assert_eq!(
            sides("Edit", &json!({"diff": diff})),
            [
                (DiffSide::Removed, "-- old note".to_owned()),
                (DiffSide::Context, "SELECT 1;".to_owned()),
                (DiffSide::Added, "++ new".to_owned()),
                (DiffSide::Removed, "x".to_owned()),
                (DiffSide::Added, "y".to_owned()),
            ]
        );
    }

    #[test]
    fn a_written_file_that_starts_like_a_diff_is_still_its_content() {
        let written = json!({"content": "--- title\nbody"});
        assert_eq!(counts(&diff("Write", &written).unwrap()), (2, 0));
    }

    #[test]
    fn adjacent_lines_that_look_like_file_headers_stay_changes_inside_a_hunk() {
        let diff = "@@ -1 +1 @@\n--- old\n+++ new";
        assert_eq!(
            sides("Edit", &json!({"diff": diff})),
            [
                (DiffSide::Removed, "-- old".to_owned()),
                (DiffSide::Added, "++ new".to_owned()),
            ]
        );
    }

    #[test]
    fn header_look_alikes_that_end_a_hunk_before_the_next_stay_changes() {
        let diff = "@@ -1 +1 @@\n--- old\n+++ new\n@@ -10 +10 @@\n-a\n+b";
        assert_eq!(
            sides("Edit", &json!({"diff": diff})),
            [
                (DiffSide::Removed, "-- old".to_owned()),
                (DiffSide::Added, "++ new".to_owned()),
                (DiffSide::Removed, "a".to_owned()),
                (DiffSide::Added, "b".to_owned()),
            ]
        );
    }

    #[test]
    fn a_write_adds_its_content_and_a_command_edits_nothing() {
        assert_eq!(
            counts(&diff("Write", &json!({"content": "a\nb"})).unwrap()),
            (2, 0)
        );
        assert!(diff("Bash", &json!({"command": "ls"})).is_none());
    }
}
