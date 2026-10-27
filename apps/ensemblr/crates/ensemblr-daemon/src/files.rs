//! Files the daemon writes: atomically, through a temporary file in the same
//! directory, synced and renamed with the original's mode; and the size of
//! a tree, for the bytes an archive reclaims (phase 4, Builder C); and,
//! in `index`, each open Workspace's file index (phase 8).

pub(crate) mod index;

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::Path;

/// Writes `bytes` to `path` so that a reader sees the old file or the new
/// one, never half of either: a temporary file beside it, synced, given the
/// old file's mode, renamed over it.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no parent directory"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no file name"))?;
    let mut temporary_name = std::ffi::OsString::from(".");
    temporary_name.push(name);
    temporary_name.push(format!(".{}.tmp", std::process::id()));
    let temporary = directory.join(temporary_name);
    let written = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(bytes)?;
        if let Ok(old) = fs::metadata(path) {
            file.set_permissions(old.permissions())?;
        }
        file.sync_all()?;
        fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _gone = fs::remove_file(&temporary);
    }
    written?;
    // The rename itself reaches the disk with the directory.
    File::open(directory)?.sync_all()
}

/// The bytes the files under `path` take, symlinks counted as themselves
/// and never followed. What can't be read counts as nothing.
pub(crate) fn dir_size(path: &Path) -> u64 {
    let mut total = 0_u64;
    let mut pending = vec![path.to_owned()];
    while let Some(next) = pending.pop() {
        let Ok(metadata) = fs::symlink_metadata(&next) else {
            continue;
        };
        if metadata.is_dir() {
            if let Ok(entries) = fs::read_dir(&next) {
                pending.extend(entries.filter_map(|entry| entry.ok().map(|entry| entry.path())));
            }
        } else {
            total = total.saturating_add(metadata.len());
        }
    }
    total
}

/// Copies the file or symlink at `from` to `to`, making `to`'s directories,
/// keeping its mode; a symlink is copied as a symlink.
pub(crate) fn copy_file(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)?;
    }
    if fs::symlink_metadata(from)?.file_type().is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

/// Copies the tree at `from` into `to`, which it makes, file by file as
/// [`copy_file`] does. A missing `from` copies nothing.
pub(crate) fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let mut pending = vec![from.to_owned()];
    while let Some(next) = pending.pop() {
        let metadata = match fs::symlink_metadata(&next) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let target = to.join(next.strip_prefix(from).unwrap_or(&next));
        if metadata.is_dir() {
            fs::create_dir_all(&target)?;
            for entry in fs::read_dir(&next)? {
                pending.push(entry?.path());
            }
        } else {
            copy_file(&next, &target)?;
        }
    }
    Ok(())
}

/// Every file and symlink under `root`, relative to it, for copying back
/// what [`copy_tree`] kept.
pub(crate) fn files_under(root: &Path) -> io::Result<Vec<std::path::PathBuf>> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_owned()];
    while let Some(next) = pending.pop() {
        let metadata = match fs::symlink_metadata(&next) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if metadata.is_dir() {
            for entry in fs::read_dir(&next)? {
                pending.push(entry?.path());
            }
        } else if let Ok(relative) = next.strip_prefix(root) {
            found.push(relative.to_owned());
        }
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use super::{copy_tree, dir_size, files_under, write_atomic};

    #[test]
    fn an_atomic_write_replaces_the_file_and_keeps_its_mode() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("settings.toml");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o640)).unwrap();

        write_atomic(&path, b"new").unwrap();

        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        let left: Vec<_> = fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(
            (fs::read_to_string(&path).unwrap(), mode, left),
            (
                "new".to_owned(),
                0o640,
                vec![std::ffi::OsString::from("settings.toml")]
            )
        );
    }

    #[test]
    fn a_tree_is_measured_copied_and_listed() {
        let temp = tempfile::tempdir().unwrap();
        let from = temp.path().join("from");
        fs::create_dir_all(from.join("a/b")).unwrap();
        fs::write(from.join("a/b/f"), "12345").unwrap();
        fs::write(from.join("g"), "123").unwrap();
        std::os::unix::fs::symlink("g", from.join("link")).unwrap();

        assert_eq!(dir_size(&from), 9);
        copy_tree(&from, &temp.path().join("to")).unwrap();
        let mut copied = files_under(&temp.path().join("to")).unwrap();
        copied.sort();

        assert_eq!(copied, ["a/b/f", "g", "link"].map(std::path::PathBuf::from));
        assert_eq!(
            fs::read_link(temp.path().join("to/link")).unwrap(),
            std::path::Path::new("g")
        );
    }
}
