//! What decides an install's fate: confirming it, rolling it back, and
//! repairing a swap that stopped half way. Each runs under the staging
//! folder's lock, which the caller holds and passes in as proof, so that a
//! late confirm can't race a rollback.

use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};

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

/// The version a rollback gave up on, which no check offers again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct RolledBack {
    version: String,
}

/// Clears the marker if it names `version`, which is how the new daemon says
/// it has started. A marker for another version is another install's and is
/// left alone.
///
/// # Errors
///
/// The file system's error when the lock or the marker can't be used.
pub fn confirm(layout: &Layout, version: &str) -> io::Result<bool> {
    let _lock = layout.lock()?;
    match marker::read(&layout.marker())? {
        Some(marker) if marker.version == version => {
            marker::clear(&layout.marker())?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// Decides what `marker`'s install came to and sets the disk right, by where
/// the staged copy is rather than by what anyone says:
///
/// - the new copy is at the install path: rolls back;
/// - the install path is empty: puts the old copy there;
/// - anything else: the swap never happened, so only the marker goes.
///
/// # Errors
///
/// A [`SwapError`] when the old copy can't be put back, or none can be found.
pub fn settle(layout: &Layout, marker: &Marker, lock: &LockGuard) -> Result<Outcome, SwapError> {
    let current = layout.install_path();
    match marker::identity(current) {
        Ok(identity) if identity == (marker.new_dev, marker.new_ino) => {
            roll_back(layout, marker, lock)
        }
        Ok(_) => {
            clear_marker(layout);
            Ok(Outcome::Aborted)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => roll_back(layout, marker, lock),
        Err(source) => Err(SwapError::Aside {
            path: current.to_owned(),
            source,
        }),
    }
}

/// Puts the old copy back at the install path, moves the new one to the failed
/// folder, records the version as rolled back and clears the marker.
///
/// # Errors
///
/// [`SwapError::NoOldCopy`] when the old copy is nowhere, and the swap's own
/// errors otherwise.
pub fn roll_back(
    layout: &Layout,
    marker: &Marker,
    _lock: &LockGuard,
) -> Result<Outcome, SwapError> {
    let old = old_copy(layout, marker).ok_or(SwapError::NoOldCopy)?;
    let failed = layout.failed();
    if let Some(folder) = failed.parent() {
        fs::create_dir_all(folder).map_err(|source| SwapError::Aside {
            path: failed.clone(),
            source,
        })?;
    }
    swap::replace(layout.install_path(), &old, &failed)?;
    record_rolled_back(layout, &marker.version);
    clear_marker(layout);
    Ok(Outcome::RolledBack { restarted: false })
}

/// Deletes the backup, which a confirmed install no longer needs.
pub fn drop_backup(layout: &Layout, _lock: &LockGuard) {
    if let Err(error) = swap::remove_any(&layout.backup()) {
        tracing::warn!(%error, "couldn't delete the backup after a good update");
    }
}

/// The version the last rollback gave up on, if there was one.
#[must_use]
pub fn rolled_back_version(layout: &Layout) -> Option<String> {
    let bytes = fs::read(layout.rolled_back_file()).ok()?;
    serde_json::from_slice::<RolledBack>(&bytes)
        .ok()
        .map(|record| record.version)
}

/// Runs the restart command, program first; false when there is none, it
/// can't run or it fails. Run it without the lock: the daemon it starts
/// confirms under it.
#[must_use]
pub fn run_restart(command: &[String]) -> bool {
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
    if backup.symlink_metadata().is_ok() {
        return Some(backup);
    }
    let staged = &marker.incoming;
    (staged.symlink_metadata().is_ok() && !marker.is_new_copy(staged)).then(|| staged.clone())
}

/// Records that `version` was installed and rolled back.
fn record_rolled_back(layout: &Layout, version: &str) {
    let record = RolledBack {
        version: version.to_owned(),
    };
    let written = serde_json::to_vec(&record)
        .map_err(io::Error::other)
        .and_then(|bytes| marker::write_atomic(&layout.rolled_back_file(), &bytes));
    if let Err(error) = written {
        tracing::warn!(%error, "couldn't record the rolled-back version");
    }
}

/// Removes the marker; a failure is logged, since the swap's state is
/// already right.
fn clear_marker(layout: &Layout) {
    if let Err(error) = marker::clear(&layout.marker()) {
        tracing::warn!(%error, "couldn't clear the marker");
    }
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
    fn settled(layout: &Layout, marker: &Marker) -> Result<Outcome, SwapError> {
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
        let (_folder, layout, _marker) = armed();
        assert!(!confirm(&layout, "0.3.0").expect("confirm"));
        assert!(marker::read(&layout.marker()).expect("read").is_some());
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
        assert_eq!(rolled_back_version(&layout), None);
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
        assert_eq!(rolled_back_version(&layout).as_deref(), Some("0.3.1"));
        assert_eq!(marker::read(&layout.marker()).expect("read"), None);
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
        assert!(matches!(result, Err(SwapError::NoOldCopy)), "{result:?}");
        assert!(!layout.install_path().exists());
        assert_eq!(text(&marker.incoming), "new");
    }

    #[test]
    fn a_failed_restart_command_is_false_and_an_empty_one_runs_nothing() {
        assert!(!run_restart(&[]));
        assert!(!run_restart(&["/nonexistent/restart".to_owned()]));
        assert!(run_restart(&["true".to_owned()]));
    }
}
