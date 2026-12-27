//! Can this copy be replaced at all? When it can't, the app shows a message
//! and a link, never an admin prompt (ADR 0220).

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rustix::fs::{Access, access};

use crate::UpdateError;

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
    /// The staging folder is on another volume than the app, so the swap
    /// would be a copy and not a rename. The caller picks a staging folder on
    /// the app's volume, or shows the message and the link.
    #[error("{staging} is on another volume than {install}")]
    OtherVolume {
        /// The staging folder.
        staging: PathBuf,
        /// The app's bundle or AppImage.
        install: PathBuf,
    },
}

/// Whether `path` runs under macOS's App Translocation.
#[must_use]
pub fn is_translocated(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == TRANSLOCATION_FOLDER)
}

/// Probes whether `folder` accepts a new file, preserving the underlying error.
fn check_create_in(folder: &Path) -> io::Result<()> {
    tempfile::Builder::new()
        .prefix(".ensemblr-update-probe-")
        .tempfile_in(folder)
        .map(|_| ())
}

/// The device of `path`, or of its nearest ancestor that exists: where a
/// folder that is yet to be made will be. Returns `None` when none can be
/// read.
#[must_use]
pub fn device_of_nearest(path: &Path) -> Option<u64> {
    path.ancestors()
        .find_map(|ancestor| fs::metadata(ancestor).ok())
        .map(|meta| meta.dev())
}

/// Checks that the person can swap what is at `install_path`, staging in
/// `staging_dir`: the staging folder is on the app's volume, the folder
/// holding the app takes new files, and a bundle directory can itself be
/// moved (moving a directory to another folder rewrites its `..`).
///
/// # Errors
///
/// [`Blocked::Translocated`], [`Blocked::OtherVolume`] or
/// [`Blocked::NotWritable`], or a local I/O failure.
pub fn check(install_path: &Path, staging_dir: &Path) -> Result<(), UpdateError> {
    if fs::symlink_metadata(install_path).is_ok_and(|metadata| {
        (!metadata.is_dir() && !metadata.is_file())
            || metadata.uid() != rustix::process::geteuid().as_raw()
    }) {
        return Err(Blocked::NotWritable(install_path.to_owned()).into());
    }
    let resolved = fs::canonicalize(install_path).unwrap_or_else(|_| install_path.to_owned());
    if is_translocated(&resolved) {
        return Err(Blocked::Translocated(resolved).into());
    }
    let install_device = fs::metadata(&resolved).ok().map(|meta| meta.dev());
    if install_device.is_some() && device_of_nearest(staging_dir) != install_device {
        return Err(Blocked::OtherVolume {
            staging: staging_dir.to_owned(),
            install: resolved,
        }
        .into());
    }
    let parent = resolved
        .parent()
        .ok_or_else(|| Blocked::NotWritable(resolved.clone()))?;
    check_create_in(parent).map_err(|error| access_error(parent, error))?;
    if resolved.is_dir() {
        access(&resolved, Access::WRITE_OK)
            .map_err(|error| access_error(&resolved, error.into()))?;
    }
    Ok(())
}

/// Reports an access refusal for `path`, preserving other local I/O failures.
pub(crate) fn access_error(path: &Path, error: io::Error) -> UpdateError {
    if matches!(
        error.kind(),
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem
    ) {
        Blocked::NotWritable(path.to_owned()).into()
    } else {
        error.into()
    }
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
        assert!(matches!(
            check(&app, &folder.path().join("staging")),
            Err(UpdateError::Blocked(Blocked::Translocated(_)))
        ));
    }

    #[test]
    fn a_writable_bundle_and_folder_pass() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let app = folder.path().join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        check(&app, &folder.path().join("staging")).unwrap();
        let appimage = folder.path().join("Ensemblr.AppImage");
        fs::write(&appimage, b"x").expect("file");
        check(&appimage, &folder.path().join("staging")).unwrap();
    }

    #[test]
    fn a_folder_that_takes_no_new_files_blocks_the_copy() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let applications = folder.path().join("Applications");
        fs::create_dir(&applications).expect("folder");
        let app = applications.join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o555)).expect("chmod");
        let result = check(&app, &folder.path().join("staging"));
        fs::set_permissions(&applications, fs::Permissions::from_mode(0o755)).expect("chmod");
        if rustix::process::geteuid().is_root() {
            return;
        }
        assert!(
            matches!(result, Err(UpdateError::Blocked(Blocked::NotWritable(_)))),
            "{result:?}"
        );
    }

    #[test]
    fn a_bundle_that_cannot_be_moved_blocks_the_copy() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let app = folder.path().join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        fs::set_permissions(&app, fs::Permissions::from_mode(0o555)).expect("chmod");
        let result = check(&app, &folder.path().join("staging"));
        fs::set_permissions(&app, fs::Permissions::from_mode(0o755)).expect("chmod");
        if rustix::process::geteuid().is_root() {
            return;
        }
        assert!(
            matches!(result, Err(UpdateError::Blocked(Blocked::NotWritable(_)))),
            "{result:?}"
        );
    }

    #[test]
    fn a_staging_folder_on_another_volume_blocks_the_copy() {
        let Some(other_volume) = another_volume() else {
            return;
        };
        let folder = tempfile::tempdir().expect("scratch folder");
        let app = folder.path().join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        let staging = other_volume.join("ensemblr-update-test-staging");
        let result = check(&app, &staging);
        assert!(
            matches!(
                result,
                Err(UpdateError::Blocked(Blocked::OtherVolume { .. }))
            ),
            "{result:?}"
        );
    }

    /// A folder that is on another volume than the scratch folders, when
    /// this machine has one to hand: `/dev/shm` on Linux, the sealed system
    /// volume's `/usr` on macOS.
    fn another_volume() -> Option<PathBuf> {
        let candidate = if cfg!(target_os = "macos") {
            Path::new("/usr/bin")
        } else {
            Path::new("/dev/shm")
        };
        let scratch = tempfile::tempdir().ok()?;
        let differs = device_of_nearest(candidate)? != device_of_nearest(scratch.path())?;
        differs.then(|| candidate.to_owned())
    }

    #[test]
    fn a_staging_folder_that_is_yet_to_be_made_counts_by_its_nearest_ancestor() {
        let folder = tempfile::tempdir().expect("scratch folder");
        let app = folder.path().join("Ensemblr.app");
        fs::create_dir(&app).expect("app");
        let staging = folder.path().join("not/made/yet");
        check(&app, &staging).unwrap();
    }
}
