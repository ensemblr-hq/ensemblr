//! One patch of `config.json`, on a blocking thread, under the service's
//! write lock (phase 15 §2.2): read the bytes; refuse a file that doesn't
//! parse and leave it; check and apply the changes to its raw value;
//! serialize with the file's indent; read again right before the rename
//! and start over once if the file moved, then give up; write atomically.
//!
//! The rewrite keeps every key, the unknown ones too. Its key order is the
//! file's when `serde_json` keeps order (`preserve_order`, which GPUI's
//! build turns on) and sorted otherwise (phase 15 departure 10).

use std::io;
use std::path::{Path, PathBuf};

use ensemblr_core::config::patch::{ConfigChange, PatchRefusal, apply};
use ensemblr_core::config::resolve::locked;
use ensemblr_protocol::Failure;
use ensemblr_protocol::settings::{IoKind, SettingsFailure};
use serde::Serialize as _;
use serde_json::{Value, json};

use crate::files;

/// What a file the writer creates starts with (Ensemblr 0.2's guide,
/// chapter 11).
const SCHEMA: &str = "https://www.ensemblr.dev/schemas/config.schema.json";

/// The indent of a file that has none to copy.
const INDENT: &str = "  ";

/// How many times a patch reads the file before it gives up on a file
/// that keeps changing under it.
const ATTEMPTS: usize = 2;

/// Writes `changes` into the file at `path`: the bytes written, or `None`
/// when they change nothing. Calls `before_write` with the previous file
/// after confirming its revision, before replacing it. A snapshot path
/// returned by the callback belongs to this attempt and is discarded
/// if it retries or the original Settings file remains in place.
///
/// # Errors
///
/// A rejected patch, a changed file, or a failure to preserve or write it.
pub(super) fn patch(
    path: &Path,
    changes: &[ConfigChange],
    before_write: impl Fn(Option<&[u8]>) -> Result<Option<PathBuf>, Failure>,
) -> Result<Option<Vec<u8>>, Failure> {
    for _ in 0..ATTEMPTS {
        let before = read(path)?;
        let Some(bytes) = patched(path, before.as_deref(), changes)? else {
            return Ok(None);
        };
        if read(path)? != before {
            continue;
        }
        let snapshot = before_write(before.as_deref())?;
        if replace(path, &bytes, before.as_ref(), snapshot)? {
            return Ok(Some(bytes));
        }
    }
    Err(Failure::Settings(SettingsFailure::ConfigChangedOnDisk))
}

/// What the file at `path`, holding `before`, becomes with `changes`: its
/// new bytes, or `None` when an existing file already says the same.
///
/// # Errors
///
/// A file that doesn't parse, a rejected patch, or a failure to serialize.
fn patched(
    path: &Path,
    before: Option<&[u8]>,
    changes: &[ConfigChange],
) -> Result<Option<Vec<u8>>, Failure> {
    let raw = match before {
        None => json!({ "$schema": SCHEMA, "schemaVersion": 1 }),
        Some(bytes) => {
            serde_json::from_slice::<Value>(bytes).map_err(|_| Failure::SettingsUnparseable {
                path: path.to_owned(),
            })?
        }
    };
    let next = apply(&raw, changes, &|id| locked(&raw, id)).map_err(refused)?;
    if before.is_some() && next == raw {
        return Ok(None);
    }
    let indent = before.map_or(INDENT.to_owned(), indent_of);
    serialize(&next, &indent).map(Some)
}

/// Writes `bytes` over the file at `path` while it still holds `before`.
/// Returns whether it did. The attempt's `snapshot` is discarded when
/// the original file is still in place or another writer changed it first.
///
/// # Errors
///
/// A failure to write the file or to discard the snapshot.
fn replace(
    path: &Path,
    bytes: &[u8],
    before: Option<&Vec<u8>>,
    snapshot: Option<PathBuf>,
) -> Result<bool, Failure> {
    match files::write_atomic_if(path, bytes, || Ok(read_bytes(path)?.as_ref() == before)) {
        Ok(true) => Ok(true),
        Ok(false) => {
            discard_snapshot(snapshot)?;
            Ok(false)
        }
        Err(error) => {
            if snapshot.is_some() && read(path).is_ok_and(|current| current.as_ref() == before) {
                discard_snapshot(snapshot)?;
            }
            Err(write_failed(path, &error, "write config.json"))
        }
    }
}

/// Removes an attempt's newly published `snapshot` before a Settings retry.
fn discard_snapshot(snapshot: Option<PathBuf>) -> Result<(), Failure> {
    if let Some(path) = snapshot {
        let result = std::fs::remove_file(&path).and_then(|()| {
            path.parent()
                .map_or(Ok(()), |parent| std::fs::File::open(parent)?.sync_all())
        });
        result
            .map_err(|error| write_failed(&path, &error, "discard the unused legacy snapshot"))?;
    }
    Ok(())
}

/// The file's bytes; `None` when there is none.
fn read(path: &Path) -> Result<Option<Vec<u8>>, Failure> {
    read_bytes(path).map_err(|error| write_failed(path, &error, "write config.json"))
}

/// Reads the optional file at `path`, preserving I/O failures.
fn read_bytes(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

fn refused(refusal: PatchRefusal) -> Failure {
    Failure::Settings(match refusal {
        PatchRefusal::Locked(id) => SettingsFailure::SettingLocked { id },
        PatchRefusal::Invalid(id, code) => SettingsFailure::InvalidSetting {
            id,
            problem: Box::new(code),
        },
    })
}

/// `write_failed` for `path`, logged as what the daemon couldn't `do_`.
pub(crate) fn write_failed(path: &Path, error: &io::Error, do_: &str) -> Failure {
    tracing::warn!(%error, path = %path.display(), "couldn't {do_}");
    write_failure(path, error)
}

/// The `write_failed` refusal for `path` that `error` stands for, not logged,
/// for a caller that warns under its own tracing target.
pub(crate) fn write_failure(path: &Path, error: &io::Error) -> Failure {
    let kind = match error.kind() {
        io::ErrorKind::PermissionDenied => IoKind::PermissionDenied,
        io::ErrorKind::StorageFull => IoKind::NoSpace,
        io::ErrorKind::ReadOnlyFilesystem => IoKind::ReadOnly,
        _ => IoKind::Other,
    };
    Failure::Settings(SettingsFailure::WriteFailed {
        path: path.to_owned(),
        kind,
    })
}

/// The indent of the first indented line of `bytes`: its leading spaces or
/// tabs. A file with none gets [`INDENT`].
fn indent_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .lines()
        .map(|line| {
            line.chars()
                .take_while(|c| *c == ' ' || *c == '\t')
                .collect::<String>()
        })
        .find(|indent| !indent.is_empty())
        .unwrap_or_else(|| INDENT.to_owned())
}

/// `value` pretty-printed with `indent`, ending in a newline.
fn serialize(value: &Value, indent: &str) -> Result<Vec<u8>, Failure> {
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(indent.as_bytes());
    let mut serializer = serde_json::Serializer::with_formatter(&mut bytes, formatter);
    value.serialize(&mut serializer).map_err(|error| {
        tracing::error!(%error, "couldn't serialize config.json");
        Failure::Internal
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ensemblr_core::config::patch::ConfigChange;
    use ensemblr_core::config::spec::SettingId;
    use ensemblr_protocol::Failure;
    use ensemblr_protocol::settings::SettingsFailure;
    use serde_json::{Value, json};

    use super::indent_of;

    /// Patches `path` with `changes` when no legacy installation is involved.
    fn patch(path: &std::path::Path, changes: &[ConfigChange]) -> Result<Option<Vec<u8>>, Failure> {
        super::patch(path, changes, |_| Ok(None))
    }

    fn set(id: SettingId, value: Value) -> Vec<ConfigChange> {
        vec![ConfigChange {
            id,
            value: Some(value),
        }]
    }

    /// `keys` in the order they first appear in `text`.
    fn order(text: &str, keys: &[&str]) -> Vec<String> {
        let mut found: Vec<(usize, String)> = keys
            .iter()
            .filter_map(|key| {
                text.find(&format!("\"{key}\""))
                    .map(|at| (at, (*key).to_owned()))
            })
            .collect();
        found.sort();
        found.into_iter().map(|(_, key)| key).collect()
    }

    #[test]
    fn unknown_keys_survive_a_patch_and_indent_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.json");
        let text = "{\n    \"zeta\": { \"kept\": [1, 2] },\n    \"app\": { \"general\": { \"language\": \"ru\" } },\n    \"alpha\": true\n}\n";
        fs::write(&path, text).unwrap();

        patch(&path, &set(SettingId::Theme, json!("dark")))
            .unwrap()
            .unwrap();

        let written = fs::read_to_string(&path).unwrap();
        let value: Value = serde_json::from_str(&written).unwrap();
        assert_eq!(
            value,
            json!({
                "zeta": { "kept": [1, 2] },
                "app": { "general": { "language": "ru" }, "appearance": { "theme": "dark" } },
                "alpha": true
            })
        );
        assert!(
            written.contains("\n    \"app\": {\n        \""),
            "{written}"
        );
        assert!(written.ends_with("}\n"));
        // The file's order with `preserve_order`, sorted without it: either
        // holds, so the test doesn't depend on another crate's features.
        let keys = order(&written, &["zeta", "app", "alpha"]);
        assert!(
            keys == ["zeta", "app", "alpha"] || keys == ["alpha", "app", "zeta"],
            "{keys:?}"
        );
    }

    #[test]
    fn a_missing_file_is_created_with_its_schema_and_version() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.json");

        patch(&path, &set(SettingId::CodeLigatures, json!(false)))
            .unwrap()
            .unwrap();

        let value: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            value,
            json!({
                "$schema": "https://www.ensemblr.dev/schemas/config.schema.json",
                "schemaVersion": 1,
                "app": { "appearance": { "codeLigatures": false } }
            })
        );
    }

    #[test]
    fn an_unparseable_file_is_never_overwritten() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.json");
        let text = b"{\n  \"app\": { \"general\": \n";
        fs::write(&path, text).unwrap();

        let refused = patch(&path, &set(SettingId::Theme, json!("dark")));

        assert_eq!(
            refused,
            Err(Failure::SettingsUnparseable { path: path.clone() })
        );
        assert_eq!(fs::read(&path).unwrap(), text);
    }

    #[test]
    fn a_locked_or_bad_change_writes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.json");
        let text = r#"{ "managed": { "locked": { "appearance": { "theme": true } } } }"#;
        fs::write(&path, text).unwrap();

        assert_eq!(
            patch(&path, &set(SettingId::Theme, json!("dark"))),
            Err(Failure::Settings(SettingsFailure::SettingLocked {
                id: SettingId::Theme
            }))
        );
        assert!(matches!(
            patch(&path, &set(SettingId::TerminalFontSize, json!(99))),
            Err(Failure::Settings(SettingsFailure::InvalidSetting {
                id: SettingId::TerminalFontSize,
                ..
            }))
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn a_change_to_what_is_already_there_writes_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.json");
        let text = r#"{"app":{"appearance":{"theme":"dark"}}}"#;
        fs::write(&path, text).unwrap();

        assert_eq!(
            patch(&path, &set(SettingId::Theme, json!("dark"))),
            Ok(None)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn the_indent_is_the_first_indented_lines() {
        assert_eq!(indent_of(b"{\n\t\"a\": 1\n}"), "\t");
        assert_eq!(indent_of(b"{\n    \"a\": 1\n}"), "    ");
        assert_eq!(indent_of(b"{\"a\":1}"), "  ");
    }

    /// If an editor races publication, the retry snapshots what it actually replaces.
    #[test]
    fn keeps_the_config_revision_that_is_replaced() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.json");
        let snapshot = temp.path().join("snapshot");
        let initial = br#"{"schemaVersion":1}"#;
        let edited = br#"{"schemaVersion":1,"ui":{"theme":"light"}}"#;
        fs::write(&path, initial).unwrap();
        super::patch(&path, &set(SettingId::Theme, json!("dark")), |before| {
            assert!(!snapshot.exists());
            fs::write(&snapshot, before.unwrap()).unwrap();
            if before == Some(initial) {
                fs::write(&path, edited).unwrap();
            }
            Ok(Some(snapshot.clone()))
        })
        .unwrap();
        assert_eq!(fs::read(&snapshot).unwrap(), edited);
    }
}
