//! Running from inside an AppImage (ADR 0024).
//!
//! A program started from inside the image's mount loses its files when the
//! process that mounted the image exits. Anything that has to outlive it, the
//! daemon or a login entry, starts through the AppImage file instead, which
//! mounts a copy of its own.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The variable that makes an AppImage unpack itself instead of mounting.
pub const EXTRACT_AND_RUN: &str = "APPIMAGE_EXTRACT_AND_RUN";

/// The variable that keeps an unpacked copy after its process exits.
pub const NO_CLEANUP: &str = "NO_CLEANUP";

/// The AppImage file that has to start `program`, when `program` is inside
/// that image's mount.
///
/// Every program an AppImage starts inherits `APPIMAGE`, so it counts only
/// when `program` is under `APPDIR`, the image's own mount.
///
/// # Arguments
///
/// * `program` - The executable that would otherwise be started.
/// * `appimage` - The value of `APPIMAGE`, the file the runtime started from.
/// * `appdir` - The value of `APPDIR`, where the runtime mounted it.
///
/// # Returns
///
/// The AppImage's path, or `None` outside an AppImage or for a program that
/// isn't inside its mount.
#[must_use]
pub fn launcher(
    program: &Path,
    appimage: Option<OsString>,
    appdir: Option<OsString>,
) -> Option<PathBuf> {
    let appimage = appimage.filter(|value| !value.is_empty())?;
    let appdir = appdir.filter(|value| !value.is_empty())?;
    program
        .starts_with(Path::new(&appdir))
        .then(|| PathBuf::from(appimage))
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use super::launcher;

    /// `text` as the value of an environment variable.
    fn set(text: &str) -> OsString {
        OsString::from(text)
    }

    #[test]
    fn a_program_inside_the_mount_starts_through_the_image() {
        let program = Path::new("/tmp/.mount_x/usr/bin/ensemblr-daemon");
        assert_eq!(
            launcher(
                program,
                Some(set("/home/a/E.AppImage")),
                Some(set("/tmp/.mount_x"))
            ),
            Some("/home/a/E.AppImage".into())
        );
    }

    #[test]
    fn a_program_outside_the_mount_starts_as_it_is() {
        let program = Path::new("/usr/bin/ensemblr-daemon");
        assert_eq!(
            launcher(
                program,
                Some(set("/home/a/E.AppImage")),
                Some(set("/tmp/.mount_x"))
            ),
            None
        );
    }

    #[test]
    fn without_the_runtimes_variables_nothing_is_an_appimage() {
        let program = Path::new("/tmp/.mount_x/usr/bin/ensemblr-daemon");
        assert_eq!(launcher(program, None, Some(set("/tmp/.mount_x"))), None);
        assert_eq!(
            launcher(program, Some(set("/home/a/E.AppImage")), None),
            None
        );
        assert_eq!(launcher(program, Some(set("")), Some(set(""))), None);
    }
}
