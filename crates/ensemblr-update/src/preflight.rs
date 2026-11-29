//! Can this copy be replaced at all? When it can't, the app shows a message
//! and a link, never an admin prompt (ADR 0220).

use std::fs;
use std::path::{Path, PathBuf};

use rustix::fs::{Access, access};

/// The folder macOS puts an app in when it runs one from a disk image or the
/// Downloads folder, so that the app can't see where it came from.
const TRANSLOCATION_FOLDER: &str = "AppTranslocation";

/// Why a copy can't be updated in place.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Blocked {
    /// macOS runs the app from a randomised read-only path. The person has
    /// to move it to Applications.
    #[error("the app runs translocated from {0}; move it to Applications")]
    Translocated(PathBuf),
    /// The person can't replace what is at this path: no permission, or a
    /// read-only volume such as a disk image.
    #[error("{0} is not writable")]
    NotWritable(PathBuf),
}

/// Whether `path` runs under macOS's App Translocation.
#[must_use]
pub fn is_translocated(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == TRANSLOCATION_FOLDER)
}

/// Whether a file can be created in `folder`, which a missing permission, a
/// read-only volume or a restrictive ACL each answer with no.
fn can_create_in(folder: &Path) -> bool {
    tempfile::Builder::new()
        .prefix(".ensemblr-update-probe-")
        .tempfile_in(folder)
        .is_ok()
}

/// Checks that the person can swap what is at `install_path`: the folder
/// holding it takes new files, and a bundle directory can itself be moved
/// (moving a directory to another folder rewrites its `..`).
///
/// # Errors
///
/// [`Blocked::Translocated`] or [`Blocked::NotWritable`], the folder or
/// bundle named in the latter.
pub fn check(install_path: &Path) -> Result<(), Blocked> {
    let resolved = fs::canonicalize(install_path).unwrap_or_else(|_| install_path.to_owned());
    if is_translocated(&resolved) {
        return Err(Blocked::Translocated(resolved));
    }
    let parent = resolved
        .parent()
        .ok_or_else(|| Blocked::NotWritable(resolved.clone()))?;
    if !can_create_in(parent) {
        return Err(Blocked::NotWritable(parent.to_owned()));
    }
    if resolved.is_dir() && access(&resolved, Access::WRITE_OK).is_err() {
        return Err(Blocked::NotWritable(resolved));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn a_translocated_path_is_recognised() {
        assert!(is_translocated(Path::new(
            "/private/var/folders/x/T/AppTranslocation/ABC-123/d/Ensemblr.app"
        )));
        assert!(!is_translocated(Path::new("/Applications/Ensemblr.app")));
    }

    #[test]
    fn a_translocated_copy_is_blocked_before_anything_else() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let app = folder.path().join("AppTranslocation/ABC/d/Ensemblr.app");
        fs::create_dir_all(&app).expect("app");
        assert!(matches!(check(&app), Err(Blocked::Translocated(_))));
    }

    #[test]
    fn a_writable_bundle_and_folder_pass() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let app = folder.path().join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        assert_eq!(check(&app), Ok(()));
        let appimage = folder.path().join("Ensemblr.AppImage");
        fs::write(&appimage, b"x").expect("file");
        assert_eq!(check(&appimage), Ok(()));
    }

    #[test]
    fn a_folder_that_takes_no_new_files_blocks_the_copy() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let applications = folder.path().join("Applications");
        fs::create_dir(&applications).expect("folder");
        let app = applications.join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o555)).expect("chmod");
        let result = check(&app);
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o755)).expect("chmod");
        if rustix::process::geteuid().is_root() {
            return;
        }
        assert!(matches!(result, Err(Blocked::NotWritable(_))), "{result:?}");
    }

    #[test]
    fn a_bundle_that_cannot_be_moved_blocks_the_copy() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let app = folder.path().join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        fs::set_permissions(&app, fs::Permissions::from_mode(0o555)).expect("chmod");
        let result = check(&app);
        fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).expect("chmod");
        if rustix::process::geteuid().is_root() {
            return;
        }
        assert!(matches!(result, Err(Blocked::NotWritable(_))), "{result:?}");
    }
}
