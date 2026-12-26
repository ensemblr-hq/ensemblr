//! Cutting a table or key out of a settings file, and putting a new table
//! in, on the file's text: `toml_edit` keeps a comment with the header or key
//! below it, so editing its document would drop or move comments the change
//! doesn't own.
//!
//! A comment with no blank line between it and a header or key belongs to
//! that header or key. Every other comment stays where it is.

use std::ops::Range;

use toml_edit::{Document, Item, Table, Value};

/// `text` without the tables and keys at `paths`, each with the comments it
/// owns. A path inside an inline table is left for the document to edit.
pub(super) fn cut(text: &str, paths: &[Vec<String>]) -> String {
    let Ok(document) = Document::parse(text) else {
        return text.to_owned();
    };
    let root = document.as_table();
    let mut lines = split(text);
    let mut ranges: Vec<Range<usize>> = paths
        .iter()
        .flat_map(|path| parts(root, path))
        .map(|run| owned(&lines, text, root, &run))
        .collect();
    ranges.sort_by_key(|range| std::cmp::Reverse(range.start));
    for range in ranges {
        let mut tail = lines.split_off(range.end.min(lines.len()));
        lines.truncate(range.start);
        if lines.is_empty() || (lines.len() > 1 && lines.last().is_some_and(|line| blank(line))) {
            tail.drain(..leading_blanks(&tail));
            if tail.is_empty() {
                lines.truncate(without_trailing_blanks(&lines));
            }
        }
        lines.append(&mut tail);
    }
    lines.concat()
}

/// Whether the key at `path`, or the comments it owns, hold a comment.
pub(super) fn annotated(text: &str, path: &[String]) -> bool {
    let Ok(document) = Document::parse(text) else {
        return false;
    };
    let root = document.as_table();
    let lines = split(text);
    parts(root, path).iter().any(|run| {
        lines
            .get(owned(&lines, text, root, run))
            .is_some_and(|own| own.iter().any(|line| line.contains('#')))
    })
}

/// `text` with the table `block` after the last table under the root key
/// `after`, below the notes that close it, or at the end of the file.
pub(super) fn insert(text: &str, block: &str, after: Option<&str>) -> String {
    let mut head = split(text);
    let at = after
        .and_then(|key| place_after(&head, text, key))
        .unwrap_or(head.len());
    let mut tail = head.split_off(at.min(head.len()));
    head.truncate(without_trailing_blanks(&head));
    tail.drain(..leading_blanks(&tail));
    let mut out = head.concat();
    if !out.is_empty() {
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str(block);
    if !tail.is_empty() {
        out.push('\n');
        out.extend(tail);
    }
    out
}

/// The line of `text`, split into `lines`, where the first table header below
/// the root key `key` starts, its comments included. A root key below `key`
/// is passed over: a header written above it would take it into its table.
fn place_after(lines: &[&str], text: &str, key: &str) -> Option<usize> {
    let document = Document::parse(text).ok()?;
    let root = document.as_table();
    let mut own = Vec::new();
    runs(root.get(key)?.as_table()?, &mut own);
    let end = own.iter().map(|run| run.end).max()?;
    let mut all = Vec::new();
    headers(root, &mut all);
    all.into_iter()
        .filter(|header| header.start >= end)
        .min_by_key(|header| header.start)
        .map(|header| owned(lines, text, root, &header).start)
}

/// Collects the span of every table header below `table` into `out`.
fn headers(table: &Table, out: &mut Vec<Range<usize>>) {
    for (_, item) in table {
        match item {
            Item::Table(inner) => {
                if !inner.is_implicit() && !inner.is_dotted() {
                    out.extend(inner.span());
                }
                headers(inner, out);
            }
            Item::ArrayOfTables(tables) => {
                for inner in tables {
                    out.extend(inner.span());
                    headers(inner, out);
                }
            }
            _ => {}
        }
    }
}

/// The runs of bytes that make up the table or key at `path` under `root`;
/// none when it is missing or sits in an inline table.
fn parts(root: &Table, path: &[String]) -> Vec<Range<usize>> {
    let Some((key, parents)) = path.split_last() else {
        return Vec::new();
    };
    let parent = parents
        .iter()
        .try_fold(root, |table, key| table.get(key)?.as_table());
    let mut found = Vec::new();
    match parent.and_then(|table| table.get(key)) {
        Some(Item::Table(table)) => runs(table, &mut found),
        Some(Item::Value(value)) => found.extend(value.span()),
        _ => {}
    }
    found
}

/// Collects the runs of `table` into `out`: its header through the last key
/// under it, and each sub-table's. A table without a header of its own has
/// one run per key.
fn runs(table: &Table, out: &mut Vec<Range<usize>>) {
    let mut keys = Vec::new();
    for (_, item) in table {
        match item {
            Item::Table(inner) if !inner.is_dotted() => runs(inner, out),
            Item::ArrayOfTables(tables) => tables.iter().for_each(|inner| runs(inner, out)),
            item => values(item, &mut keys),
        }
    }
    let header = table
        .span()
        .filter(|span| !span.is_empty() && !table.is_implicit() && !table.is_dotted());
    match header {
        Some(header) => {
            let end = keys.iter().map(|key| key.end).fold(header.end, usize::max);
            out.push(header.start..end);
        }
        None => out.extend(keys),
    }
}

/// Collects the span of every value `item` holds into `out`.
fn values(item: &Item, out: &mut Vec<Range<usize>>) {
    match item {
        Item::Value(value) => out.extend(Value::span(value)),
        Item::Table(table) => table.iter().for_each(|(_, item)| values(item, out)),
        Item::ArrayOfTables(tables) => tables
            .iter()
            .flat_map(Table::iter)
            .for_each(|(_, item)| values(item, out)),
        Item::None => {}
    }
}

/// The indices of the lines the bytes `run` are on, and of the comment lines
/// right above them. A line of an earlier multi-line value is never taken for
/// one, nor is the schema directive on the first line.
fn owned(lines: &[&str], text: &str, root: &Table, run: &Range<usize>) -> Range<usize> {
    let mut earlier = Vec::new();
    for (_, item) in root {
        values(item, &mut earlier);
    }
    let floor = earlier
        .iter()
        .map(|value| value.end)
        .filter(|end| *end <= run.start)
        .max()
        .map_or(0, |end| line_of(text, end) + 1);
    let mut start = line_of(text, run.start);
    while start > floor {
        let line = lines.get(start - 1).map_or("", |line| line.trim());
        if !line.starts_with('#') || (start == 1 && line.starts_with("#:schema")) {
            break;
        }
        start -= 1;
    }
    start..(line_of(text, run.end) + 1).min(lines.len())
}

/// The lines of `text`, each with its line break.
fn split(text: &str) -> Vec<&str> {
    text.split_inclusive('\n').collect()
}

/// The index of the line holding byte `at` of `text`.
fn line_of(text: &str, at: usize) -> usize {
    text.bytes().take(at).filter(|byte| *byte == b'\n').count()
}

/// Whether `line` holds nothing but white space.
fn blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// How many blank lines `lines` starts with.
fn leading_blanks(lines: &[&str]) -> usize {
    lines
        .iter()
        .take_while(|line| blank(line) && line.ends_with('\n'))
        .count()
}

/// How many of `lines` are left without the blank ones at the end.
fn without_trailing_blanks(lines: &[&str]) -> usize {
    lines
        .iter()
        .rposition(|line| !blank(line))
        .map_or(0, |last| last + 1)
}
