//! What decides an install's fate: confirming it, rolling it back, and
//! repairing a swap that stopped half way. Each runs under the staging
//! folder's lock, which the caller holds and passes in as proof, so that a
//! late confirm can't race a rollback.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use serde::Deserialize;

use crate::error::UpdateError;
use crate::layout::{Layout, LockGuard};
use crate::marker::{self, Marker};
use crate::swap::{self, SwapError};

/// What settling an install ended in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The new daemon cleared the marker. The backup is deleted.
    Confirmed,
    /// The new copy didn't confirm in time, or the install path was empty,
    /// so the old copy is back at the install path and the version is
    /// recorded as rolled back.
    RolledBack {
        /// Whether the restart command ran and succeeded.
        restarted: bool,
    },
    /// The swap was armed but never happened: nothing was replaced, and the
    /// marker is cleared.
    Aborted,
    /// The marker isn't this install's any more: someone settled it, or a
    /// later install replaced it. Nothing was touched.
    Superseded,
}

/// Failed versions, including the single-entry record written by older builds.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RollbackHistory {
    Versions(BTreeSet<String>),
    Legacy { version: String },
}

/// Confirms `version` only if its recorded candidate is at the install path.
///
/// # Errors
///
/// An error if the marker cannot be read or the confirmation made durable.
pub(crate) fn confirm(layout: &Layout, version: &str) -> Result<bool, UpdateError> {
    let lock = layout.lock()?;
    match marker::read(&layout.marker())? {
        Some(marker) if marker.version == version => confirm_locked(layout, &marker, &lock),
        _ => Ok(false),
    }
}

/// Confirms a version-matched marker under `lock` if its copy is installed
/// and no rollback was recorded. Syncs before deleting the backup.
pub(crate) fn confirm_locked(
    layout: &Layout,
    marker: &Marker,
    lock: &LockGuard,
) -> Result<bool, UpdateError> {
    if !marker.is_new_copy(layout.install_path()) || was_rolled_back(layout, &marker.version)? {
        return Ok(false);
    }
    swap::sync_exchange(layout.install_path(), &marker.incoming, &layout.backup())?;
    marker::clear(&layout.marker())?;
    drop_backup(layout, lock);
    Ok(true)
}

/// Decides what `marker`'s install came to and sets the disk right, by where
/// the staged copy is rather than by what anyone says:
///
/// - the new copy is at the install path: rolls back;
/// - the install path is empty: puts the old copy there;
/// - another copy: finishes an interrupted rollback, restores a verified
///   backup, or clears an uncommitted marker.
///
/// # Errors
///
/// A [`SwapError`] when the old copy can't be put back, or none can be found.
pub(crate) fn settle(
    layout: &Layout,
    marker: &Marker,
    lock: &LockGuard,
) -> Result<Outcome, UpdateError> {
    let current = layout.install_path();
    match marker::identity(current) {
        Ok(identity) if identity == (marker.new_dev, marker.new_ino) => {
            roll_back(layout, marker, lock)
        }
        Ok(_) => settle_other_copy(layout, marker, lock),
        Err(error) if error.kind() == io::ErrorKind::NotFound => roll_back(layout, marker, lock),
        Err(source) => Err(SwapError::Aside {
            path: current.to_owned(),
            source,
        }
        .into()),
    }
}

/// Settles a marker whose candidate is no longer at the install path.
fn settle_other_copy(
    layout: &Layout,
    marker: &Marker,
    lock: &LockGuard,
) -> Result<Outcome, UpdateError> {
    let backup = layout.backup();
    let failed = layout.failed();
    let displaced = if marker.is_new_copy(&backup) {
        Some(backup.as_path())
    } else if marker.is_new_copy(&marker.incoming) && was_rolled_back(layout, &marker.version)? {
        Some(marker.incoming.as_path())
    } else {
        None
    };
    if let Some(displaced) = displaced {
        fs::rename(displaced, &failed)?;
    }
    if displaced.is_some() || marker.is_new_copy(&failed) {
        swap::sync_exchange(layout.install_path(), &marker.incoming, &backup)?;
        marker::sync_parent(&failed)?;
        marker::clear(&layout.marker())?;
        return Ok(Outcome::RolledBack { restarted: false });
    }
    if backup.exists() {
        return roll_back(layout, marker, lock);
    }
    marker::clear(&layout.marker())?;
    Ok(Outcome::Aborted)
}

/// Puts the old copy back at the install path, moves the new one to the failed
/// folder, records the version as rolled back and clears the marker.
///
/// # Errors
///
/// [`SwapError::NoOldCopy`] when the old copy is nowhere, and the swap's own
/// errors otherwise.
fn roll_back(layout: &Layout, marker: &Marker, _lock: &LockGuard) -> Result<Outcome, UpdateError> {
    let old = old_copy(layout, marker).ok_or(SwapError::NoOldCopy)?;
    let failed = layout.failed();
    if let Some(folder) = failed.parent() {
        fs::create_dir_all(folder).map_err(|source| SwapError::Aside {
            path: failed.clone(),
            source,
        })?;
    }
    record_rolled_back(layout, &marker.version)?;
    swap::replace(layout.install_path(), &old, &failed)?;
    marker::clear(&layout.marker())?;
    Ok(Outcome::RolledBack { restarted: false })
}

/// Deletes the backup, which a confirmed install no longer needs.
fn drop_backup(layout: &Layout, _lock: &LockGuard) {
    if let Err(error) = swap::remove_any(&layout.backup()) {
        tracing::warn!(%error, "couldn't delete the backup after a good update");
    }
}

/// Reads the rollback history, returning an empty set for a first install.
fn rollback_history(layout: &Layout) -> io::Result<BTreeSet<String>> {
    match fs::read(layout.rolled_back_file()) {
        Ok(bytes) => match serde_json::from_slice(&bytes).map_err(io::Error::other)? {
            RollbackHistory::Versions(versions) => Ok(versions),
            RollbackHistory::Legacy { version } => Ok(BTreeSet::from([version])),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(error),
    }
}

/// Whether `version` is in the rollback history.
pub(crate) fn was_rolled_back(layout: &Layout, version: &str) -> io::Result<bool> {
    Ok(rollback_history(layout)?.contains(version))
}

/// Runs the restart command, program first; false when there is none, it
/// can't run or it fails. Run it without the lock: the daemon it starts
/// confirms under it.
#[must_use]
pub fn run_restart(command: &[OsString]) -> bool {
    let Some((program, arguments)) = command.split_first() else {
        return false;
    };
    match Command::new(program).args(arguments).status() {
        Ok(status) => status.success(),
        Err(error) => {
            tracing::warn!(%error, "couldn't run the restart command");
            false
        }
    }
}

/// Where the old copy is: in the backup, or, when the swap stopped after its
/// exchange, where the new copy was staged.
fn old_copy(layout: &Layout, marker: &Marker) -> Option<PathBuf> {
    let backup = layout.backup();
    if backup.symlink_metadata().is_ok() && !marker.is_new_copy(&backup) {
        return Some(backup);
    }
    let staged = &marker.incoming;
    (staged.symlink_metadata().is_ok() && !marker.is_new_copy(staged)).then(|| staged.clone())
}

/// Persists the decision to roll back `version` before moving either copy.
fn record_rolled_back(layout: &Layout, version: &str) -> io::Result<()> {
    let mut history = rollback_history(layout)?;
    history.insert(version.to_owned());
    let bytes = serde_json::to_vec(&history).map_err(io::Error::other)?;
    marker::write_atomic(&layout.rolled_back_file(), &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A staging folder, an install path saying `old`, a staged copy saying
    /// `new`, and the marker for installing it, armed.
    fn armed() -> (tempfile::TempDir, Layout, Marker) {
        let folder = tempfile::tempdir().expect("scratch folder");
        let install = folder.path().join("App");
        let staging = folder.path().join("staging");
        fs::create_dir_all(&staging).expect("staging");
        fs::write(&install, "old").expect("install path");
        let staged = staging.join("staged");
        fs::write(&staged, "new").expect("staged");
        let layout = Layout::new(&staging, &install).expect("layout");
        let marker = Marker::new("0.3.1", &staged).expect("marker");
        marker::arm(&layout.marker(), &marker).expect("armed");
        (folder, layout, marker)
    }

    /// Reads the file at `path`.
    fn text(path: &std::path::Path) -> String {
        fs::read_to_string(path).expect("readable")
    }

    /// Settles the install under the lock.
    fn settled(layout: &Layout, marker: &Marker) -> Result<Outcome, UpdateError> {
        let lock = layout.lock().expect("locked");
        settle(layout, marker, &lock)
    }

    /// Does the swap's first and last step by hand: the new copy to the
    /// install path and the old one to the backup.
    fn commit(layout: &Layout, marker: &Marker) {
        fs::create_dir_all(layout.backup().parent().expect("parent")).expect("backup folder");
        swap::replace(layout.install_path(), &marker.incoming, &layout.backup()).expect("swapped");
    }

    /// Trades the places of two files as an exchange does, with renames when
    /// the file system has none.
    fn exchange_by_hand(first: &std::path::Path, second: &std::path::Path) {
        if swap::exchange(first, second).is_err() {
            let spare = first.with_extension("spare");
            fs::rename(first, &spare).expect("first aside");
            fs::rename(second, first).expect("second in");
            fs::rename(&spare, second).expect("first out");
        }
    }

    #[test]
    fn only_the_daemon_of_the_installed_version_confirms() {
        let (_folder, layout, marker) = armed();
        assert!(!confirm(&layout, "0.3.0").expect("confirm"));
        assert!(marker::read(&layout.marker()).expect("read").is_some());
        assert!(!confirm(&layout, "0.3.1").expect("before swap"));
        commit(&layout, &marker);
        assert!(confirm(&layout, "0.3.1").expect("confirm"));
        assert_eq!(marker::read(&layout.marker()).expect("read"), None);
        assert!(!confirm(&layout, "0.3.1").expect("confirm"));
    }

    #[test]
    fn an_armed_swap_that_never_happened_only_loses_its_marker() {
        let (_folder, layout, marker) = armed();
        assert_eq!(
            settled(&layout, &marker).expect("settled"),
            Outcome::Aborted
        );
        assert_eq!(text(layout.install_path()), "old");
        assert_eq!(text(&marker.incoming), "new");
        assert_eq!(marker::read(&layout.marker()).expect("read"), None);
        assert!(!was_rolled_back(&layout, "0.3.1").expect("history"));
    }

    #[test]
    fn a_committed_swap_is_rolled_back_and_its_version_recorded() {
        let (_folder, layout, marker) = armed();
        commit(&layout, &marker);
        assert_eq!(text(layout.install_path()), "new");
        let outcome = settled(&layout, &marker).expect("settled");
        assert_eq!(outcome, Outcome::RolledBack { restarted: false });
        assert_eq!(text(layout.install_path()), "old");
        assert_eq!(text(&layout.failed()), "new");
        assert!(was_rolled_back(&layout, "0.3.1").expect("history"));
        assert_eq!(marker::read(&layout.marker()).expect("read"), None);
    }

    #[test]
    fn recovery_after_the_rollback_exchange_keeps_the_old_copy_installed() {
        let (_folder, layout, marker) = armed();
        commit(&layout, &marker);
        fs::create_dir_all(layout.failed().parent().expect("parent")).expect("failed folder");
        record_rolled_back(&layout, &marker.version).expect("rollback decision");
        swap::exchange(layout.install_path(), &layout.backup()).expect("rollback exchange");
        assert_eq!(
            settled(&layout, &marker).expect("settled"),
            Outcome::RolledBack { restarted: false }
        );
        assert_eq!(text(layout.install_path()), "old");
        assert!(was_rolled_back(&layout, &marker.version).expect("history"));
    }

    #[test]
    fn a_recorded_rollback_cannot_be_confirmed() {
        let (_folder, layout, marker) = armed();
        commit(&layout, &marker);
        record_rolled_back(&layout, &marker.version).expect("rollback decision");
        assert!(!confirm(&layout, &marker.version).expect("confirmation refused"));
        assert_eq!(text(&layout.backup()), "old");
        assert_eq!(
            settled(&layout, &marker).expect("settled"),
            Outcome::RolledBack { restarted: false }
        );
        assert_eq!(text(layout.install_path()), "old");
    }

    #[test]
    fn an_unwritable_history_keeps_the_transaction_armed() {
        let (_folder, layout, marker) = armed();
        commit(&layout, &marker);
        fs::create_dir(layout.rolled_back_file()).expect("block history writes");
        assert!(matches!(settled(&layout, &marker), Err(UpdateError::Io(_))));
        assert_eq!(text(layout.install_path()), "new");
        assert_eq!(text(&layout.backup()), "old");
        assert_eq!(marker::read(&layout.marker()).expect("read"), Some(marker));
    }

    #[test]
    fn a_swap_that_stopped_after_its_exchange_is_rolled_back_from_the_staged_path() {
        let (_folder, layout, marker) = armed();
        exchange_by_hand(layout.install_path(), &marker.incoming);
        assert_eq!(text(layout.install_path()), "new");
        assert_eq!(text(&marker.incoming), "old");
        let outcome = settled(&layout, &marker).expect("settled");
        assert_eq!(outcome, Outcome::RolledBack { restarted: false });
        assert_eq!(text(layout.install_path()), "old");
    }

    #[test]
    fn an_empty_install_path_is_repaired_from_the_backup() {
        let (_folder, layout, marker) = armed();
        fs::create_dir_all(layout.backup().parent().expect("parent")).expect("backup folder");
        fs::rename(layout.install_path(), layout.backup()).expect("first rename of a swap");
        let outcome = settled(&layout, &marker).expect("settled");
        assert_eq!(outcome, Outcome::RolledBack { restarted: false });
        assert_eq!(text(layout.install_path()), "old");
        assert_eq!(text(&marker.incoming), "new");
    }

    #[test]
    fn an_empty_install_path_with_no_old_copy_is_an_error_not_a_guess() {
        let (_folder, layout, marker) = armed();
        fs::remove_file(layout.install_path()).expect("lost");
        let result = settled(&layout, &marker);
        assert!(
            matches!(result, Err(UpdateError::Swap(SwapError::NoOldCopy))),
            "{result:?}"
        );
        assert!(!layout.install_path().exists());
        assert_eq!(text(&marker.incoming), "new");
    }

    #[test]
    fn a_failed_restart_command_is_false_and_an_empty_one_runs_nothing() {
        assert!(!run_restart(&[]));
        assert!(!run_restart(&["/nonexistent/restart".into()]));
        assert!(run_restart(&["true".into()]));
    }
}
