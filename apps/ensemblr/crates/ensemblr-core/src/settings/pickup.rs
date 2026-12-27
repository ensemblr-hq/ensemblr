//! Rewriting what the Issue pickup pane edits, the pickup blocks and the
//! three scope lists, in place (ADR 0275). Only a key whose parsed value
//! changes is written.

use std::collections::BTreeMap;

use toml_edit::{Array, DocumentMut, Item, Table, TableLike, Value};

use super::EditRefused;
use super::edit::{block, open, put, render};
use super::parse::parse;
use super::splice;
use crate::automation::AutomationName;
use crate::automation::declaration::{Action, Automation};
use crate::automation::pickup::{PickupLimit, PickupScope, PickupSettings};

mod list;

/// A scope list of the file: its table, its key, what was read and what to
/// write.
type ScopeList<'a> = (&'static str, &'static str, &'a [String], &'a [String]);

/// [`super::edit_pickup`].
pub(super) fn write(original: Option<&str>, next: &PickupSettings) -> Result<String, EditRefused> {
    let source = original.unwrap_or_default();
    let found = open(original)?;
    let read = original
        .map(|text| parse(text).settings)
        .unwrap_or_default();
    let before = PickupSettings::of(&read);
    check(found.as_table(), &before, next)?;
    let crlf = ends_lines_with_crlf(source);
    let text = splice::cut(source, &dropped(source, &before, next));
    let text = append_new(&text, &before, next, crlf)?;
    let mut document = open(Some(&text))?;
    let root = document.as_table_mut();
    write_blocks(root, &before.pickups, &next.pickups, crlf);
    write_scope(root, &before.scope, &next.scope)?;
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

/// The three scope lists of `before` and `next`.
fn lists<'a>(before: &'a PickupScope, next: &'a PickupScope) -> [ScopeList<'a>; 3] {
    [
        ("linear", "teams", &before.linear_teams, &next.linear_teams),
        (
            "linear",
            "projects",
            &before.linear_projects,
            &next.linear_projects,
        ),
        (
            "kaneo",
            "projects",
            &before.kaneo_projects,
            &next.kaneo_projects,
        ),
    ]
}

/// Refuses a change that would replace something in the file that the parser
/// didn't read, or take a name another block holds.
///
/// # Errors
///
/// [`EditRefused::Unwritable`] or [`EditRefused::NameTaken`].
fn check(root: &Table, before: &PickupSettings, next: &PickupSettings) -> Result<(), EditRefused> {
    let unwritable = |key: &str| EditRefused::Unwritable {
        key: key.to_owned(),
    };
    if before.pickups != next.pickups
        && let Some(item) = root.get("automations")
    {
        let blocks = item
            .as_table_like()
            .ok_or_else(|| unwritable("automations"))?;
        let taken = next
            .pickups
            .keys()
            .filter(|name| !before.pickups.contains_key(name))
            .map(ToString::to_string)
            .find(|name| blocks.contains_key(name));
        if let Some(name) = taken {
            return Err(EditRefused::NameTaken { name });
        }
    }
    for (section, key, before, next) in lists(&before.scope, &next.scope) {
        if before == next {
            continue;
        }
        let Some(item) = root.get(section) else {
            continue;
        };
        let table = item.as_table_like().ok_or_else(|| unwritable(section))?;
        let unread = before.is_empty()
            && table
                .get(key)
                .is_some_and(|item| !item.as_array().is_some_and(Array::is_empty));
        if unread {
            return Err(unwritable(&format!("{section}.{key}")));
        }
    }
    Ok(())
}

/// The paths of what `next` takes out of the file `source`: the pickup blocks
/// it lacks, the scope lists it empties and each limit and `batch` put back to
/// the default that no comment is about.
fn dropped(source: &str, before: &PickupSettings, next: &PickupSettings) -> Vec<Vec<String>> {
    let path = |keys: &[&str]| keys.iter().map(|key| (*key).to_owned()).collect::<Vec<_>>();
    let mut paths = Vec::new();
    for (block, old) in &before.pickups {
        let name = block.to_string();
        let Some(new) = next.pickups.get(block) else {
            paths.push(path(&["automations", &name]));
            continue;
        };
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
    let Ok(document) = source.parse::<DocumentMut>() else {
        return paths;
    };
    for (section, key, before, next) in lists(&before.scope, &next.scope) {
        let array = document
            .get(section)
            .and_then(|table| table.get(key))
            .and_then(Item::as_array);
        if before != next && next.is_empty() && !list::holds_notes(array) {
            paths.push(path(&[section, key]));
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

/// `text` with the tables it lacks for `next` written into it: each new
/// pickup after the last automation, and `[linear]` or `[kaneo]` at the end.
///
/// # Errors
///
/// [`EditRefused::Unparseable`] when `text` doesn't parse.
fn append_new(
    text: &str,
    before: &PickupSettings,
    next: &PickupSettings,
    crlf: bool,
) -> Result<String, EditRefused> {
    let document = open(Some(text))?;
    let mut text = text.to_owned();
    let inline = document.get("automations").is_some_and(Item::is_value);
    for (name, automation) in &next.pickups {
        if inline || before.pickups.contains_key(name) {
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
    for section in ["linear", "kaneo"] {
        let mut table = Table::new();
        for (_, key, _, next) in lists(&before.scope, &next.scope)
            .into_iter()
            .filter(|list| list.0 == section && !list.3.is_empty())
        {
            table.insert(key, Item::Value(next.iter().map(String::as_str).collect()));
        }
        if !document.contains_key(section) && !table.is_empty() {
            let mut added = DocumentMut::new();
            added.insert(section, Item::Table(table));
            text = splice::insert(&text, &added.to_string(), None);
        }
    }
    Ok(text)
}

/// Makes the `[automations.<name>]` tables of `root` that were pickups
/// (`before`) say `next`, and adds any the text couldn't take.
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

/// Writes the keys of the pickup `next` whose values differ from `old`, the
/// block as it was read, or all of them into a new block.
fn write_block(table: &mut dyn TableLike, old: Option<&Automation>, next: &Automation, crlf: bool) {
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
    if old.map(|old| old.every) != Some(next.every) {
        put(
            table,
            "every",
            Some(Value::from(next.every.to_string())),
            false,
        );
    }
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

/// Writes each scope list that differs from `before`: an empty one loses its
/// key, unless a note of no entry is in it.
///
/// # Errors
///
/// [`EditRefused::Unwritable`] when an entry that goes has a note set apart
/// from it.
fn write_scope(
    root: &mut Table,
    before: &PickupScope,
    next: &PickupScope,
) -> Result<(), EditRefused> {
    for (name, key, before, next) in lists(before, next) {
        if before == next {
            continue;
        }
        let array = root
            .get(name)
            .and_then(|table| table.get(key))
            .and_then(Item::as_array);
        if next.is_empty() && !list::holds_notes(array) {
            if let Some(table) = root.get_mut(name).and_then(Item::as_table_like_mut) {
                table.remove(key);
            }
            continue;
        }
        let value = list::rebuilt(array, next).ok_or_else(|| EditRefused::Unwritable {
            key: format!("{name}.{key}"),
        })?;
        if let Some(table) = block(root, name) {
            put(table, key, Some(value), false);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
