//! Config transfer described by the reviewed cutover plan.

use std::io;
use std::path::Path;

use ensemblr_core::config::{self, Loaded};
use ensemblr_core::cutover::{ConfigDigest, CutoverConfig};
use ensemblr_protocol::{CutoverApplyProblem, CutoverFailure, Failure};
use serde_json::{Map, Value};

use crate::{config::Config, files};

use super::evidence;

/// A config change prepared from the exact reviewed source and destination.
#[derive(Default)]
pub(super) struct Transfer {
    pub(super) keys: CutoverConfig,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}

impl Transfer {
    /// Plans missing, schema-valid keys from `source` for `config`'s destination.
    pub(super) fn plan(config: &Config, source: &[u8]) -> Result<Self, Failure> {
        if evidence::shared_config(config) || source.is_empty() {
            return Ok(Self::default());
        }
        let source = load(source)?;
        let before = read(&config.places.config_file()).map_err(config_error)?;
        let destination = load(before.as_deref().unwrap_or(b"{}"))?;
        if destination
            .raw
            .get("schemaVersion")
            .is_some_and(|version| *version != 1)
        {
            return Err(invalid_config());
        }
        let mut next = destination.raw.clone();
        let mut keys = CutoverConfig {
            destination_digest: before.as_deref().map(ConfigDigest::of),
            ..CutoverConfig::default()
        };
        let source_keys = source.raw.as_object().ok_or_else(invalid_config)?;
        let next_keys = next.as_object_mut().ok_or_else(invalid_config)?;
        let invalid = |key: &str, value: &Value| {
            !valid_compatibility_value(key, value)
                || source
                    .diagnostics
                    .iter()
                    .any(|note| related(&note.path, key))
        };
        merge(source_keys, next_keys, "", "$", &invalid, &mut keys);
        let after = candidate(&destination, &next, &mut keys)?;
        Ok(Self {
            keys,
            before,
            after,
        })
    }

    /// Installs the prepared config at `path` only if the reviewed bytes remain.
    pub(super) fn install(self, path: &Path) -> Result<(), Failure> {
        let Some(after) = self.after else {
            return Ok(());
        };
        if files::write_atomic_if(path, &after, || Ok(read(path)? == self.before))
            .map_err(config_error)?
        {
            Ok(())
        } else {
            Err(config_error(io::Error::other(
                "cutover destination config changed",
            )))
        }
    }
}

/// Merges absent entries and records each disposition at its JSON pointer.
fn merge(
    source: &Map<String, Value>,
    destination: &mut Map<String, Value>,
    path: &str,
    diagnostic_path: &str,
    invalid: &impl Fn(&str, &Value) -> bool,
    report: &mut CutoverConfig,
) {
    for (name, value) in source {
        let pointer = format!("{path}/{}", name.replace('~', "~0").replace('/', "~1"));
        let key = ensemblr_core::diagnostic_child_path(diagnostic_path, name);
        match (destination.get_mut(name), value) {
            (Some(Value::Object(existing)), Value::Object(children)) if !children.is_empty() => {
                merge(children, existing, &pointer, &key, invalid, report);
            }
            (Some(_), _) => report.kept.push(pointer),
            (None, Value::Object(children)) if !children.is_empty() => {
                let mut added = Map::new();
                merge(children, &mut added, &pointer, &key, invalid, report);
                if !added.is_empty() {
                    destination.insert(name.clone(), Value::Object(added));
                }
            }
            (None, _) if invalid(&key, value) => report.skipped.push(pointer),
            (None, _) => {
                destination.insert(name.clone(), value.clone());
                report.imported.push(pointer);
            }
        }
    }
}

/// Validates the schema values the Settings reader deliberately passes through.
fn valid_compatibility_value(path: &str, value: &Value) -> bool {
    match path {
        "$.$schema" => value.is_string(),
        "$.ui" => value.is_object(),
        "$.ui.theme" => config::patch::validate(config::spec::SettingId::Theme, value).is_ok(),
        other => !other.starts_with("$.ui.") && !other.starts_with("$.ui["),
    }
}

/// Whether a schema diagnostic at `path` concerns the proposed diagnostic `key`.
fn related(path: &str, key: &str) -> bool {
    path == "$"
        || path == key
        || path
            .strip_prefix(key)
            .is_some_and(|tail| tail.starts_with(['.', '[']))
        || key
            .strip_prefix(path)
            .is_some_and(|tail| tail.starts_with(['.', '[']))
}

/// Encodes `next` if it imports keys without adding destination diagnostics.
fn candidate(
    destination: &Loaded,
    next: &Value,
    keys: &mut CutoverConfig,
) -> Result<Option<Vec<u8>>, Failure> {
    if keys.imported.is_empty() {
        return Ok(None);
    }
    let mut bytes = serde_json::to_vec_pretty(next).map_err(config_error)?;
    bytes.push(b'\n');
    if load(&bytes)?
        .diagnostics
        .iter()
        .any(|note| !destination.diagnostics.contains(note))
    {
        keys.skipped.append(&mut keys.imported);
        return Ok(None);
    }
    Ok(Some(bytes))
}

/// Parses `bytes` using the same configuration validator as Settings.
fn load(bytes: &[u8]) -> Result<Loaded, Failure> {
    config::parse(std::str::from_utf8(bytes).map_err(config_error)?).map_err(config_error)
}

/// Reads the optional bounded Rust config at `path`.
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match files::read_small(path, files::SMALL_FILE_MAX) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Ok(None) => Err(io::Error::other("destination config is not a file")),
        other => other,
    }
}

/// Logs `error` and returns the cutover config failure.
fn config_error(error: impl std::fmt::Display) -> Failure {
    tracing::warn!(%error, "couldn't transfer cutover config");
    invalid_config()
}

/// Returns the typed failure for a config which cannot be transferred.
fn invalid_config() -> Failure {
    Failure::Cutover(CutoverFailure::Apply {
        detail: CutoverApplyProblem::Config,
    })
}
