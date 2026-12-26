//! Rewriting what the Issue pickup pane edits, the pickup blocks and the
//! three scope lists, in place (ADR 0275). Only a key whose parsed value
//! changes is written.

use std::collections::BTreeMap;

use toml_edit::{Array, Item, Table, TableLike, Value};

use super::EditRefused;
use super::edit::{block, open, put, render};
use super::parse::parse;
use crate::automation::AutomationName;
use crate::automation::declaration::{Action, Automation};
use crate::automation::pickup::{PickupLimit, PickupScope, PickupSettings};

/// [`super::edit_pickup`].
pub(super) fn write(original: Option<&str>, next: &PickupSettings) -> Result<String, EditRefused> {
    let mut document = open(original)?;
    let read = original
        .map(|text| parse(text).settings)
        .unwrap_or_default();
    let before = PickupSettings::of(&read);
    let root = document.as_table_mut();
    write_blocks(root, &before.pickups, &next.pickups)?;
    write_scope(root, &before.scope, &next.scope);
    Ok(keep_schema(original, render(original, &document)))
}

/// Makes the `[automations.<name>]` tables of `root` that were pickups
/// (`before`) say `next`, and adds the new ones after the last.
///
/// # Errors
///
/// [`EditRefused::NameTaken`] when a new pickup's name is already a block.
fn write_blocks(
    root: &mut Table,
    before: &BTreeMap<AutomationName, Automation>,
    next: &BTreeMap<AutomationName, Automation>,
) -> Result<(), EditRefused> {
    if before == next {
        return Ok(());
    }
    if !root.contains_key("automations") {
        let mut tables = Table::new();
        tables.set_implicit(true);
        root.insert("automations", Item::Table(tables));
    }
    let Some(blocks) = block(root, "automations") else {
        return Ok(());
    };
    for name in before.keys().filter(|name| !next.contains_key(name)) {
        blocks.remove(&name.to_string());
    }
    for (name, automation) in next {
        let old = before.get(name);
        let name = name.to_string();
        if old.is_none() && blocks.contains_key(&name) {
            return Err(EditRefused::NameTaken { name });
        }
        if old != Some(automation)
            && let Some(table) = block(blocks, &name)
        {
            write_block(table, old, automation);
        }
    }
    Ok(())
}

/// Writes the keys of the pickup `next` whose values differ from `old`, the
/// block as it was read, or all of them into a new block.
fn write_block(table: &mut dyn TableLike, old: Option<&Automation>, next: &Automation) {
    let Action::Pickup {
        issues,
        prompt,
        max_active,
    } = &next.action
    else {
        return;
    };
    let was = old.and_then(|old| match &old.action {
        Action::Pickup {
            issues,
            prompt,
            max_active,
        } => Some((issues, prompt, max_active)),
        Action::Command { .. } => None,
    });
    if was.map(|was| was.0) != Some(issues) {
        put(table, "issues", Some(Value::from(issues.as_str())), false);
    }
    if was.map(|was| was.1) != Some(prompt) {
        put(table, "prompt", Some(Value::from(prompt.as_str())), false);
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
        put(
            table,
            "max_active",
            Some(value),
            *max_active == PickupLimit::DEFAULT,
        );
    }
}

/// Writes each scope list that differs from `before`: an empty one loses its
/// key, and a table is made only for a list with something in it.
fn write_scope(root: &mut Table, before: &PickupScope, next: &PickupScope) {
    let lists = [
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
    ];
    for (name, key, before, next) in lists {
        if before == next {
            continue;
        }
        if next.is_empty() {
            if let Some(table) = root.get_mut(name).and_then(Item::as_table_like_mut) {
                table.remove(key);
            }
        } else if let Some(table) = block(root, name) {
            let value = list(table.get(key).and_then(Item::as_array), next);
            put(table, key, Some(value), false);
        }
    }
}

/// `names` as an array laid out like `old`: an entry it already had keeps its
/// spelling and its comments.
fn list(old: Option<&Array>, names: &[String]) -> Value {
    let mut array = old.cloned().unwrap_or_default();
    array.clear();
    for name in names {
        let kept = old.and_then(|old| old.iter().find(|value| value.as_str() == Some(name)));
        let Some(mut value) = kept.cloned() else {
            array.push(name.as_str());
            continue;
        };
        let spaced = value
            .decor()
            .prefix()
            .and_then(|prefix| prefix.as_str())
            .is_some_and(|prefix| prefix == " ");
        if array.is_empty() && spaced {
            value.decor_mut().set_prefix("");
        }
        array.push_formatted(value);
    }
    Value::Array(array)
}

/// `text` with the `#:schema` line of `original` still first: it belongs to
/// the first table, so removing that table would take it along.
fn keep_schema(original: Option<&str>, text: String) -> String {
    match original
        .and_then(|original| original.lines().next())
        .filter(|line| line.starts_with("#:schema"))
    {
        Some(line) if !text.starts_with(line) => format!("{line}\n{text}"),
        _ => text,
    }
}

#[cfg(test)]
mod tests;
