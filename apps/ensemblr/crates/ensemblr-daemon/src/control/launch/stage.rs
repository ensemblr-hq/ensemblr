//! The files a launch points at, under the daemon's data directory's
//! `control/`: the `ensemblr` skill's plugin and the Pi extension, each in
//! a directory named by its content's hash (written once, through a
//! temporary directory and a rename, so a running process never sees one
//! half written); a Pi Session's tools file, written `0600`. Nothing goes into the user's own setup.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use ensemblr_control::audience::Audience;
use ensemblr_control::{plugin, server as control};
use ensemblr_core::SessionId;
use ensemblr_policy::Spelling;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::shared::Shared;

/// The Pi extension's file name in its directory.
const EXTENSION: &str = "ensemblr-control.ts";

/// `<data>/control`.
fn root(shared: &Shared) -> PathBuf {
    shared.config.places.data_dir.join("control")
}

/// The staged `ensemblr` plugin, for `SpawnSettings::skills`; `None` while
/// it has no files, or when it can't be written.
pub(super) fn plugin(shared: &Shared) -> Option<PathBuf> {
    if plugin::FILES.is_empty() {
        return None;
    }
    logged(stage(&root(shared).join("plugin"), plugin::FILES), "plugin")
}

/// The staged Pi extension, for `SpawnSettings::extensions`.
pub(super) fn pi_extension(shared: &Shared) -> Option<PathBuf> {
    let directory = stage(
        &root(shared).join("pi"),
        &[(EXTENSION, control::PI_EXTENSION)],
    );
    logged(directory, "Pi extension").map(|directory| directory.join(EXTENSION))
}

/// Writes `session`'s tools file: the tools `audience` is listed, as Pi
/// spells them, the same cut `tools/list` serves.
pub(super) fn tools_file(
    shared: &Shared,
    session: SessionId,
    audience: Audience,
) -> Option<PathBuf> {
    let tools = Value::Array(control::tool_list(&audience, Spelling::Bare));
    let path = tools_path(shared, session);
    logged(private(&path, tools.to_string().as_bytes()), "tools file").map(|()| path)
}

/// Removes `session`'s tools file, if it has one.
pub(super) fn forget_tools(shared: &Shared, session: SessionId) {
    let path = tools_path(shared, session);
    match fs::remove_file(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, %session, "couldn't remove a control tools file"),
    }
}

fn tools_path(shared: &Shared, session: SessionId) -> PathBuf {
    root(shared)
        .join("sessions")
        .join(format!("{session}.tools.json"))
}

/// `result`'s value, or `None` with a warning about `what`.
fn logged<T>(result: io::Result<T>, what: &str) -> Option<T> {
    result
        .map_err(|error| tracing::warn!(%error, "couldn't stage the control layer's {what}"))
        .ok()
}

/// Writes `bytes` to `path` readable by its owner alone, its directory
/// `0700`.
fn private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(directory)?;
    }
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    // A file that was there keeps its mode through `open`.
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(bytes)
}

/// `files` in a directory of `parent` named by their hash, written if it
/// isn't there yet.
fn stage(parent: &Path, files: &[(&str, &str)]) -> io::Result<PathBuf> {
    let mut hasher = Sha256::new();
    for (name, text) in files {
        hasher.update(name.as_bytes());
        hasher.update([0]);
        hasher.update(text.as_bytes());
        hasher.update([0]);
    }
    let name = hasher
        .finalize()
        .iter()
        .take(8)
        .fold(String::new(), |mut name, byte| {
            let _ = write!(name, "{byte:02x}");
            name
        });
    let target = parent.join(&name);
    if target.is_dir() {
        return Ok(target);
    }
    // One per attempt: two starts staging the same files at once each
    // write their own, and the first rename wins.
    let temporary = parent.join(format!(".{name}.{}", uuid::Uuid::now_v7().simple()));
    for (file, text) in files {
        let path = temporary.join(file);
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory)?;
        }
        fs::write(path, text)?;
    }
    match fs::rename(&temporary, &target) {
        Ok(()) => Ok(target),
        // Another start staged the same files first.
        Err(_) if target.is_dir() => {
            fs::remove_dir_all(&temporary)?;
            Ok(target)
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::{private, stage};

    #[test]
    fn staged_files_land_once_in_a_directory_named_by_their_hash() {
        let top = tempfile::tempdir().unwrap();
        let files = [("a.md", "one"), ("skills/x/SKILL.md", "two")];

        let first = stage(top.path(), &files).unwrap();
        let again = stage(top.path(), &files).unwrap();
        let other = stage(top.path(), &[("a.md", "changed")]).unwrap();

        assert_eq!(first, again);
        assert_ne!(first, other);
        assert_eq!(
            std::fs::read_to_string(first.join("skills/x/SKILL.md")).unwrap(),
            "two"
        );
        assert_eq!(std::fs::read_dir(top.path()).unwrap().count(), 2);
    }

    #[test]
    fn starts_that_stage_the_same_files_at_once_all_get_them_whole() {
        let top = tempfile::tempdir().unwrap();
        let text = "x".repeat(1 << 16);
        let files = [("a.md", text.as_str()), ("skills/x/SKILL.md", "two")];

        let staged: Vec<_> = std::thread::scope(|scope| {
            let starts: Vec<_> = (0..8)
                .map(|_| scope.spawn(|| stage(top.path(), &files)))
                .collect();
            starts
                .into_iter()
                .map(|start| start.join().unwrap())
                .collect()
        });

        let first = staged[0].as_ref().unwrap();
        assert!(staged.iter().all(|one| one.as_ref().ok() == Some(first)));
        assert_eq!(std::fs::read_to_string(first.join("a.md")).unwrap(), text);
        assert_eq!(
            std::fs::read_to_string(first.join("skills/x/SKILL.md")).unwrap(),
            "two"
        );
        assert_eq!(std::fs::read_dir(top.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_private_file_is_its_owners_alone_even_when_it_was_there() {
        let top = tempfile::tempdir().unwrap();
        let path = top.path().join("sessions/x.json");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "old").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();

        private(&path, b"[]").unwrap();

        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[]");
    }
}
