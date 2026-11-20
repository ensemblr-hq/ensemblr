//! Each setting's value and where it comes from (phase 15 §1.3): the
//! managed layer, then `config.json`'s `app` (or `environment`,
//! `security`, `repositoryDefaults`), then `ui.theme` for the theme only,
//! then the built-in value. A field that doesn't validate falls back on its
//! own, with its diagnostic (ADR 0107).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Loaded;
use super::patch::{set, validate};
use super::spec::{SPECS, SettingId, Spec};

/// Where a setting's value comes from, highest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// `managed.values`, or `app`'s value under a `managed.locked` lock.
    Managed,
    /// `config.json`.
    Config,
    /// `ui.theme`, Ensemblr 0.2's older place for the theme.
    LegacyUi,
    /// The built-in value: the schema's default.
    BuiltIn,
}

/// One setting as it is now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resolved {
    /// Which.
    pub id: SettingId,
    /// Its value, as `config.json` writes it.
    pub value: Value,
    /// Where it comes from.
    pub source: Source,
    /// `managed.locked` locks it: nothing may change it.
    pub locked: bool,
}

/// Every setting in [`SettingId::ALL`]'s order, from `loaded`: the built-in
/// value wherever the file sets nothing usable.
#[must_use]
pub fn resolve(loaded: &Loaded) -> Vec<Resolved> {
    resolve_raw(&loaded.raw)
}

/// [`resolve`] over the file's raw value. A file whose top isn't an object,
/// or whose `schemaVersion` isn't 1, sets nothing, the managed layer
/// included.
#[must_use]
pub fn resolve_raw(raw: &Value) -> Vec<Resolved> {
    let readable = readable(raw);
    SPECS
        .iter()
        .map(|spec| {
            if readable {
                one(raw, spec)
            } else {
                built_in(spec, false)
            }
        })
        .collect()
}

/// Whether this version reads `raw`: an object whose `schemaVersion`, if
/// it has one, is 1.
fn readable(raw: &Value) -> bool {
    raw.as_object().is_some_and(|root| {
        root.get("schemaVersion")
            .is_none_or(|version| *version == 1)
    })
}

/// `raw` as the daemon acts on it, for the readers that take the file's
/// JSON: nothing from a file this version can't read; `managed.values`
/// laid over `app` wherever `managed.locked` locks a key, also one no
/// [`SettingId`] names (`app.agentControl`, whose reader checks each field);
/// and each setting that is locked, or whose value the resolver refused, at
/// its `resolved` value, so they agree with what Settings shows (ADR 0107).
pub(super) fn effective(raw: &Value, resolved: &[Resolved]) -> Value {
    if !readable(raw) {
        return Value::Object(serde_json::Map::new());
    }
    let mut effective = raw.clone();
    if let (Some(locked), Some(values), Some(root)) = (
        raw.pointer("/managed/locked"),
        raw.pointer("/managed/values"),
        effective.as_object_mut(),
    ) {
        let app = root
            .entry("app")
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        lay(app, locked, values);
    }
    for setting in resolved {
        let refused = at(raw, setting.id.segments()).is_some_and(|value| *value != setting.value);
        if setting.locked || refused {
            set(&mut effective, setting.id, setting.value.clone());
        }
    }
    effective
}

/// `values` over `node` wherever `locked`, a tree of the same shape, is
/// `true`.
fn lay(node: &mut Value, locked: &Value, values: &Value) {
    match locked {
        Value::Bool(true) => merge(node, values),
        Value::Object(keys) => {
            for (key, locked) in keys {
                let Some(values) = values.get(key) else {
                    continue;
                };
                if !node.is_object() {
                    *node = Value::Object(serde_json::Map::new());
                }
                if let Some(object) = node.as_object_mut() {
                    lay(
                        object.entry(key.as_str()).or_insert(Value::Null),
                        locked,
                        values,
                    );
                }
            }
        }
        _ => {}
    }
}

/// `values` over `node`, key by key where both are objects.
fn merge(node: &mut Value, values: &Value) {
    match (node.as_object_mut(), values.as_object()) {
        (Some(node), Some(values)) => {
            for (key, value) in values {
                merge(node.entry(key.as_str()).or_insert(Value::Null), value);
            }
        }
        _ => *node = values.clone(),
    }
}

fn one(raw: &Value, spec: &Spec) -> Resolved {
    let unlocked = found(raw, spec.id)
        .map(|value| (value, Source::Config))
        .or_else(|| legacy(raw, spec.id).map(|value| (value, Source::LegacyUi)));
    if !locked(raw, spec.id) {
        return unlocked.map_or_else(
            || built_in(spec, false),
            |(value, source)| Resolved {
                id: spec.id,
                value: value.clone(),
                source,
                locked: false,
            },
        );
    }
    // Locked: `managed.values`, else what the user set, else the built-in.
    managed_value(raw, spec.id)
        .or(unlocked.map(|(value, _)| value))
        .map_or_else(
            || built_in(spec, true),
            |value| Resolved {
                id: spec.id,
                value: value.clone(),
                source: Source::Managed,
                locked: true,
            },
        )
}

fn built_in(spec: &Spec, locked: bool) -> Resolved {
    Resolved {
        id: spec.id,
        value: (spec.default)(),
        source: Source::BuiltIn,
        locked,
    }
}

/// The value at `id`'s key, if it is one `id` takes.
fn found(raw: &Value, id: SettingId) -> Option<&Value> {
    at(raw, id.segments()).filter(|value| validate(id, value).is_ok())
}

/// `ui.theme`, for the theme only.
fn legacy(raw: &Value, id: SettingId) -> Option<&Value> {
    (id == SettingId::Theme)
        .then(|| at(raw, ["ui", "theme"].into_iter()))
        .flatten()
        .filter(|value| validate(id, value).is_ok())
}

/// `managed.values`' value for `id`, if it is one `id` takes.
fn managed_value(raw: &Value, id: SettingId) -> Option<&Value> {
    let path = app_path(id)?;
    at(raw, ["managed", "values"].into_iter().chain(path))
        .filter(|value| validate(id, value).is_ok())
}

/// `id`'s key under `app`, which the managed trees mirror: `general`,
/// `language` for `app.general.language`; `None` for a key outside `app`,
/// which nothing can lock.
pub(super) fn app_path(id: SettingId) -> Option<impl Iterator<Item = &'static str>> {
    let mut segments = id.segments();
    (segments.next() == Some("app")).then_some(segments)
}

/// Whether `managed.locked` locks `id`: `true` at its key, or at a group
/// of keys it is in (`{ "general": true }` locks all of `app.general`).
#[must_use]
pub fn locked(raw: &Value, id: SettingId) -> bool {
    let Some(path) = app_path(id) else {
        return false;
    };
    let mut node = at(raw, ["managed", "locked"].into_iter());
    for segment in path {
        match node {
            Some(Value::Bool(true)) => return true,
            Some(Value::Object(map)) => node = map.get(segment),
            _ => return false,
        }
    }
    node == Some(&Value::Bool(true))
}

fn at<'a, 's>(raw: &'a Value, mut segments: impl Iterator<Item = &'s str>) -> Option<&'a Value> {
    segments.try_fold(raw, |node, segment| node.get(segment))
}

/// The setting a diagnostic's JSON path is about: `$.app.general.language`,
/// `$.environment.BAD-NAME` or `$.managed.values.general.language` are all
/// about one; `$.repositoryRules[0]` is about none.
#[must_use]
pub fn setting_at(path: &str) -> Option<SettingId> {
    let key = path.strip_prefix("$.")?;
    let key = ["managed.values.", "managed.locked."]
        .iter()
        .find_map(|prefix| key.strip_prefix(prefix))
        .map_or_else(|| key.to_owned(), |rest| format!("app.{rest}"));
    SettingId::ALL.iter().copied().find(|id| {
        key.strip_prefix(id.key())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    })
}

/// The value a diagnostic's JSON path points at in `raw`: `$`, then
/// `.key`, `["key"]` and `[index]` steps, as the readers write them.
#[must_use]
pub fn value_at<'a>(raw: &'a Value, path: &str) -> Option<&'a Value> {
    let mut rest = path.strip_prefix('$')?;
    let mut node = raw;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix('.') {
            let end = after.find(['.', '[']).unwrap_or(after.len());
            let (key, next) = after.split_at_checked(end)?;
            node = node.get(key)?;
            rest = next;
        } else if rest.starts_with("[\"") {
            let quoted = rest.strip_prefix('[')?;
            let mut stream = serde_json::Deserializer::from_str(quoted).into_iter::<String>();
            let key = stream.next()?.ok()?;
            node = node.get(&key)?;
            rest = quoted.get(stream.byte_offset()..)?.strip_prefix(']')?;
        } else {
            let (index, next) = rest.strip_prefix('[')?.split_once(']')?;
            node = node.get(index.parse::<usize>().ok()?)?;
            rest = next;
        }
    }
    Some(node)
}

#[cfg(test)]
mod tests;
