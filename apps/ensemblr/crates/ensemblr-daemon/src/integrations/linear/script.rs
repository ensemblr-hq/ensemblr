//! Linear's local custom script configuration (ADR 0229).

use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::{fs, io};

use ensemblr_protocol::{Failure, IntegrationsFailure, LinearScriptKind, LinearScriptState};
use serde_json::{Map, Value, json};

use crate::files;

#[cfg(test)]
mod tests;

const DIRECTORY: &str = ".linear";
const FILE: &str = "coding-tools.json";
const ENTRY: &str = "openIssue";
const CLI_ARGS: &[&str] = &["linear", "open"];
const EXTRACTED_APPIMAGE_ARGS: &[&str] = &["--appimage-extract-and-run", "cli", "linear", "open"];
const APPIMAGE_ARGS: &[&str] = &["cli", "linear", "open"];
const ENV: &[&str] = &["LINEAR_ISSUE_IDENTIFIER", "LINEAR_WORK_DIR"];

/// Serializes setup requests through the backup and replacement.
static WRITING: Mutex<()> = Mutex::new(());

/// Reads the custom script's state under the supplied `home`.
///
/// # Errors
/// Returns an internal failure if this install's executable cannot be found.
pub(super) fn read(home: &Path) -> Result<LinearScriptState, Failure> {
    let path = home.join(DIRECTORY).join(FILE);
    let kind = match load(&path) {
        Ok(Some(bytes)) => match serde_json::from_slice::<Map<String, Value>>(&bytes) {
            Ok(document) => classify(document.get(ENTRY), &command(&path)?.0),
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "invalid Linear script configuration");
                LinearScriptKind::Unreadable
            }
        },
        Ok(None) => LinearScriptKind::Missing,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "could not read Linear script configuration");
            LinearScriptKind::Unreadable
        }
    };
    Ok(LinearScriptState { path, kind })
}

/// Installs this Ensemblr command under `home` and returns the resulting state.
/// Set `allow_replace` to overwrite another program's command and back up the original file.
///
/// # Errors
/// Refuses unreadable configuration or an unauthorized replacement and reports write failures.
pub(super) fn write(home: &Path, allow_replace: bool) -> Result<LinearScriptState, Failure> {
    let _writing = crate::state::lock(&WRITING);
    let directory = home.join(DIRECTORY);
    let path = directory.join(FILE);
    let target = resolve(&path).map_err(|error| unreadable(&path, &error))?;
    let before = load(&target.path).map_err(|error| unreadable(&path, &error))?;
    let mut document = match before.as_deref() {
        Some(bytes) => serde_json::from_slice(bytes).map_err(|error| unreadable(&path, &error))?,
        None => Map::new(),
    };
    let (executable, args) = command(&path)?;
    let kind = classify(document.get(ENTRY), &executable);
    match kind {
        LinearScriptKind::Unreadable => {
            return Err(unreadable(
                &path,
                &"openIssue must be an object with a nonempty string path",
            ));
        }
        LinearScriptKind::Other { path } if !allow_replace => {
            return Err(Failure::Integrations(
                IntegrationsFailure::LinearScriptOtherCommand { path },
            ));
        }
        _ => {}
    }
    let installed = LinearScriptState {
        path: path.clone(),
        kind: LinearScriptKind::Ensemblr,
    };
    let executable = executable
        .to_str()
        .ok_or_else(|| internal(&path, &"the Ensemblr executable path is not UTF-8"))?;
    if !update_entry(&mut document, executable, args, &path)? {
        return Ok(installed);
    }
    let mut bytes =
        serde_json::to_vec_pretty(&document).map_err(|error| internal(&path, &error))?;
    bytes.push(b'\n');
    if bytes.len() as u64 > files::SMALL_FILE_MAX {
        return Err(internal(
            &path,
            &"the rewritten configuration exceeds the read limit",
        ));
    }

    fs::create_dir_all(&directory).map_err(|error| internal(&path, &error))?;
    replace(
        &path,
        &target,
        before.as_deref(),
        &bytes,
        matches!(kind, LinearScriptKind::Other { .. }),
    )
    .map_err(|error| internal(&path, &error))?;
    Ok(installed)
}

/// Updates Linear's entry in `document` for `executable` and `args`.
/// Returns whether a field changed, or an unreadable failure for the config at `path`.
fn update_entry(
    document: &mut Map<String, Value>,
    executable: &str,
    args: &[&str],
    path: &Path,
) -> Result<bool, Failure> {
    let entry = document
        .entry(ENTRY)
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| unreadable(path, &"openIssue must be an object"))?;
    let fields = [
        ("path", json!(executable)),
        ("args", json!(args)),
        ("env", json!(ENV)),
    ];
    if fields
        .iter()
        .all(|(name, value)| entry.get(*name) == Some(value))
    {
        return Ok(false);
    }
    entry.extend(fields.map(|(name, value)| (name.to_owned(), value)));
    Ok(true)
}

/// The destination for replacement and the identities visible at both paths.
#[derive(PartialEq, Eq)]
struct Destination {
    path: PathBuf,
    entries: Option<[(u64, u64); 2]>,
}

/// Resolves the config at `path` and records its link and target identities.
///
/// # Errors
/// Returns I/O errors, including a symlink whose target cannot be resolved.
fn resolve(path: &Path) -> io::Result<Destination> {
    let entry = match fs::symlink_metadata(path) {
        Ok(entry) => entry,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(Destination {
                path: path.to_owned(),
                entries: None,
            });
        }
        Err(error) => return Err(error),
    };
    let path = path.canonicalize()?;
    let target = fs::symlink_metadata(&path)?;
    if !target.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a regular file",
        ));
    }
    Ok(Destination {
        path,
        entries: Some([(entry.dev(), entry.ino()), (target.dev(), target.ino())]),
    })
}

/// Reads the regular configuration file at `path`, or returns `None` if absent.
///
/// # Errors
/// Returns I/O errors, including non-regular files and oversized files.
fn load(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match files::read_small(path, files::SMALL_FILE_MAX) {
        Ok(Some(bytes)) => Ok(Some(bytes)),
        Ok(None) => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a regular file",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => match fs::symlink_metadata(path) {
            Err(metadata_error) if metadata_error.kind() == io::ErrorKind::NotFound => Ok(None),
            _ => Err(error),
        },
        Err(error) => Err(error),
    }
}

/// Resolves this installation's executable and argument prefix for `path`.
///
/// # Errors
/// Reports an internal failure if the daemon cannot locate itself.
fn command(path: &Path) -> Result<(PathBuf, &'static [&'static str]), Failure> {
    let daemon = std::env::current_exe().map_err(|error| internal(path, &error))?;
    #[cfg(target_os = "linux")]
    if let Some(command) = appimage_command(
        &daemon,
        ensemblr_update::daemon::appimage_path().map(PathBuf::into_os_string),
        std::env::var_os("APPDIR").as_deref(),
    ) {
        return Ok(command);
    }
    Ok((daemon.with_file_name("ensemblr"), CLI_ARGS))
}

/// Returns the verified image and CLI args for `daemon` using the runtime's
/// `image` and `appdir`. Extracted images use the runtime's FUSE-free flag.
#[cfg(any(target_os = "linux", test))]
fn appimage_command(
    daemon: &Path,
    image: Option<std::ffi::OsString>,
    appdir: Option<&std::ffi::OsStr>,
) -> Option<(PathBuf, &'static [&'static str])> {
    use ensemblr_core::appimage::verified_launcher;

    let extracted = ensemblr_base::appimage::is_extracted(appdir);
    let image = verified_launcher(Some(daemon), image, appdir)?;
    let args = if extracted {
        EXTRACTED_APPIMAGE_ARGS
    } else {
        APPIMAGE_ARGS
    };
    Some((image, args))
}

/// Classifies the `openIssue` value against this install's `executable`.
fn classify(entry: Option<&Value>, executable: &Path) -> LinearScriptKind {
    let Some(entry) = entry else {
        return LinearScriptKind::Missing;
    };
    let Some(path) = entry_path(entry) else {
        return LinearScriptKind::Unreadable;
    };
    let path = PathBuf::from(path);
    let args = entry.get("args").and_then(Value::as_array);
    let is_ensemblr = args.is_some_and(|args| {
        [CLI_ARGS, APPIMAGE_ARGS, EXTRACTED_APPIMAGE_ARGS]
            .iter()
            .any(|prefix| {
                args.get(..prefix.len()).is_some_and(|head| {
                    head.iter()
                        .zip(*prefix)
                        .all(|(value, arg)| value.as_str() == Some(arg))
                })
            })
    });
    if !is_ensemblr {
        LinearScriptKind::Other { path }
    } else if path == executable {
        LinearScriptKind::Ensemblr
    } else {
        LinearScriptKind::OtherEnsemblr { path }
    }
}

/// Returns the configured executable path from `entry` if it is usable.
fn entry_path(entry: &Value) -> Option<&str> {
    entry
        .as_object()?
        .get("path")?
        .as_str()
        .filter(|path| !path.is_empty() && !path.contains('\0'))
}

/// Publishes `bytes` at the resolved `target` if it still contains `before`.
/// When `backup_original` is set, also saves `before` beside `path`.
///
/// # Errors
/// Returns an I/O error if a write fails or the configuration changes.
fn replace(
    path: &Path,
    target: &Destination,
    before: Option<&[u8]>,
    bytes: &[u8],
    backup_original: bool,
) -> io::Result<()> {
    let unchanged = || {
        Ok(resolve(path)? == *target
            && load(&target.path)?.as_deref() == before
            && resolve(path)? == *target)
    };
    let backup = path.with_extension("json.bak");
    if backup
        .canonicalize()
        .is_ok_and(|backup| backup == target.path)
    {
        return Err(io::Error::other(
            "Linear script configuration points to its backup",
        ));
    }
    let written = files::write_atomic_if(&target.path, bytes, || {
        if backup_original
            && let Some(before) = before
            && !files::write_atomic_if(&backup, before, unchanged)?
        {
            return Ok(false);
        }
        unchanged()
    })?;
    if !written {
        return Err(io::Error::other(
            "Linear script configuration changed during setup",
        ));
    }
    Ok(())
}

/// Logs an unreadable configuration at `path` with its cause and returns its wire failure.
fn unreadable(path: &Path, error: &dyn std::fmt::Display) -> Failure {
    tracing::warn!(%error, path = %path.display(), "could not read Linear script configuration");
    Failure::Integrations(IntegrationsFailure::LinearScriptUnreadable {
        path: path.to_owned(),
    })
}

/// Logs the error for an operation on `path` and returns an internal failure.
fn internal(path: &Path, error: &dyn std::fmt::Display) -> Failure {
    tracing::warn!(%error, path = %path.display(), "Linear script configuration operation failed");
    Failure::Internal
}
