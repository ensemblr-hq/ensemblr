//! Replacing the running bundle or AppImage by two renames, so that a failure
//! between them leaves the old copy where it was (ADR 0220).
//!
//! Installing a staged update and rolling one back are the same move, so both
//! go through [`replace`].

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// What replacing a copy fails with. Each case says where the old copy is.
#[derive(Debug, thiserror::Error)]
pub enum SwapError {
    /// The old copy couldn't be moved aside or the way cleared for it.
    /// Nothing changed.
    #[error("couldn't move {path} aside: {source}")]
    Aside {
        /// The path that couldn't be moved or cleared.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
    /// There was no copy at the install path and the new one couldn't be
    /// moved there. Nothing changed.
    #[error("couldn't move the new copy into place: {source}")]
    NotPlaced {
        /// What the file system said.
        source: io::Error,
    },
    /// The new copy couldn't be moved into place, and the old copy was put
    /// back where it was.
    #[error("couldn't move the new copy into place, the old one was restored: {source}")]
    Restored {
        /// What the file system said.
        source: io::Error,
    },
    /// The new copy couldn't be moved into place and the old one couldn't be
    /// put back either: nothing is at the path, and the old copy is at
    /// `displaced`.
    #[error("nothing is at the install path; the old copy is at {displaced}: {source}")]
    Stranded {
        /// Where the old copy is.
        displaced: PathBuf,
        /// Why the new copy didn't move in.
        source: io::Error,
        /// Why the old copy didn't move back.
        restore: io::Error,
    },
}

/// Puts the copy at `incoming` at `current`, moving whatever is at `current`
/// to `displaced` first. All three paths have to be on one volume. A stale
/// copy already at `displaced` is deleted to make room.
///
/// When `current` doesn't exist, which an interrupted earlier swap leaves,
/// only the second move happens.
///
/// # Errors
///
/// A [`SwapError`]: in every case the old copy is at `current` again, except
/// [`SwapError::Stranded`], which says where it is.
pub fn replace(current: &Path, incoming: &Path, displaced: &Path) -> Result<(), SwapError> {
    replace_with(
        &|from, to| fs::rename(from, to),
        current,
        incoming,
        displaced,
    )
}

/// [`replace`] with the rename as a parameter, so a test can make the second
/// one fail.
pub(crate) fn replace_with(
    rename: &dyn Fn(&Path, &Path) -> io::Result<()>,
    current: &Path,
    incoming: &Path,
    displaced: &Path,
) -> Result<(), SwapError> {
    let aside = |source| SwapError::Aside {
        path: displaced.to_owned(),
        source,
    };
    let had_current = current.symlink_metadata().is_ok();
    if had_current {
        remove_any(displaced).map_err(aside)?;
        rename(current, displaced).map_err(aside)?;
    }
    match rename(incoming, current) {
        Ok(()) => Ok(()),
        Err(source) if !had_current => Err(SwapError::NotPlaced { source }),
        Err(source) => match rename(displaced, current) {
            Ok(()) => Err(SwapError::Restored { source }),
            Err(restore) => Err(SwapError::Stranded {
                displaced: displaced.to_owned(),
                source,
                restore,
            }),
        },
    }
}

/// Deletes the file or folder at `path` if there is one.
pub(crate) fn remove_any(path: &Path) -> io::Result<()> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// A folder holding `current` (a file saying `old`), `incoming` (saying
    /// `new`) and the path `displaced` will take.
    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf) {
        let folder = tempfile::tempdir().expect("scratch folder");
        let current = folder.path().join("current");
        let incoming = folder.path().join("incoming");
        fs::write(&current, "old").expect("current");
        fs::write(&incoming, "new").expect("incoming");
        let displaced = folder.path().join("displaced");
        (folder, current, incoming, displaced)
    }

    /// Reads the file at `path`.
    fn text(path: &Path) -> String {
        fs::read_to_string(path).expect("readable")
    }

    #[test]
    fn the_new_copy_takes_the_old_ones_place_and_the_old_one_is_kept() {
        let (_folder, current, incoming, displaced) = setup();
        replace(&current, &incoming, &displaced).expect("swapped");
        assert_eq!(text(&current), "new");
        assert_eq!(text(&displaced), "old");
        assert!(!incoming.exists());
    }

    #[test]
    fn a_stale_backup_is_cleared_to_make_room() {
        let (_folder, current, incoming, displaced) = setup();
        fs::create_dir_all(displaced.join("deep")).expect("stale folder");
        replace(&current, &incoming, &displaced).expect("swapped");
        assert_eq!(text(&displaced), "old");
    }

    #[test]
    fn a_bundle_folder_swaps_like_a_file() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let current = folder.path().join("App.app");
        let incoming = folder.path().join("staged/App.app");
        fs::create_dir_all(current.join("Contents")).expect("current");
        fs::create_dir_all(incoming.join("Contents")).expect("incoming");
        fs::write(current.join("Contents/v"), "1").expect("v1");
        fs::write(incoming.join("Contents/v"), "2").expect("v2");
        let displaced = folder.path().join("backup/App.app");
        fs::create_dir_all(displaced.parent().expect("parent")).expect("backup folder");
        replace(&current, &incoming, &displaced).expect("swapped");
        assert_eq!(text(&current.join("Contents/v")), "2");
        assert_eq!(text(&displaced.join("Contents/v")), "1");
    }

    #[test]
    fn a_failure_between_the_two_renames_puts_the_old_copy_back() {
        let (_folder, current, incoming, displaced) = setup();
        let calls = Cell::new(0);
        let failing_second = |from: &Path, to: &Path| {
            calls.set(calls.get() + 1);
            if calls.get() == 2 {
                Err(io::Error::other("disk went away"))
            } else {
                fs::rename(from, to)
            }
        };
        let result = replace_with(&failing_second, &current, &incoming, &displaced);
        assert!(
            matches!(result, Err(SwapError::Restored { .. })),
            "{result:?}"
        );
        assert_eq!(text(&current), "old");
        assert_eq!(text(&incoming), "new");
        assert!(!displaced.exists());
    }

    #[test]
    fn when_the_old_copy_cannot_come_back_the_error_says_where_it_is() {
        let (_folder, current, incoming, displaced) = setup();
        let calls = Cell::new(0);
        let failing_after_first = |from: &Path, to: &Path| {
            calls.set(calls.get() + 1);
            if calls.get() >= 2 {
                Err(io::Error::other("disk went away"))
            } else {
                fs::rename(from, to)
            }
        };
        let result = replace_with(&failing_after_first, &current, &incoming, &displaced);
        match result {
            Err(SwapError::Stranded { displaced: at, .. }) => assert_eq!(text(&at), "old"),
            other => panic!("expected Stranded, got {other:?}"),
        }
    }

    #[test]
    fn a_failure_of_the_first_rename_changes_nothing() {
        let (_folder, current, incoming, displaced) = setup();
        let failing_first = |_: &Path, _: &Path| Err(io::Error::other("no permission"));
        let result = replace_with(&failing_first, &current, &incoming, &displaced);
        assert!(matches!(result, Err(SwapError::Aside { .. })), "{result:?}");
        assert_eq!(text(&current), "old");
        assert_eq!(text(&incoming), "new");
    }

    #[test]
    fn a_missing_current_copy_is_filled_from_the_incoming_one() {
        let (_folder, current, incoming, displaced) = setup();
        fs::remove_file(&current).expect("interrupted earlier");
        replace(&current, &incoming, &displaced).expect("moved in");
        assert_eq!(text(&current), "new");
        assert!(!displaced.exists());
    }

    #[test]
    fn a_rollback_brings_the_backup_back_and_keeps_the_failed_copy() {
        let (_folder, current, incoming, backup) = setup();
        replace(&current, &incoming, &backup).expect("installed");
        let failed = backup.with_file_name("failed");
        replace(&current, &backup, &failed).expect("rolled back");
        assert_eq!(text(&current), "old");
        assert_eq!(text(&failed), "new");
    }
}
