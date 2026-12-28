//! Replacing a file in one step that lasts through a crash: the new bytes
//! go to a file of their own, reach the disk, are renamed over the old
//! file, and the directory is synced so the rename reaches the disk too
//! (fsync(2): syncing a file doesn't sync its directory entry).

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Write as _};
use std::os::unix::fs::OpenOptionsExt as _;
use std::path::Path;

/// What the name of a staged file starts with. A crash midway leaves one
/// behind.
pub const STAGED_PREFIX: &str = ".replacing.";

/// Replaces `path` with `bytes`, through a new file with `mode` staged
/// beside it. A reader meanwhile sees the old file or the new one, never
/// half of it. A link at `path` is replaced, never followed. Blocks; run it
/// off the async threads.
///
/// # Errors
///
/// What writing, syncing or renaming the new file, or syncing the directory,
/// failed with. No staged file is left behind.
pub fn write_replacing(path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    write_replacing_from(directory_of(path), path, bytes, mode)
}

/// [`write_replacing`] of `bytes` to `path` with `mode`, with the new file
/// staged in `staging`, which must be on the same file system as `path`.
///
/// # Errors
///
/// As [`write_replacing`]. Removing the staged file after one is best effort:
/// it may never have been made.
pub fn write_replacing_from(
    staging: &Path,
    path: &Path,
    bytes: &[u8],
    mode: u32,
) -> io::Result<()> {
    replace(staging, path, mode, |file| file.write_all(bytes))
}

/// [`write_replacing`] of everything `source` reads to `path`, which gets
/// `permissions` as they are, whatever the umask. A copy that stops midway
/// leaves `path` as it was. With `durable`, the bytes reach the disk before
/// the rename. The directory is never synced here: a caller that copies many
/// files syncs each directory once.
///
/// # Errors
///
/// What reading `source`, or writing, syncing or renaming the new file,
/// failed with. No staged file is left behind.
pub fn copy_replacing(
    source: &mut impl io::Read,
    path: &Path,
    permissions: Permissions,
    durable: bool,
) -> io::Result<()> {
    stage(directory_of(path), path, 0o600, durable, |file| {
        io::copy(source, file)?;
        file.set_permissions(permissions)
    })
}

/// [`stage`] with the new file synced, then syncs the directories.
///
/// # Errors
///
/// As [`stage`], and what syncing a directory failed with.
fn replace(
    staging: &Path,
    path: &Path,
    mode: u32,
    contents: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    stage(staging, path, mode, true, contents)?;
    let directory = directory_of(path);
    File::open(directory)?.sync_all()?;
    if staging != directory {
        File::open(staging)?.sync_all()?;
    }
    Ok(())
}

/// Stages a new file with `mode` in `staging`, lets `contents` write it,
/// syncs it when `sync`, and renames it over `path`.
///
/// # Errors
///
/// What creating, writing, syncing or renaming the file failed with. The
/// staged file is removed then.
fn stage(
    staging: &Path,
    path: &Path,
    mode: u32,
    sync: bool,
    contents: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let temporary = staging.join(format!("{STAGED_PREFIX}{}", uuid::Uuid::new_v4().simple()));
    let written = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temporary)?;
        contents(&mut file)?;
        if sync {
            file.sync_all()?;
        }
        fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written
}

/// The directory `path` is in, `.` for a bare name. Returns it.
fn directory_of(path: &Path) -> &Path {
    match path.parent() {
        Some(directory) if !directory.as_os_str().is_empty() => directory,
        _ => Path::new("."),
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    /// The names of the entries of `directory`, sorted.
    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_is_replaced_with_the_mode_asked_and_nothing_left_beside_it() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("record.json");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o644)).unwrap();

        write_replacing(&path, b"new", 0o600).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        assert_eq!(names(directory.path()), ["record.json"]);
    }

    #[test]
    fn a_link_at_the_path_is_replaced_and_its_target_left_alone() {
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("target");
        fs::write(&target, "kept").unwrap();
        let path = directory.path().join("link");
        std::os::unix::fs::symlink(&target, &path).unwrap();

        write_replacing(&path, b"new", 0o600).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), "kept");
        assert!(fs::symlink_metadata(&path).unwrap().is_file());
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    }

    #[test]
    fn a_failed_rename_leaves_no_staged_file() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("taken");
        fs::create_dir(&path).unwrap();
        fs::write(path.join("inside"), "x").unwrap();

        assert!(write_replacing(&path, b"new", 0o600).is_err());

        assert_eq!(names(directory.path()), ["taken"]);
    }

    #[test]
    fn a_file_staged_elsewhere_lands_at_the_path_and_leaves_no_staged_file() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("memory");
        fs::create_dir(&directory).unwrap();
        let path = directory.join("tone.md");

        write_replacing_from(root.path(), &path, b"short", 0o600).unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "short");
        assert_eq!(names(root.path()), ["memory"]);
    }
}
