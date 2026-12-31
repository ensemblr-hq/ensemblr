//! Changing `config.json` one key at a time (phase 15 §2.1): a change is
//! checked against its [`super::spec::Spec`], then applied to the file's
//! raw value, so keys this crate doesn't model, and keys it can't read,
//! survive every write.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Number, Value};

use super::spec::{Kind, SettingId};
use crate::diagnostics::{DiagnosticCode, Format, ValueKind, is_uri, is_variable_name};

/// One change: a setting's new value, or `None` to remove the key so its
/// default fills in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigChange {
    /// Which.
    pub id: SettingId,
    /// Its new value; `None` removes it.
    pub value: Option<Value>,
}

/// Why a patch wasn't applied. Nothing is written when one change is
/// refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PatchRefusal {
    /// `managed.locked` locks it.
    #[error("{} is locked", .0.key())]
    Locked(SettingId),
    /// The value isn't one the setting takes.
    #[error("{key}: {code}", key = .0.key(), code = .1)]
    Invalid(SettingId, DiagnosticCode),
}

/// The roles `roleAssignments` names.
const ROLES: [&str; 5] = ["sage", "coder", "builder", "grunt", "explorer"];

/// The Harnesses a role assignment runs on: the schema's two, and Codex
/// (phase 15 Q10).
const RUNTIMES: [&str; 4] = ["pi", "claude", "codex", "muse"];

/// Whether `value` is one `id` takes, by its spec's kind.
///
/// # Errors
///
/// The diagnostic the value would get.
pub fn validate(id: SettingId, value: &Value) -> Result<(), DiagnosticCode> {
    let Some(spec) = id.spec() else {
        return Err(DiagnosticCode::UnknownKey);
    };
    check(spec.kind, value)
}

fn check(kind: Kind, value: &Value) -> Result<(), DiagnosticCode> {
    match kind {
        Kind::Bool => typed(value.is_boolean(), ValueKind::Boolean),
        Kind::Choice(choices) => choice(value, choices),
        Kind::Int { min, max } => integer(value, min, max),
        Kind::Fraction { min, max } => fraction(value, min, max),
        Kind::Text => string(value).map(drop),
        Kind::OptText | Kind::ModelId | Kind::ThinkingId => {
            nullable(value, |v| string(v).map(drop))
        }
        Kind::Uri => uri(value),
        Kind::DateTime => nullable(value, date_time),
        Kind::Strings => strings(value).map(drop),
        Kind::EnvMap => environment(value),
        Kind::RoleAssignments => role_assignments(value),
        Kind::ToolNames { mcp_only } => tool_names(value, mcp_only),
        Kind::Executable => executable(value),
    }
}

fn typed(ok: bool, expected: ValueKind) -> Result<(), DiagnosticCode> {
    if ok {
        Ok(())
    } else {
        Err(DiagnosticCode::WrongType { expected })
    }
}

fn string(value: &Value) -> Result<&str, DiagnosticCode> {
    value.as_str().ok_or(DiagnosticCode::WrongType {
        expected: ValueKind::String,
    })
}

fn nullable(
    value: &Value,
    check: impl Fn(&Value) -> Result<(), DiagnosticCode>,
) -> Result<(), DiagnosticCode> {
    if value.is_null() {
        Ok(())
    } else {
        check(value)
    }
}

fn choice(value: &Value, choices: &[&str]) -> Result<(), DiagnosticCode> {
    let text = string(value)?;
    if choices.contains(&text) {
        Ok(())
    } else {
        Err(DiagnosticCode::InvalidValue)
    }
}

fn integer(value: &Value, min: i64, max: i64) -> Result<(), DiagnosticCode> {
    typed(value.is_number(), ValueKind::Number)?;
    let out_of_range = DiagnosticCode::OutOfRange {
        min: Number::from(min),
        max: Number::from(max),
    };
    match value.as_i64() {
        Some(number) if (min..=max).contains(&number) => Ok(()),
        Some(_) => Err(out_of_range),
        // Too large for an i64, so out of every range a setting has.
        None if value.is_u64() => Err(out_of_range),
        None => Err(DiagnosticCode::InvalidValue),
    }
}

fn fraction(value: &Value, min: f64, max: f64) -> Result<(), DiagnosticCode> {
    let number = value.as_f64().ok_or(DiagnosticCode::WrongType {
        expected: ValueKind::Number,
    })?;
    if (min..=max).contains(&number) {
        Ok(())
    } else {
        Err(DiagnosticCode::OutOfRange {
            min: finite(min),
            max: finite(max),
        })
    }
}

/// A spec's bound as JSON; every bound is finite.
fn finite(bound: f64) -> Number {
    Number::from_f64(bound).unwrap_or_else(|| Number::from(0))
}

/// An absolute URI: a scheme, `:`, and more, without whitespace.
fn uri(value: &Value) -> Result<(), DiagnosticCode> {
    if is_uri(string(value)?) {
        Ok(())
    } else {
        Err(DiagnosticCode::BadFormat {
            format: Format::Uri,
        })
    }
}

/// An RFC 3339 date and time: `2026-10-24T14:02:00Z`, a fraction of a
/// second and an offset allowed.
fn date_time(value: &Value) -> Result<(), DiagnosticCode> {
    if is_date_time(string(value)?) {
        Ok(())
    } else {
        Err(DiagnosticCode::BadFormat {
            format: Format::DateTime,
        })
    }
}

fn is_date_time(text: &str) -> bool {
    let at = |index: usize| text.as_bytes().get(index).copied();
    let digits = |from: usize, to: usize| -> Option<u32> {
        text.get(from..to)
            .filter(|part| part.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|part| part.parse().ok())
    };
    let separators = at(4) == Some(b'-')
        && at(7) == Some(b'-')
        && matches!(at(10), Some(b'T' | b't'))
        && at(13) == Some(b':')
        && at(16) == Some(b':');
    let fields = (
        digits(0, 4),
        digits(5, 7),
        digits(8, 10),
        digits(11, 13),
        digits(14, 16),
        digits(17, 19),
    );
    let (Some(_), Some(month), Some(day), Some(hour), Some(minute), Some(second)) = fields else {
        return false;
    };
    let in_range = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second <= 60;
    separators
        && in_range
        && text
            .get(19..)
            .is_some_and(|rest| is_offset(fraction_end(rest)))
}

/// `rest` after a fraction of a second, if it starts with one.
fn fraction_end(rest: &str) -> &str {
    rest.strip_prefix('.').map_or(rest, |fraction| {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            rest
        } else {
            fraction.get(digits..).unwrap_or(rest)
        }
    })
}

/// `Z`, or `+HH:MM` / `-HH:MM`.
fn is_offset(text: &str) -> bool {
    if text.eq_ignore_ascii_case("z") {
        return true;
    }
    let at = |index: usize| text.as_bytes().get(index).copied();
    text.len() == 6
        && matches!(at(0), Some(b'+' | b'-'))
        && at(3) == Some(b':')
        && [1, 2, 4, 5]
            .iter()
            .all(|&index| at(index).is_some_and(|byte| byte.is_ascii_digit()))
}

fn strings(value: &Value) -> Result<Vec<&str>, DiagnosticCode> {
    let items = value.as_array().ok_or(DiagnosticCode::WrongType {
        expected: ValueKind::Array,
    })?;
    items.iter().map(string).collect()
}

fn environment(value: &Value) -> Result<(), DiagnosticCode> {
    let map = value.as_object().ok_or(DiagnosticCode::WrongType {
        expected: ValueKind::Table,
    })?;
    for (name, value) in map {
        if !is_variable_name(name) {
            return Err(DiagnosticCode::BadFormat {
                format: Format::EnvName,
            });
        }
        string(value)?;
    }
    Ok(())
}

fn role_assignments(value: &Value) -> Result<(), DiagnosticCode> {
    let items = value.as_array().ok_or(DiagnosticCode::WrongType {
        expected: ValueKind::Array,
    })?;
    items.iter().try_for_each(role_assignment)
}

/// One `{ modelId, roles, runtime }`, every key required, no other.
fn role_assignment(value: &Value) -> Result<(), DiagnosticCode> {
    let object = value.as_object().ok_or(DiagnosticCode::WrongType {
        expected: ValueKind::Table,
    })?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "modelId" | "roles" | "runtime"))
    {
        return Err(DiagnosticCode::UnknownKey);
    }
    let required = |key: &str| {
        object
            .get(key)
            .ok_or_else(|| DiagnosticCode::MissingRequired {
                key: key.to_owned(),
            })
    };
    if string(required("modelId")?)?.is_empty() {
        return Err(DiagnosticCode::EmptyValue);
    }
    if !strings(required("roles")?)?
        .iter()
        .all(|role| ROLES.contains(role))
    {
        return Err(DiagnosticCode::InvalidValue);
    }
    choice(required("runtime")?, &RUNTIMES)
}

fn tool_names(value: &Value, mcp_only: bool) -> Result<(), DiagnosticCode> {
    let names = strings(value)?;
    // `Skill` is the one other name the gate trusts (ADR 0170, `policy.rs`).
    if mcp_only
        && !names
            .iter()
            .all(|name| is_mcp_tool(name) || *name == "Skill")
    {
        return Err(DiagnosticCode::ToolNotMcp);
    }
    Ok(())
}

/// `mcp__<server>__<tool>`, both parts there.
fn is_mcp_tool(name: &str) -> bool {
    name.strip_prefix("mcp__")
        .and_then(|rest| rest.split_once("__"))
        .is_some_and(|(server, tool)| !server.is_empty() && !tool.is_empty())
}

/// A path that isn't blank. Leaving it out is how `PATH`'s is chosen, so
/// `null` isn't one.
fn executable(value: &Value) -> Result<(), DiagnosticCode> {
    if string(value)?.trim().is_empty() {
        Err(DiagnosticCode::EmptyValue)
    } else {
        Ok(())
    }
}

/// `raw`, the file as it was read, with `changes` applied: each key set or
/// removed at its dotted path, missing objects made on the way, everything
/// else as it was. `locked` says which settings `managed.locked` locks.
///
/// # Errors
///
/// The first change [`validate`] refuses, or one `locked` locks; the first
/// change when the file's `schemaVersion` isn't 1, which the reader ignores
/// whole (`super::Loaded`), so a write there would change nothing it reads.
pub fn apply(
    raw: &Value,
    changes: &[ConfigChange],
    locked: &dyn Fn(SettingId) -> bool,
) -> Result<Value, PatchRefusal> {
    if let (Some(found), Some(change)) = (
        raw.get("schemaVersion").filter(|found| **found != 1),
        changes.first(),
    ) {
        return Err(PatchRefusal::Invalid(
            change.id,
            DiagnosticCode::UnsupportedSchemaVersion {
                found: found.clone(),
            },
        ));
    }
    // A file whose top isn't an object holds no setting to keep.
    let mut next = if raw.is_object() {
        raw.clone()
    } else {
        Value::Object(Map::new())
    };
    for change in changes {
        if locked(change.id) {
            return Err(PatchRefusal::Locked(change.id));
        }
        match &change.value {
            Some(value) => {
                validate(change.id, value)
                    .map_err(|code| PatchRefusal::Invalid(change.id, code))?;
                set(&mut next, change.id, value.clone());
            }
            None => remove(&mut next, change.id),
        }
    }
    Ok(next)
}

/// Sets `id`'s key in `root`, making the objects on its way; one that
/// isn't an object holds nothing to keep and becomes one.
pub(super) fn set(root: &mut Value, id: SettingId, value: Value) {
    let segments: Vec<&str> = id.segments().collect();
    let Some((last, parents)) = segments.split_last() else {
        return;
    };
    let mut node = root;
    for segment in parents {
        let Some(map) = make_object(node) else {
            return;
        };
        node = map
            .entry((*segment).to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
    }
    if let Some(map) = make_object(node) {
        map.insert((*last).to_owned(), value);
    }
}

/// `node` as an object, made one if it isn't.
fn make_object(node: &mut Value) -> Option<&mut Map<String, Value>> {
    if !node.is_object() {
        *node = Value::Object(Map::new());
    }
    node.as_object_mut()
}

/// Removes `id`'s key from `root`, leaving its parents.
fn remove(root: &mut Value, id: SettingId) {
    let segments: Vec<&str> = id.segments().collect();
    let Some((last, parents)) = segments.split_last() else {
        return;
    };
    let parent = parents
        .iter()
        .try_fold(root, |node, segment| node.get_mut(*segment));
    if let Some(Value::Object(map)) = parent {
        map.remove(*last);
    }
}

#[cfg(test)]
mod tests;
