//! Replacing the running bundle or AppImage so that a failure or a crash
//! leaves an app at the install path (ADR 0220).
//!
//! Where the file system has an atomic exchange (`renamex_np(RENAME_SWAP)` on
//! macOS, `renameat2(RENAME_EXCHANGE)` on Linux) the new copy and the old one
//! trade places in one step, so the install path never holds nothing. Where it
//! hasn't, two renames do the same and the gap between them is covered by the
//! marker and the watchdog.
//!
//! Installing a staged update and rolling one back are the same move, so both
//! go through [`replace`].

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
/// The two copies change places atomically where the file system can. When
/// `current` doesn't exist, which an interrupted earlier swap leaves, only
/// the move into place happens.
///
/// # Errors
///
/// A [`SwapError`]: in every case the old copy is at `current` again, except
/// [`SwapError::Stranded`], which says where it is.
pub fn replace(current: &Path, incoming: &Path, displaced: &Path) -> Result<(), SwapError> {
    replace_with(&Real, current, incoming, displaced)
}

/// [`replace`] with the moves as a parameter.
pub(crate) fn replace_with(
    mover: &dyn Mover,
    current: &Path,
    incoming: &Path,
    displaced: &Path,
) -> Result<(), SwapError> {
    if current.symlink_metadata().is_err() {
        mover
            .rename(incoming, current)
            .map_err(|source| SwapError::NotPlaced { source })?;
        sync_parents(&[current]);
        return Ok(());
    }
    remove_any(displaced).map_err(|source| SwapError::Aside {
        path: displaced.to_owned(),
        source,
    })?;
    match mover.exchange(current, incoming) {
        Ok(()) => finish_exchange(mover, current, incoming, displaced),
        Err(error) if is_unsupported(&error) => two_renames(mover, current, incoming, displaced),
        Err(source) => Err(SwapError::Aside {
            path: incoming.to_owned(),
            source,
        }),
    }?;
    sync_parents(&[current, displaced]);
    Ok(())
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

/// The swap without an exchange: the old copy aside, the new one in, and the
/// old one back when the new one won't go in.
fn two_renames(
    mover: &dyn Mover,
    current: &Path,
    incoming: &Path,
    displaced: &Path,
) -> Result<(), SwapError> {
    mover
        .rename(current, displaced)
        .map_err(|source| SwapError::Aside {
            path: displaced.to_owned(),
            source,
        })?;
    let Err(source) = mover.rename(incoming, current) else {
        return Ok(());
    };
    match mover.rename(displaced, current) {
        Ok(()) => Err(SwapError::Restored { source }),
        Err(restore) => Err(SwapError::Stranded {
            old_copy: displaced.to_owned(),
            source,
            restore,
        }),
    }
}

/// Whether the file system or the kernel can't do an atomic exchange, which
/// is when a swap falls back to two renames.
fn is_unsupported(error: &io::Error) -> bool {
    [Errno::INVAL, Errno::NOTSUP, Errno::NOSYS]
        .iter()
        .any(|errno| error.raw_os_error() == Some(errno.raw_os_error()))
}

/// Syncs the folders that hold `paths`, so that the renames survive a power
/// cut. A failure is logged and goes no further: the swap has happened.
fn sync_parents(paths: &[&Path]) {
    for path in paths {
        let synced = path.parent().map_or(Ok(()), |folder| {
            File::open(folder).and_then(|f| f.sync_all())
        });
        if let Err(error) = synced {
            tracing::warn!(%error, path = %path.display(), "couldn't sync a folder after a swap");
        }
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
    fn without_an_atomic_exchange_two_renames_do_the_same() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_exchanges: &[1],
            ..Faulty::sound()
        };
        replace_with(&mover, &current, &incoming, &displaced).expect("swapped");
        assert_eq!(mover.renames.get(), 2);
        assert_eq!(text(&current), "new");
        assert_eq!(text(&displaced), "old");
    }

    #[test]
    fn a_failure_between_the_two_renames_puts_the_old_copy_back() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_exchanges: &[1],
            fail_renames: &[2],
            ..Faulty::sound()
        };
        let result = replace_with(&mover, &current, &incoming, &displaced);
        assert!(
            matches!(result, Err(SwapError::Restored { .. })),
            "{result:?}"
        );
        assert_eq!(text(&current), "old");
        assert_eq!(text(&incoming), "new");
        assert!(!displaced.exists());
    }

    #[test]
    fn when_the_old_copy_cannot_come_back_from_the_gap_the_error_says_where_it_is() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_exchanges: &[1],
            fail_renames: &[2, 3],
            ..Faulty::sound()
        };
        let result = replace_with(&mover, &current, &incoming, &displaced);
        match result {
            Err(SwapError::Stranded { old_copy, .. }) => assert_eq!(text(&old_copy), "old"),
            other => panic!("expected Stranded, got {other:?}"),
        }
        assert!(!current.exists());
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
    fn a_failure_of_the_first_rename_changes_nothing() {
        let (_folder, current, incoming, displaced) = setup();
        let mover = Faulty {
            fail_exchanges: &[1],
            fail_renames: &[1],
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
