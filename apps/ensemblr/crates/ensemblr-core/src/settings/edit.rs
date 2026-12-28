//! Rewriting `[scripts]` or `[infisical]` in place with `toml_edit`: a
//! value that didn't change keeps its bytes, one that did keeps its
//! comments, and nothing outside the block moves.

use toml_edit::{DocumentMut, Item, Table, TableLike, Value};

use super::parse::{self, location};
use super::{EditRefused, Infisical, RunIcon, RunMode, RunScript, SCHEMA_LINE, Scripts};
use crate::diagnostics::is_uri;

/// [`super::edit_scripts`]: `original` with `[scripts]` replaced by
/// `scripts`.
///
/// Only run scripts the reader modelled may be dropped: a table it couldn't
/// model (extension keys, no command) is the user's to keep.
///
/// # Errors
///
/// As [`super::edit_scripts`].
pub(super) fn scripts(original: Option<&str>, scripts: &Scripts) -> Result<String, EditRefused> {
    let mut document = open(original)?;
    let modelled: Vec<String> = original
        .map(|text| parse::parse(text).settings.scripts.run)
        .unwrap_or_default()
        .into_iter()
        .map(|script| script.name)
        .collect();
    write_scripts(document.as_table_mut(), scripts, &modelled);
    Ok(render(original, &document))
}

/// [`super::edit_infisical`].
pub(super) fn infisical(
    original: Option<&str>,
    infisical: Option<&Infisical>,
) -> Result<String, EditRefused> {
    let mut document = open(original)?;
    let root = document.as_table_mut();
    match infisical {
        None => {
            root.remove("infisical");
        }
        Some(infisical) => {
            if let Some(table) = block(root, "infisical") {
                write_infisical(table, infisical);
            }
        }
    }
    Ok(render(original, &document))
}

/// `original` as a document, or an empty one for a new file.
pub(super) fn open(original: Option<&str>) -> Result<DocumentMut, EditRefused> {
    let Some(text) = original else {
        return Ok(DocumentMut::new());
    };
    text.parse().map_err(|error: toml_edit::TomlError| {
        let (line, column) = location(text, error.span().map_or(0, |span| span.start));
        EditRefused::Unparseable { line, column }
    })
}

/// The file's new text; a new file starts with [`SCHEMA_LINE`].
pub(super) fn render(original: Option<&str>, document: &DocumentMut) -> String {
    let body = document.to_string();
    match original {
        Some(_) => body,
        None if body.is_empty() => format!("{SCHEMA_LINE}\n"),
        None => format!("{SCHEMA_LINE}\n\n{body}"),
    }
}

fn write_scripts(root: &mut Table, scripts: &Scripts, modelled: &[String]) {
    let existed = root.contains_key("scripts");
    let Some(table) = block(root, "scripts") else {
        return;
    };
    put(
        table,
        "setup",
        scripts.setup.as_deref().map(Value::from),
        false,
    );
    put(
        table,
        "archive",
        scripts.archive.as_deref().map(Value::from),
        false,
    );
    write_run(table, &scripts.run, modelled);
    let run_mode = scripts
        .run_mode
        .map(|mode| Value::from(run_mode_name(mode)));
    put(table, "run_mode", run_mode, false);
    let auto_run = scripts.auto_run_after_setup.map(Value::from);
    put(table, "auto_run_after_setup", auto_run, false);
    if !existed && table.is_empty() {
        root.remove("scripts");
    }
}

/// `scripts.run`: kept as a single string while it still says the same
/// thing, otherwise one table per script. Only tables named in `modelled`
/// (what the reader saw before) are removed when `run` no longer has them. A
/// new table has no position of its own, so the document writes it after the
/// table before it in `scripts`: the last existing script.
fn write_run(scripts: &mut dyn TableLike, run: &[RunScript], modelled: &[String]) {
    let single = scripts.get("run").is_some_and(Item::is_str);
    if let [only] = run
        && single
        && only.name == "run"
        && only.icon == RunIcon::Play
        && only.available_in.is_none()
    {
        put(
            scripts,
            "run",
            Some(Value::from(only.command.as_str())),
            false,
        );
        return;
    }
    if run.is_empty() {
        let emptied = match scripts.get_mut("run") {
            Some(item) if item.is_str() => !modelled.is_empty(),
            Some(item) => item.as_table_like_mut().is_some_and(|tables| {
                drop_gone(tables, run, modelled);
                tables.is_empty()
            }),
            None => false,
        };
        if emptied {
            scripts.remove("run");
        }
        return;
    }
    if !scripts.get("run").is_some_and(Item::is_table_like) {
        let mut tables = Table::new();
        tables.set_implicit(true);
        scripts.insert("run", Item::Table(tables));
    }
    let Some(tables) = scripts.get_mut("run").and_then(Item::as_table_like_mut) else {
        return;
    };
    drop_gone(tables, run, modelled);
    for script in run {
        if let Some(table) = block(tables, &script.name) {
            write_run_script(table, script);
        }
    }
}

/// Removes the modelled tables `run` no longer lists.
fn drop_gone(tables: &mut dyn TableLike, run: &[RunScript], modelled: &[String]) {
    for name in modelled {
        if !run.iter().any(|script| script.name == *name) {
            tables.remove(name);
        }
    }
}

fn write_run_script(table: &mut dyn TableLike, script: &RunScript) {
    put(
        table,
        "command",
        Some(Value::from(script.command.as_str())),
        false,
    );
    let icon = Value::from(icon_name(script.icon));
    put(table, "icon", Some(icon), script.icon == RunIcon::Play);
    put(
        table,
        "default",
        Some(Value::from(script.default)),
        !script.default,
    );
    let available_in = script
        .available_in
        .as_ref()
        .map(|places| Value::Array(places.iter().map(String::as_str).collect()));
    put(table, "available_in", available_in, false);
}

fn write_infisical(table: &mut dyn TableLike, infisical: &Infisical) {
    let text = |value: Option<&String>| value.map(|value| Value::from(value.as_str()));
    put(
        table,
        "project_id",
        text(Some(&infisical.project_id)),
        false,
    );
    put(
        table,
        "environment",
        text(Some(&infisical.environment)),
        false,
    );
    put(table, "path", text(infisical.path.as_ref()), false);
    put(
        table,
        "recursive",
        infisical.recursive.map(Value::from),
        false,
    );
    put(table, "site_url", text(infisical.site_url.as_ref()), false);
    put(
        table,
        "project_name",
        text(infisical.project_name.as_ref()),
        false,
    );
}

/// The table `key` of `parent`, made one if it is missing or something
/// else.
pub(super) fn block<'a>(parent: &'a mut dyn TableLike, key: &str) -> Option<&'a mut dyn TableLike> {
    if !parent.get(key).is_some_and(Item::is_table_like) {
        parent.insert(key, toml_edit::table());
    }
    parent.get_mut(key)?.as_table_like_mut()
}

/// Sets `key` to `value`, or removes it for `None`. An equal value keeps
/// its bytes, a changed one its comments. A value that is the key's
/// default (`is_default`) is written only where the file already has it.
///
/// Nothing to write leaves a value the reader skipped ([`is_read`]) where
/// it is: it is the user's to fix.
///
/// - `table`: the block that holds the key.
/// - `key`: the key to set.
/// - `value`: what it should say, `None` for nothing.
/// - `is_default`: whether `value` is what the key means when absent.
pub(super) fn put(table: &mut dyn TableLike, key: &str, value: Option<Value>, is_default: bool) {
    let unchanged = match (table.get(key), &value) {
        (Some(Item::Value(old)), Some(new)) => same(old, new),
        _ => false,
    };
    if unchanged {
        return;
    }
    match value {
        Some(mut new) if !is_default => {
            if let Some(Item::Value(old)) = table.get_mut(key) {
                *new.decor_mut() = old.decor().clone();
                *old = new;
            } else {
                table.insert(key, Item::Value(new));
            }
        }
        _ => {
            if table.get(key).is_some_and(|old| is_read(key, old)) {
                table.remove(key);
            }
        }
    }
}

/// Whether the reader takes `old` as the value of `key`, rather than
/// skipping it with a diagnostic.
///
/// - `key`: a key [`put`] writes.
/// - `old`: what the file has there.
///
/// Returns `false` for the wrong type, an unknown icon, an unknown run mode
/// or a `site_url` that is no URI.
fn is_read(key: &str, old: &Item) -> bool {
    let Some(old) = old.as_value() else {
        return false;
    };
    match key {
        "icon" => old.as_str().and_then(parse::run_icon).is_some(),
        "run_mode" => old.as_str().and_then(parse::run_mode).is_some(),
        "site_url" => old.as_str().is_some_and(is_uri),
        "default" | "auto_run_after_setup" | "recursive" => old.is_bool(),
        "available_in" => old
            .as_array()
            .is_some_and(|items| items.iter().all(Value::is_str)),
        _ => old.is_str(),
    }
}

/// Whether two values say the same, however they are spelt.
fn same(old: &Value, new: &Value) -> bool {
    match (old, new) {
        (Value::String(old), Value::String(new)) => old.value() == new.value(),
        (Value::Boolean(old), Value::Boolean(new)) => old.value() == new.value(),
        (Value::Array(old), Value::Array(new)) => {
            old.len() == new.len() && old.iter().zip(new.iter()).all(|(old, new)| same(old, new))
        }
        _ => false,
    }
}

fn run_mode_name(mode: RunMode) -> &'static str {
    match mode {
        RunMode::Concurrent => "concurrent",
        RunMode::Nonconcurrent => "nonconcurrent",
    }
}

/// The name settings.toml's schema gives `icon`, such as `shield-check`.
#[must_use]
pub fn icon_name(icon: RunIcon) -> String {
    match serde_json::to_value(icon) {
        Ok(serde_json::Value::String(name)) => name,
        _ => "play".to_owned(),
    }
}
