//! Linear's local custom script configuration (ADR 0229).

use std::ffi::OsString;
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
const LEGACY_APPIMAGE_ARGS: &[&str] = &["--appimage-extract-and-run", "cli", "linear", "open"];
const APPIMAGE_ARGS: &[&str] = &["cli", "linear", "open"];
const ENV_PROGRAM: &str = "/usr/bin/env";
const EXTRACT_ENV: [&str; 2] = ["APPIMAGE_EXTRACT_AND_RUN=1", "NO_CLEANUP=1"];
const ENV: &[&str] = &["LINEAR_ISSUE_IDENTIFIER", "LINEAR_WORK_DIR"];

/// Serializes setup requests through the backup and replacement.
static WRITING: Mutex<()> = Mutex::new(());

type ScriptCommand = (PathBuf, Vec<OsString>);

/// Reads the custom script's state under the supplied `home`.
///
/// # Errors
/// Returns an internal failure if this install's executable cannot be found.
pub(super) fn read(home: &Path) -> Result<LinearScriptState, Failure> {
    let path = home.join(DIRECTORY).join(FILE);
    let kind = match load(&path) {
        Ok(Some(bytes)) => match serde_json::from_slice::<Map<String, Value>>(&bytes) {
            Ok(document) => classify(document.get(ENTRY), &command(&path)?),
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
    let command = command(&path)?;
    let kind = classify(document.get(ENTRY), &command);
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
    if !update_entry(&mut document, &command, &path)? {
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

/// Updates Linear's entry in `document` for `command`.
/// Returns whether a field changed, or an unreadable failure for the config at `path`.
fn update_entry(
    document: &mut Map<String, Value>,
    (executable, args): &ScriptCommand,
    path: &Path,
) -> Result<bool, Failure> {
    let entry = document
        .entry(ENTRY)
        .or_insert_with(|| Value::Object(Map::new()))
        .as_object_mut()
        .ok_or_else(|| unreadable(path, &"openIssue must be an object"))?;
    let invalid_utf8 = || internal(path, &"the Ensemblr launcher path is not UTF-8");
    let executable = executable.to_str().ok_or_else(invalid_utf8)?;
    let args: Vec<&str> = args
        .iter()
        .map(|arg| arg.to_str().ok_or_else(invalid_utf8))
        .collect::<Result<_, _>>()?;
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
fn command(path: &Path) -> Result<ScriptCommand, Failure> {
    let daemon = std::env::current_exe().map_err(|error| internal(path, &error))?;
    #[cfg(target_os = "macos")]
    let daemon = ensemblr_update::mac::resolved_macos_executable(&daemon)
        .ok_or_else(|| internal(path, &"could not resolve the daemon executable path"))?;
    #[cfg(target_os = "linux")]
    if let Some(command) = appimage_command(
        &daemon,
        ensemblr_update::daemon::appimage_path().map(PathBuf::into_os_string),
        std::env::var_os("APPDIR").as_deref(),
    ) {
        return Ok(command);
    }
    Ok((
        sibling_cli(&daemon),
        CLI_ARGS.iter().map(OsString::from).collect(),
    ))
}

/// Finds the bundled CLI beside `daemon` or returns the traditional sibling path.
fn sibling_cli(daemon: &Path) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        let bundled = daemon.with_file_name("ensemblr-cli");
        if daemon
            .parent()
            .filter(|bin| bin.ends_with("Contents/MacOS"))
            .and_then(Path::parent)
            .and_then(Path::parent)
            .is_some_and(|bundle| bundle.extension() == Some("app".as_ref()))
            && bundled.is_file()
        {
            return bundled;
        }
    }
    daemon.with_file_name("ensemblr")
}

/// Returns the verified image and CLI args for `daemon` using the runtime's
/// `image` and `appdir`. Extraction disables runtime cleanup so a short CLI
/// invocation leaves files used by any running extraction of the same image.
#[cfg(any(target_os = "linux", test))]
fn appimage_command(
    daemon: &Path,
    image: Option<OsString>,
    appdir: Option<&std::ffi::OsStr>,
) -> Option<ScriptCommand> {
    use ensemblr_core::appimage::verified_launcher;

    let extracted = ensemblr_base::appimage::is_extracted(appdir);
    let image = verified_launcher(Some(daemon), image, appdir)?;
    let args = APPIMAGE_ARGS.iter().map(OsString::from);
    if extracted {
        let args = EXTRACT_ENV
            .into_iter()
            .map(OsString::from)
            .chain(std::iter::once(image.into_os_string()))
            .chain(args)
            .collect();
        return Some((ENV_PROGRAM.into(), args));
    }
    Some((image, args.collect()))
}

/// Classifies the `openIssue` value against this install's launcher `command`.
fn classify(entry: Option<&Value>, (executable, current_args): &ScriptCommand) -> LinearScriptKind {
    let Some(entry) = entry else {
        return LinearScriptKind::Missing;
    };
    let Some(path) = entry_path(entry) else {
        return LinearScriptKind::Unreadable;
    };
    let args = entry
        .get("args")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    if path == ENV_PROGRAM
        && has_prefix(args, &EXTRACT_ENV)
        && args
            .get(3..)
            .is_some_and(|tail| has_prefix(tail, APPIMAGE_ARGS))
        && let Some(image) = args
            .get(2)
            .and_then(Value::as_str)
            .filter(|image| Path::new(image).is_absolute() && !image.contains('\0'))
    {
        if executable == Path::new(ENV_PROGRAM)
            && current_args.get(2).is_some_and(|arg| arg == image)
        {
            return LinearScriptKind::Ensemblr;
        }
        return LinearScriptKind::OtherEnsemblr { path: image.into() };
    }
    let path = PathBuf::from(path);
    if has_prefix(args, LEGACY_APPIMAGE_ARGS) {
        LinearScriptKind::OtherEnsemblr { path }
    } else if has_prefix(args, CLI_ARGS) || has_prefix(args, APPIMAGE_ARGS) {
        if path == *executable && path != Path::new(ENV_PROGRAM) {
            LinearScriptKind::Ensemblr
        } else {
            LinearScriptKind::OtherEnsemblr { path }
        }
    } else {
        LinearScriptKind::Other { path }
    }
}

/// Returns whether JSON `args` start with the supplied string `prefix`.
fn has_prefix(args: &[Value], prefix: &[&str]) -> bool {
    args.get(..prefix.len()).is_some_and(|head| {
        head.iter()
            .zip(prefix)
            .all(|(value, arg)| value.as_str() == Some(arg))
    })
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
