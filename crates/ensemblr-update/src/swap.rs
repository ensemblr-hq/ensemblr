//! Replacing the running bundle or AppImage so that a failure or a crash
//! leaves an app at the install path (ADR 0220).
//!
//! An atomic exchange (`renamex_np(RENAME_SWAP)` on
//! macOS, `renameat2(RENAME_EXCHANGE)` on Linux) trades the copies in one step. Both install and rollback require that exchange
//! when a copy is already at the install path.
//!
//! Installing a staged update and rolling one back are the same move, so both
//! go through `replace`.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, RenameFlags, renameat_with};
use rustix::io::Errno;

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
    /// The swap is half done and couldn't be undone: the old copy is at
    /// `old_copy`, and the install path holds the new copy, or nothing.
    #[error("the swap is half done; the old copy is at {old_copy}: {source}")]
    Stranded {
        /// Where the old copy is.
        old_copy: PathBuf,
        /// Why the new copy didn't move in.
        source: io::Error,
        /// Why the old copy didn't move back.
        restore: io::Error,
    },
    /// The file system or kernel cannot exchange two paths atomically.
    #[error("the file system does not support an atomic exchange")]
    Unsupported,
    /// A move happened, but its directory entries could not be made durable.
    #[error("couldn't sync swap directory {path}: {source}")]
    Durability {
        /// Directory whose entries could not be synced.
        path: PathBuf,
        /// What the file system said.
        source: io::Error,
    },
    /// A rollback found no old copy to put back.
    #[error("there is no old copy to put back")]
    NoOldCopy,
}

/// The two moves a swap is made of, so that a test can make one fail.
pub(crate) trait Mover {
    /// Renames `from` to `to`, replacing an empty `to`.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Trades the places of `first` and `second` in one step.
    fn exchange(&self, first: &Path, second: &Path) -> io::Result<()>;
    /// Syncs the directory entries in `folder`.
    fn sync(&self, folder: &Path) -> io::Result<()> {
        File::open(folder)?.sync_all()
    }
}

/// The file system's own moves.
struct Real;

impl Mover for Real {
    /// `rename(2)`.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }

    /// `renameat2(RENAME_EXCHANGE)` or `renamex_np(RENAME_SWAP)`.
    fn exchange(&self, first: &Path, second: &Path) -> io::Result<()> {
        renameat_with(CWD, first, CWD, second, RenameFlags::EXCHANGE).map_err(io::Error::from)
    }
}

/// Trades the places of `first` and `second` in one step, or fails when the
/// file system can't.
///
/// # Errors
///
/// The file system's error, which [`is_unsupported`] says is expected on a
/// file system without exchange.
#[cfg(test)]
pub(crate) fn exchange(first: &Path, second: &Path) -> io::Result<()> {
    Real.exchange(first, second)
}

/// Puts the copy at `incoming` at `current`, and the copy that was at
/// `current` at `displaced`. All three paths have to be on one volume. A
/// stale copy already at `displaced` is deleted to make room.
///
/// The two copies change places atomically or the operation fails. When
/// `current` doesn't exist, which an interrupted earlier swap leaves, only
/// the move into place happens.
///
/// # Errors
///
/// [`SwapError::Stranded`] or [`SwapError::Durability`] can leave the
/// old copy away from `current`.
pub(crate) fn replace(current: &Path, incoming: &Path, displaced: &Path) -> Result<(), SwapError> {
    replace_with(&Real, current, incoming, displaced)
}

/// Restores `original` at `current` and syncs both directories. If `current`
/// was occupied, the displaced copy stays at `original` for history cleanup.
pub(crate) fn restore(current: &Path, original: &Path) -> Result<(), SwapError> {
    match current.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::rename(original, current).map_err(|source| SwapError::NotPlaced { source })?;
        }
        Err(source) => {
            return Err(SwapError::Aside {
                path: current.to_owned(),
                source,
            });
        }
        Ok(_) => Real.exchange(current, original).map_err(|source| {
            if is_unsupported(&source) {
                SwapError::Unsupported
            } else {
                SwapError::Aside {
                    path: original.to_owned(),
                    source,
                }
            }
        })?,
    }
    sync_parents(&Real, &[current, original])
}

/// [`replace`] with the moves as a parameter.
pub(crate) fn replace_with(
    mover: &dyn Mover,
    current: &Path,
    incoming: &Path,
    displaced: &Path,
) -> Result<(), SwapError> {
    match current.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            mover
                .rename(incoming, current)
                .map_err(|source| SwapError::NotPlaced { source })?;
            return sync_parents(mover, &[current, incoming]);
        }
        Err(source) => {
            return Err(SwapError::Aside {
                path: current.to_owned(),
                source,
            });
        }
        Ok(_) => {}
    }
    remove_any(displaced).map_err(|source| SwapError::Aside {
        path: displaced.to_owned(),
        source,
    })?;
    match mover.exchange(current, incoming) {
        Ok(()) => {}
        Err(error) if is_unsupported(&error) => return Err(SwapError::Unsupported),
        Err(source) => {
            return Err(SwapError::Aside {
                path: incoming.to_owned(),
                source,
            });
        }
    }
    let result = finish_exchange(mover, current, incoming, displaced);
    sync_parents(mover, &[current, displaced, incoming])?;
    result
}

/// After an exchange the old copy is at `incoming`: moves it to
/// `displaced`, or undoes the exchange when it can't.
fn finish_exchange(
    mover: &dyn Mover,
    current: &Path,
    incoming: &Path,
    displaced: &Path,
) -> Result<(), SwapError> {
    let Err(source) = mover.rename(incoming, displaced) else {
        return Ok(());
    };
    match mover.exchange(current, incoming) {
        Ok(()) => Err(SwapError::Restored { source }),
        Err(restore) => Err(SwapError::Stranded {
            old_copy: incoming.to_owned(),
            source,
            restore,
        }),
    }
}

/// Whether `error` means the file system or kernel lacks atomic exchange.
fn is_unsupported(error: &io::Error) -> bool {
    [Errno::INVAL, Errno::NOTSUP, Errno::NOSYS]
        .iter()
        .any(|errno| error.raw_os_error() == Some(errno.raw_os_error()))
}

/// Syncs each directory containing an entry in `paths`, returning a
/// durability error if any of them cannot be synced.
fn sync_parents(mover: &dyn Mover, paths: &[&Path]) -> Result<(), SwapError> {
    let mut result = Ok(());
    for folder in paths.iter().filter_map(|path| path.parent()) {
        if let Err(source) = mover.sync(folder) {
            result = Err(SwapError::Durability {
                path: folder.to_owned(),
                source,
            });
        }
    }
    result
}

/// Syncs directories for an exchange that may have been interrupted.
pub(crate) fn sync_exchange(
    current: &Path,
    incoming: &Path,
    backup: &Path,
) -> Result<(), SwapError> {
    sync_parents(&Real, &[current, incoming, backup])
}

/// Persists a verified candidate's contents and its staging directory entries.
pub(crate) fn sync_candidate(path: &Path, staging: &Path) -> io::Result<()> {
    sync_tree(path)?;
    for folder in path
        .ancestors()
        .skip(1)
        .take_while(|path| path.starts_with(staging))
    {
        File::open(folder)?.sync_all()?;
    }
    Ok(())
}

/// Syncs regular files and then directories in `path`, without following links.
fn sync_tree(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_dir() {
        for entry in fs::read_dir(path)? {
            sync_tree(&entry?.path())?;
        }
    }
    if metadata.is_file() || metadata.is_dir() {
        File::open(path)?.sync_all()?;
    }
    Ok(())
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

    /// The error a file system without atomic exchange gives.
    fn unsupported() -> io::Error {
        io::Error::from_raw_os_error(Errno::INVAL.raw_os_error())
    }

    /// A mover that fails on purpose: the rename calls numbered in
    /// `fail_renames` and the exchange calls numbered in `fail_exchanges`
    /// fail, counting from 1; exchanges fail with `exchange_error`.
    struct Faulty {
        renames: Cell<usize>,
        exchanges: Cell<usize>,
        fail_renames: &'static [usize],
        fail_exchanges: &'static [usize],
        exchange_error: fn() -> io::Error,
    }

    impl Faulty {
        /// A mover that never fails.
        fn sound() -> Self {
            Self {
                renames: Cell::new(0),
                exchanges: Cell::new(0),
                fail_renames: &[],
                fail_exchanges: &[],
                exchange_error: unsupported,
            }
        }
    }

    impl Mover for Faulty {
        /// A rename, failing on the configured calls.
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            self.renames.set(self.renames.get() + 1);
            if self.fail_renames.contains(&self.renames.get()) {
                return Err(io::Error::other("disk went away"));
            }
            fs::rename(from, to)
        }

        /// An exchange, failing on the configured calls.
        fn exchange(&self, first: &Path, second: &Path) -> io::Result<()> {
            self.exchanges.set(self.exchanges.get() + 1);
            if self.fail_exchanges.contains(&self.exchanges.get()) {
                return Err((self.exchange_error)());
            }
            Real.exchange(first, second)
        }
    }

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
    fn an_exchange_is_one_step_and_only_the_old_copy_moves_afterwards() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty::sound();
        replace_with(&mover, &current, &incoming, &displaced).expect("swapped");
        assert_eq!(mover.exchanges.get(), 1);
        assert_eq!(mover.renames.get(), 1);
        assert_eq!(text(&current), "new");
    }

    #[test]
    fn a_stale_backup_is_cleared_to_make_room() {
        let (_folder, current, incoming, displaced) = setup();
        fs::create_dir_all(displaced.join("deep")).expect("stale folder");
        replace(&current, &incoming, &displaced).expect("swapped");
        assert_eq!(text(&displaced), "old");
    }

    #[test]
    fn syncing_a_candidate_walks_its_tree_without_following_links() {
        let folder = tempfile::tempdir().expect("staging");
        let candidate = folder.path().join("version/App.app");
        let contents = candidate.join("Contents");
        fs::create_dir_all(&contents).expect("bundle");
        fs::write(contents.join("payload"), "app").expect("payload");
        std::os::unix::fs::symlink("absent", contents.join("link")).expect("dangling link");
        sync_candidate(&candidate, folder.path()).expect("synced");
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
    fn without_an_atomic_exchange_the_live_path_is_untouched() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_exchanges: &[1],
            ..Faulty::sound()
        };
        assert!(matches!(
            replace_with(&mover, &current, &incoming, &displaced),
            Err(SwapError::Unsupported)
        ));
        assert_eq!(mover.renames.get(), 0);
        assert_eq!(text(&current), "old");
        assert_eq!(text(&incoming), "new");
        assert!(!displaced.exists());
    }

    #[test]
    fn a_failed_move_to_the_backup_after_an_exchange_undoes_the_exchange() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_renames: &[1],
            ..Faulty::sound()
        };
        let result = replace_with(&mover, &current, &incoming, &displaced);
        assert!(
            matches!(result, Err(SwapError::Restored { .. })),
            "{result:?}"
        );
        assert_eq!(text(&current), "old");
        assert_eq!(text(&incoming), "new");
    }

    #[test]
    fn when_the_exchange_cannot_be_undone_the_old_copy_is_at_the_incoming_path() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_renames: &[1],
            fail_exchanges: &[2],
            exchange_error: || io::Error::other("disk went away"),
            ..Faulty::sound()
        };
        let result = replace_with(&mover, &current, &incoming, &displaced);
        match result {
            Err(SwapError::Stranded { old_copy, .. }) => assert_eq!(text(&old_copy), "old"),
            other => panic!("expected Stranded, got {other:?}"),
        }
        assert_eq!(text(&current), "new");
    }

    #[test]
    fn a_sync_failure_after_exchange_reports_the_unsynced_directory() {
        struct Unsynced<'a>(&'a Path);

        impl Mover for Unsynced<'_> {
            /// Renames `from` to `to` using the file system.
            fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
                Real.rename(from, to)
            }

            /// Exchanges `first` and `second` using the file system.
            fn exchange(&self, first: &Path, second: &Path) -> io::Result<()> {
                Real.exchange(first, second)
            }

            /// Fails for the fixture directory, and syncs any other `folder`.
            fn sync(&self, folder: &Path) -> io::Result<()> {
                if folder == self.0 {
                    return Err(io::Error::other("injected sync failure"));
                }
                Real.sync(folder)
            }
        }

        let (folder, current, incoming, displaced) = setup();
        let stage = folder.path().join("stage");
        fs::create_dir(&stage).expect("staging parent");
        let staged = stage.join("incoming");
        fs::rename(incoming, &staged).expect("stage");
        let result = replace_with(&Unsynced(&stage), &current, &staged, &displaced);
        assert!(matches!(result, Err(SwapError::Durability { path, .. }) if path == stage));
        assert_eq!(text(&current), "new");
        assert_eq!(text(&displaced), "old");
    }

    #[test]
    fn an_exchange_error_other_than_unsupported_changes_nothing() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_exchanges: &[1],
            exchange_error: || io::Error::other("no permission"),
            ..Faulty::sound()
        };
        let result = replace_with(&mover, &current, &incoming, &displaced);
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
