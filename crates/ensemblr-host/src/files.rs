//! Files and folders only the user may read, and the temporary files that
//! are removed when their work ends or, after a crash, by a sweep.

use std::fs::{self, DirBuilder, File, OpenOptions, Permissions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How old a leftover temporary file is before a sweep removes it: long
/// enough that nothing is still writing it.
const STALE: Duration = Duration::from_hours(1);

/// A new file at `path` only the user may read. It must not exist, and
/// `O_EXCL` fails on a link there whatever it points at.
///
/// # Errors
///
/// What making it failed with.
pub fn create_private(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

/// Makes `directory` and any parent it lacks, readable by the user alone.
///
/// # Errors
///
/// What making them failed with.
pub fn private_directory(directory: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)
}

/// Writes `bytes` to `path`, readable by the user alone, in a directory of
/// theirs alone, and returns the open file. A file that is there is replaced,
/// and made the user's alone: `open` keeps the mode it had.
///
/// # Errors
///
/// What making the directory or writing the file failed with.
pub fn write_private(path: &Path, bytes: &[u8]) -> io::Result<File> {
    if let Some(directory) = path.parent() {
        private_directory(directory)?;
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(Permissions::from_mode(0o600))?;
    file.write_all(bytes)?;
    Ok(file)
}

/// Removes the leftovers among `paths` that are old enough that nothing is
/// still writing them. One that can't be removed stays for the next sweep.
pub fn sweep(paths: &[PathBuf]) {
    for path in paths {
        let stale = fs::symlink_metadata(path).is_ok_and(|metadata| {
            metadata.is_file()
                && metadata
                    .modified()
                    .ok()
                    .and_then(|modified| modified.elapsed().ok())
                    .is_some_and(|age| age > STALE)
        });
        if stale {
            let _gone_or_swept_next_time = fs::remove_file(path);
        }
    }
}

/// Files made while work goes on, removed when this goes.
#[derive(Debug, Default)]
pub struct Staged(Vec<PathBuf>);

impl Staged {
    /// Notes `path` to be removed, and gives it back.
    pub fn add(&mut self, path: PathBuf) -> PathBuf {
        self.0.push(path.clone());
        path
    }
}

impl Drop for Staged {
    /// Removes the files noted; one already gone, or that can't be removed,
    /// is left for a sweep.
    fn drop(&mut self) {
        for path in &self.0 {
            let _gone_or_swept_later = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::time::SystemTime;

    use super::{STALE, Staged, create_private, sweep, write_private};

    /// The permission bits of the file or folder at `path`.
    fn mode(path: &std::path::Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn a_private_file_and_its_folder_are_the_users_alone_even_when_it_was_there() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("made/tools.json");
        write_private(&path, b"[1]").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();

        write_private(&path, b"[]").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"[]");
        assert_eq!(mode(&path), 0o600);
        assert_eq!(mode(path.parent().unwrap()), 0o700);
    }

    #[test]
    fn a_new_private_file_refuses_one_that_is_there() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("once");
        create_private(&path).unwrap();

        assert!(create_private(&path).is_err());
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn a_sweep_removes_only_old_files_and_staged_ones_go_with_their_owner() {
        let temp = tempfile::tempdir().unwrap();
        let (old, new, staged) = (
            temp.path().join("old"),
            temp.path().join("new"),
            temp.path().join("staged"),
        );
        for path in [&old, &new, &staged] {
            fs::write(path, "x").unwrap();
        }
        fs::File::options()
            .write(true)
            .open(&old)
            .unwrap()
            .set_modified(SystemTime::now() - STALE * 2)
            .unwrap();
        let mut owner = Staged::default();
        owner.add(staged.clone());

        sweep(&[old.clone(), new.clone()]);
        drop(owner);

        assert!(!old.exists());
        assert!(new.exists());
        assert!(!staged.exists());
    }
}
