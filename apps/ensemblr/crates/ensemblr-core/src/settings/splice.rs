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
    let mut ranges: Vec<Range<usize>> = paths
        .iter()
        .flat_map(|path| parts(root, path))
        .map(|run| owned(text, root, &run))
        .collect();
    ranges.sort_by_key(|range| std::cmp::Reverse(range.start));
    ranges.iter().fold(text.to_owned(), |text, range| {
        let head = &text[..range.start.min(text.len())];
        let tail = &text[range.end.min(text.len())..];
        if !head.is_empty() && !ends_blank(head) {
            return format!("{head}{tail}");
        }
        let tail = trim_blank_start(tail);
        let head = if tail.is_empty() {
            trim_blank_end(head)
        } else {
            head
        };
        format!("{head}{tail}")
    })
}

/// Whether the key at `path`, or the comments it owns, hold a comment.
pub(super) fn annotated(text: &str, path: &[String]) -> bool {
    let Ok(document) = Document::parse(text) else {
        return false;
    };
    let root = document.as_table();
    parts(root, path)
        .iter()
        .any(|run| text[owned(text, root, run)].contains('#'))
}

/// `text` with the table `block` after the last table under the root key
/// `after`, below the notes that close it, or at the end of the file.
pub(super) fn insert(text: &str, block: &str, after: Option<&str>) -> String {
    let at = after
        .and_then(|key| place_after(text, key))
        .unwrap_or(text.len());
    let head = trim_blank_end(&text[..at]);
    let tail = trim_blank_start(&text[at..]);
    let mut out = head.to_owned();
    if !head.is_empty() {
        if !head.ends_with('\n') {
            out.push('\n');
        }
        out.push('\n');
    }
    out.push_str(block);
    if !tail.is_empty() {
        out.push('\n');
        out.push_str(tail);
    }
    out
}

/// Where the first thing below the tables of the root key `key` starts, its
/// comments included.
fn place_after(text: &str, key: &str) -> Option<usize> {
    let document = Document::parse(text).ok()?;
    let root = document.as_table();
    let mut own = Vec::new();
    runs(root.get(key)?.as_table()?, &mut own);
    let end = own.iter().map(|run| run.end).max()?;
    let mut all = Vec::new();
    runs(root, &mut all);
    all.into_iter()
        .filter(|run| run.start >= end)
        .min_by_key(|run| run.start)
        .map(|run| owned(text, root, &run).start)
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
        Item::ArrayOfTables(tables) => {
            for table in tables {
                table.iter().for_each(|(_, item)| values(item, out));
            }
        }
        Item::None => {}
    }
}

/// The whole lines of `run`, and of the comment lines right above it. A line
/// of an earlier multi-line value is never taken for one, nor is the schema
/// directive on the first line.
fn owned(text: &str, root: &Table, run: &Range<usize>) -> Range<usize> {
    let mut earlier = Vec::new();
    for (_, item) in root {
        values(item, &mut earlier);
    }
    let floor = earlier
        .iter()
        .map(|value| value.end)
        .filter(|end| *end <= run.start)
        .max()
        .map_or(0, |end| line_end(text, end));
    let mut start = line_start(text, run.start);
    while start > floor {
        let previous = line_start(text, start - 1);
        let line = text[previous..start].trim();
        if !line.starts_with('#') || (previous == 0 && line.starts_with("#:schema")) {
            break;
        }
        start = previous;
    }
    start..line_end(text, run.end)
}

/// Where the line holding byte `at` starts.
fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |newline| newline + 1)
}

/// Where the line after the one holding byte `at` starts.
fn line_end(text: &str, at: usize) -> usize {
    text[at..]
        .find('\n')
        .map_or(text.len(), |newline| at + newline + 1)
}

/// Whether the last line of `head` is a blank one.
fn ends_blank(head: &str) -> bool {
    head[head.trim_end().len()..].matches('\n').count() >= 2
}

/// `text` without its leading blank lines.
fn trim_blank_start(text: &str) -> &str {
    let indented = text.len() - text.trim_start().len();
    &text[text[..indented]
        .rfind('\n')
        .map_or(0, |newline| newline + 1)..]
}

/// `text` without its trailing blank lines.
fn trim_blank_end(text: &str) -> &str {
    let end = text.trim_end().len();
    if end == 0 {
        return "";
    }
    text[end..]
        .find('\n')
        .map_or(text, |newline| &text[..=end + newline])
}
