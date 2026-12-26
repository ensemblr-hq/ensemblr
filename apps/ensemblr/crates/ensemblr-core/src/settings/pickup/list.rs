//! Rebuilding a scope list's array so that every comment stays with the entry
//! it is about. TOML puts the comment after an entry's comma in front of the
//! next entry, where `toml_edit` keeps it.

use toml_edit::{Array, Value};

/// An entry of the array as it was read.
struct Entry {
    value: Value,
    /// What is before it, from the line break after the entry before.
    lead: String,
    /// What follows it on its own line.
    tail: String,
}

/// The array as entries and what surrounds them.
struct Parts {
    /// What follows the `[` on its own line.
    opening: String,
    entries: Vec<Entry>,
    /// What is before the `]`, the comments of no entry included.
    closing: String,
}

/// Whether `old` holds a comment of no entry, which outlives its entries.
pub(super) fn holds_notes(old: Option<&Array>) -> bool {
    old.is_some_and(|old| parts(old).closing.contains('#'))
}

/// `names` as an array laid out like `old`: an entry it already had keeps its
/// spelling and its comments. `None` when an entry that goes has a note set
/// apart from it by a blank line, which would go with it.
pub(super) fn rebuilt(old: Option<&Array>, names: &[String]) -> Option<Value> {
    let mut array = old.cloned().unwrap_or_default();
    let Parts {
        opening,
        mut entries,
        closing,
    } = parts(&array);
    let multiline = entries.iter().any(|entry| entry.lead.contains('\n'));
    let fresh = entries.last().map_or_else(
        || " ".to_owned(),
        |last| {
            if multiline {
                new_line(&last.lead)
            } else {
                " ".to_owned()
            }
        },
    );
    let mut kept: Vec<Entry> = names
        .iter()
        .map(|name| {
            let held = entries
                .iter()
                .position(|entry| entry.value.as_str() == Some(name.as_str()));
            held.map_or_else(
                || Entry {
                    value: Value::from(name.as_str()),
                    lead: fresh.clone(),
                    tail: String::new(),
                },
                |at| entries.remove(at),
            )
        })
        .collect();
    if entries.iter().any(|gone| set_apart(&gone.lead)) {
        return None;
    }
    array.clear();
    let count = kept.len();
    let mut tail = opening;
    for (at, entry) in kept.iter_mut().enumerate() {
        let mut lead = std::mem::take(&mut entry.lead);
        if tail.contains('#') && !lead.contains('\n') {
            lead = new_line(&fresh);
        } else if at == 0 && lead == " " {
            lead.clear();
        } else if at > 0 && lead.is_empty() {
            lead.push(' ');
        }
        entry.value.decor_mut().set_prefix(format!("{tail}{lead}"));
        entry.value.decor_mut().set_suffix("");
        tail = std::mem::take(&mut entry.tail);
        if at + 1 == count && !array.trailing_comma() {
            entry
                .value
                .decor_mut()
                .set_suffix(format!("{tail}{closing}"));
        }
        array.push_formatted(entry.value.clone());
    }
    if count == 0 || array.trailing_comma() {
        array.set_trailing(format!("{tail}{closing}"));
    } else {
        array.set_trailing("");
    }
    Some(Value::Array(array))
}

/// `array` taken apart.
fn parts(array: &Array) -> Parts {
    let mut entries: Vec<Entry> = Vec::with_capacity(array.len());
    let mut opening = String::new();
    for value in array {
        let prefix = text(value.decor().prefix());
        let (before, lead) = split(&prefix);
        match entries.last_mut() {
            Some(previous) => previous.tail = before,
            None => opening = before,
        }
        entries.push(Entry {
            value: value.clone(),
            lead,
            tail: String::new(),
        });
    }
    let trailing = array.trailing().as_str().unwrap_or_default().to_owned();
    let last = match entries.last() {
        Some(last) if !array.trailing_comma() => text(last.value.decor().suffix()),
        _ => trailing,
    };
    let (before, closing) = split(&last);
    match entries.last_mut() {
        Some(previous) => previous.tail = before,
        None => opening = before,
    }
    Parts {
        opening,
        entries,
        closing,
    }
}

/// The text of a decor's side.
fn text(raw: Option<&toml_edit::RawString>) -> String {
    raw.and_then(toml_edit::RawString::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `decor` at its first line break: what is on the line, and the rest. With
/// no break it is all the rest.
fn split(decor: &str) -> (String, String) {
    let at = decor.find('\n').map(|newline| {
        if decor[..newline].ends_with('\r') {
            newline - 1
        } else {
            newline
        }
    });
    let (line, rest) = decor.split_at(at.unwrap_or(0));
    (line.to_owned(), rest.to_owned())
}

/// A line break and the indent of `lead`'s last line.
fn new_line(lead: &str) -> String {
    let newline = if lead.contains("\r\n") { "\r\n" } else { "\n" };
    let indent = lead.rsplit('\n').next().unwrap_or_default();
    let indent = if lead.contains('\n') { indent } else { "  " };
    format!("{newline}{indent}")
}

/// Whether `lead` holds a comment line with a blank line below it.
fn set_apart(lead: &str) -> bool {
    let lines: Vec<&str> = lead.split('\n').collect();
    let own = lines
        .get(1..lines.len().saturating_sub(1))
        .unwrap_or_default();
    let comment = own.iter().position(|line| line.contains('#'));
    let blank = own.iter().rposition(|line| line.trim().is_empty());
    matches!((comment, blank), (Some(comment), Some(blank)) if comment < blank)
}
