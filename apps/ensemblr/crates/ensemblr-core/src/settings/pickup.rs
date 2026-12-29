//! Rewrites automation blocks in place, preserving unrelated bytes.

use std::collections::BTreeMap;

use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

use super::EditRefused;
use super::edit::{block, open, put, render};
use super::parse::parse;
use super::splice;
use crate::automation::AutomationName;
use crate::automation::declaration::{Action, Automation};
use crate::automation::pickup::PickupLimit;

use crate::automation::interval::Span;

/// Returns `original` with automation declarations changed to `next`, leaving
/// unrelated bytes untouched. See [`super::edit_automations`] for refusals.
pub(super) fn write(
    original: Option<&str>,
    next: &BTreeMap<AutomationName, Automation>,
) -> Result<String, EditRefused> {
    let source = original.unwrap_or_default();
    let found = open(original)?;
    let read = original
        .map(|text| parse(text).settings)
        .unwrap_or_default();
    let before = read.automations;
    check(found.as_table(), &before, next)?;
    let crlf = ends_lines_with_crlf(source);
    let text = splice::cut(source, &dropped(source, &before, next));
    let text = append_new(&text, &before, next, crlf)?;
    let mut document = open(Some(&text))?;
    let root = document.as_table_mut();
    write_blocks(root, &before, next, crlf);
    let written = render(original, &document);
    Ok(if crlf {
        written.replace("\r\n", "\n").replace('\n', "\r\n")
    } else {
        written
    })
}

/// Whether every line of `text` ends in CRLF.
fn ends_lines_with_crlf(text: &str) -> bool {
    let lines = text.matches('\n').count();
    lines > 0 && text.matches("\r\n").count() == lines
}

/// Refuses a change that would replace something in the file that the parser
/// didn't read, or take a name another block holds.
///
/// # Errors
///
/// [`EditRefused::Unwritable`] or [`EditRefused::NameTaken`].
fn check(
    root: &Table,
    before: &BTreeMap<AutomationName, Automation>,
    next: &BTreeMap<AutomationName, Automation>,
) -> Result<(), EditRefused> {
    let unwritable = |key: &str| EditRefused::Unwritable {
        key: key.to_owned(),
    };
    if before != next
        && let Some(item) = root.get("automations")
    {
        let blocks = item
            .as_table_like()
            .ok_or_else(|| unwritable("automations"))?;
        let taken = next
            .keys()
            .filter(|name| !before.contains_key(name))
            .map(ToString::to_string)
            .find(|name| blocks.contains_key(name));
        if let Some(name) = taken {
            return Err(EditRefused::NameTaken { name });
        }
    }
    for (name, old) in before {
        if let Some(new) = next.get(name)
            && std::mem::discriminant(&old.action) != std::mem::discriminant(&new.action)
        {
            return Err(unwritable(&format!("automations.{name}")));
        }
    }
    Ok(())
}

/// Returns paths removed from `source` by changing `before` to `next`: deleted
/// blocks and unannotated resets of timeout, pickup limit or batching.
fn dropped(
    source: &str,
    before: &BTreeMap<AutomationName, Automation>,
    next: &BTreeMap<AutomationName, Automation>,
) -> Vec<Vec<String>> {
    let path = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect::<Vec<_>>();
    let mut paths = Vec::new();
    for (block, old) in before {
        let name = block.to_string();
        let Some(new) = next.get(block) else {
            paths.push(path(&["automations", &name]));
            continue;
        };
        if let (Action::Command { timeout: was, .. }, Action::Command { timeout: now, .. }) =
            (&old.action, &new.action)
        {
            let key = path(&["automations", &name, "timeout"]);
            if was != now && *now == Span::DEFAULT_TIMEOUT && !splice::annotated(source, &key) {
                paths.push(key);
            }
        }
        let is_default = |automation| {
            let (max_active, batch) = options(automation)?;
            Some([max_active == PickupLimit::DEFAULT, !batch])
        };
        let (was, now) = (is_default(old), is_default(new));
        let (Some(was), Some(now)) = (was, now) else {
            continue;
        };
        for ((key, was), now) in ["max_active", "batch"].into_iter().zip(was).zip(now) {
            let reset = !was && now;
            let key = path(&["automations", &name, key]);
            if reset && !splice::annotated(source, &key) {
                paths.push(key);
            }
        }
    }
    paths
}

/// The limit of a pickup and whether it batches, the keys with a default.
fn options(automation: &Automation) -> Option<(PickupLimit, bool)> {
    match automation.action {
        Action::Pickup {
            max_active, batch, ..
        } => Some((max_active, batch)),
        Action::Command { .. } => None,
    }
}

/// Returns `text` with blocks added between `before` and `next` inserted after
/// the last automation. `crlf` escapes new multiline values when needed.
///
/// # Errors
///
/// [`EditRefused::Unparseable`] when `text` doesn't parse.
fn append_new(
    text: &str,
    before: &BTreeMap<AutomationName, Automation>,
    next: &BTreeMap<AutomationName, Automation>,
    crlf: bool,
) -> Result<String, EditRefused> {
    let document = open(Some(text))?;
    let mut text = text.to_owned();
    let inline = document.get("automations").is_some_and(Item::is_value);
    for (name, automation) in next {
        if inline || before.contains_key(name) {
            continue;
        }
        let mut table = Table::new();
        write_block(&mut table, None, automation, crlf);
        let mut blocks = Table::new();
        blocks.set_implicit(true);
        blocks.insert(&name.to_string(), Item::Table(table));
        let mut added = DocumentMut::new();
        added.insert("automations", Item::Table(blocks));
        text = splice::insert(&text, &added.to_string(), Some("automations"));
    }
    Ok(text)
}

/// Updates automation tables in `root` from `before` to `next`, including new
/// inline entries. `crlf` controls multiline string escaping; returns nothing.
fn write_blocks(
    root: &mut Table,
    before: &BTreeMap<AutomationName, Automation>,
    next: &BTreeMap<AutomationName, Automation>,
    crlf: bool,
) {
    if before == next {
        return;
    }
    let Some(blocks) = root
        .get_mut("automations")
        .and_then(Item::as_table_like_mut)
    else {
        return;
    };
    for name in before.keys().filter(|name| !next.contains_key(name)) {
        blocks.remove(&name.to_string());
    }
    for (name, automation) in next {
        let old = before.get(name);
        if old != Some(automation)
            && let Some(table) = block(blocks, &name.to_string())
        {
            write_block(table, old, automation, crlf);
        }
    }
}

/// Writes `next`'s interval into `table` when it isn't `old`'s. Each kind of
/// block calls it where `every` belongs among its keys.
fn write_every(table: &mut dyn TableLike, old: Option<&Automation>, next: &Automation) {
    if old.map(|old| old.every) != Some(next.every) {
        let every = Value::from(next.every.to_string());
        put(table, "every", Some(every), false);
    }
}

/// Writes changed keys from `old` to `next` into `table`. `crlf` controls
/// multiline string escaping; returns nothing.
fn write_block(table: &mut dyn TableLike, old: Option<&Automation>, next: &Automation, crlf: bool) {
    if let Action::Command { command, timeout } = &next.action {
        write_every(table, old, next);
        let was = old.and_then(|old| match &old.action {
            Action::Command { command, timeout } => Some((command, timeout)),
            Action::Pickup { .. } => None,
        });
        if was.map(|was| was.0) != Some(command) {
            put(table, "command", Some(string(command, crlf)), false);
        }
        if was.map(|was| was.1) != Some(timeout) {
            let default = *timeout == Span::DEFAULT_TIMEOUT && !table.contains_key("timeout");
            put(
                table,
                "timeout",
                Some(Value::from(timeout.to_string())),
                default,
            );
        }
        return;
    }
    let Action::Pickup {
        issues,
        prompt,
        max_active,
        batch,
    } = &next.action
    else {
        return;
    };
    let was = old.and_then(|old| match &old.action {
        Action::Pickup {
            issues,
            prompt,
            max_active,
            batch,
        } => Some((issues, prompt, max_active, batch)),
        Action::Command { .. } => None,
    });
    if was.map(|was| was.0) != Some(issues) {
        put(table, "issues", Some(string(issues, crlf)), false);
    }
    if was.map(|was| was.1) != Some(prompt) {
        put(table, "prompt", Some(string(prompt, crlf)), false);
    }
    write_every(table, old, next);
    if was.map(|was| was.2) != Some(max_active) {
        let value = Value::from(i64::from(max_active.get()));
        let default = *max_active == PickupLimit::DEFAULT && !table.contains_key("max_active");
        put(table, "max_active", Some(value), default);
    }
    if was.map(|was| was.3) != Some(batch) {
        let default = !*batch && !table.contains_key("batch");
        put(table, "batch", Some(Value::from(*batch)), default);
    }
}

/// `text` as a string value. In a CRLF file its line breaks are escaped, so
/// that ending the file's lines in CRLF doesn't change them.
fn string(text: &str, crlf: bool) -> Value {
    let escaped = (crlf && text.contains('\n'))
        .then(|| serde_json::to_string(text).ok()?.parse::<Value>().ok())
        .flatten();
    escaped.unwrap_or_else(|| Value::from(text))
}

#[cfg(test)]
mod tests;
