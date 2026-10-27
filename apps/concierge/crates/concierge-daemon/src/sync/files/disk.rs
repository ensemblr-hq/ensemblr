//! Reading and writing files on this computer for the sync passes: hashing
//! them, and putting a file the log names into a directory without ever
//! leaving it.
//!
//! The mechanics are `ensemblr_sync::files::disk`, which Ensemblr's daemon
//! shares; this module gives them Concierge's prefix for temporary files,
//! its staging directory and its errors. The directories a pass works in
//! are often ones a sandboxed `claude` can write in, so a file it reads is
//! opened without following a link, and a file it makes is new, under a
//! name with random digits, readable by the user alone.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ensemblr_sync::files::disk::{self as shared, Unplaceable};
pub(super) use ensemblr_sync::files::disk::{
    Stamp, copy_range, create_private, hash_file, nanos, open_nofollow, private_directory, sweep,
};

use super::error::FilesError;

/// What the name of every temporary file a pass makes starts with.
pub(super) const TEMPORARY_PREFIX: &str = ".concierge-sync.";

/// The directory in the data directory where files wait that a pass fetches
/// or copies before it puts them where they go.
const STAGING: &str = "sync-tmp";

/// A name in `directory` for a file that is written whole and then renamed
/// into place, under [`TEMPORARY_PREFIX`].
pub(super) fn temporary_in(directory: &Path) -> PathBuf {
    shared::temporary_in(directory, TEMPORARY_PREFIX)
}

/// Runs `work`, which reads or writes files, off the async threads.
pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, FilesError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| FilesError::Stopped)
}

/// Whether `name` is one of the temporary files a pass makes, which a crash
/// can leave behind: its own, or a download's `.<hash>.<digits>.part`
/// beside the file it was for.
pub(crate) fn is_leftover(name: &str) -> bool {
    shared::is_leftover(name, TEMPORARY_PREFIX)
}

/// The directory in `data` where files wait while a pass works on them,
/// made if it isn't there, with its stale leftovers removed.
pub(super) fn staging(data: &Path) -> Result<PathBuf, FilesError> {
    let directory = data.join(STAGING);
    private_directory(&directory).map_err(|error| FilesError::disk("make", &directory, error))?;
    let leftovers: Vec<PathBuf> = fs::read_dir(&directory)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    sweep(&leftovers);
    Ok(directory)
}

/// Writes `bytes` to `path` through a temporary file beside it that is
/// renamed into place, so a reader never sees half of them. The file is
/// readable by the user alone.
pub(super) fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    shared::write_whole(path, bytes, TEMPORARY_PREFIX)
}

/// Copies the file at `source`, which isn't followed if it is a link, to
/// `destination` through a new temporary file beside `destination` that is
/// renamed into place.
pub(super) fn install_copy(source: &Path, destination: &Path) -> io::Result<()> {
    shared::install_copy(source, destination, TEMPORARY_PREFIX)
}

/// Where `relative` is under `root`, ready for a file to be put there:
/// every directory on the way exists, made private if it didn't. Nothing
/// on the way may be a link or a file, so a file never lands outside
/// `root`, whatever the Task put in it.
pub(super) fn place_inside(root: &Path, relative: &Path) -> Result<PathBuf, FilesError> {
    shared::place_inside(root, relative).map_err(|unplaceable| match unplaceable {
        Unplaceable::Outside(relative) => FilesError::Unsafe(format!(
            "The Sync server named a file at {}, which isn't inside the directory it is for.",
            relative.display()
        )),
        Unplaceable::Link(at) => FilesError::Unsafe(format!(
            "{} is a link, so a file from the Sync server can't be put there.",
            at.display()
        )),
        Unplaceable::File(at) => FilesError::Unsafe(format!(
            "{} is a file, so a file from the Sync server can't be put under it.",
            at.display()
        )),
        Unplaceable::Disk {
            action,
            path,
            source,
        } => FilesError::disk(action, &path, source),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::symlink;
    use std::path::Path;

    use super::{FilesError, is_leftover, place_inside, temporary_in, write_whole};

    #[test]
    fn a_file_that_cant_be_put_safely_says_why_in_concierges_words() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        symlink(outside.path(), root.path().join("out")).unwrap();
        fs::write(root.path().join("a"), "x").unwrap();

        let unsafe_message = |relative: &str| match place_inside(root.path(), Path::new(relative)) {
            Err(FilesError::Unsafe(message)) => message,
            other => panic!("{other:?}"),
        };

        assert!(unsafe_message("../x").contains("isn't inside the directory it is for"));
        assert!(
            unsafe_message("out/escape.md")
                .ends_with("is a link, so a file from the Sync server can't be put there.")
        );
        assert!(
            unsafe_message("a/b.md")
                .ends_with("is a file, so a file from the Sync server can't be put under it.")
        );
        assert!(!outside.path().join("escape.md").exists());
    }

    #[test]
    fn concierges_temporary_files_carry_its_prefix_and_are_leftovers() {
        let directory = tempfile::tempdir().unwrap();
        let temporary = temporary_in(directory.path());
        let name = temporary
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();

        assert!(name.starts_with(".concierge-sync."), "{name}");
        assert!(is_leftover(&name));
        assert!(is_leftover(".concierge-sync.0123456789abcdef.part"));
        assert!(!is_leftover(".concierge"));
        write_whole(&directory.path().join("a.md"), b"x").unwrap();
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 1);
    }
}
