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

/// The variable that carries the caller's `TMPDIR`, possibly empty, to the
/// daemon's AppRun, which restores it after the runtime unpacked into a
/// private one.
pub const ORIGINAL_TMPDIR: &str = "ENSEMBLR_ORIGINAL_TMPDIR";

/// Set to `1`, in place of [`ORIGINAL_TMPDIR`], when the caller had no
/// `TMPDIR`: AppRun then unsets it rather than restoring an empty one.
pub const TMPDIR_WAS_UNSET: &str = "ENSEMBLR_TMPDIR_WAS_UNSET";

/// The prefix of the folder the runtime unpacks an image to.
const EXTRACTED_PREFIX: &str = "appimage_extracted_";

/// Every variable the AppImage runtime or its launcher leaves in the
/// environment of what it starts. The daemon removes them from every agent,
/// terminal and script it starts: `ARGV0` makes zsh name every external
/// command after the image, and the rest make any other AppImage they open
/// unpack itself and leave its copy behind.
pub const LEAKED: [&str; 6] = [
    "APPIMAGE",
    "APPDIR",
    "ARGV0",
    "OWD",
    EXTRACT_AND_RUN,
    NO_CLEANUP,
];

/// Whether `name` is one of [`LEAKED`].
#[must_use]
pub fn is_leaked(name: &OsStr) -> bool {
    LEAKED.iter().any(|leaked| name == OsStr::new(leaked))
}

/// Whether the image runs unpacked rather than mounted: the variable is set,
/// or `appdir` sits in the runtime's `appimage_extracted_*` folder, which is
/// all `--appimage-extract-and-run` leaves to tell.
///
/// # Arguments
///
/// * `extract_and_run` - The value of `APPIMAGE_EXTRACT_AND_RUN`.
/// * `appdir` - The value of `APPDIR`.
#[must_use]
pub fn is_extracted(extract_and_run: Option<&OsStr>, appdir: Option<&OsStr>) -> bool {
    extract_and_run.is_some_and(|value| !value.is_empty())
        || appdir.is_some_and(|appdir| {
            Path::new(appdir).components().any(|part| {
                matches!(part, Component::Normal(name)
                    if name.as_encoded_bytes().starts_with(EXTRACTED_PREFIX.as_bytes()))
            })
        })
}

/// The variables that start the daemon from an unpacked image into `base`,
/// a folder of the daemon's own: unpack instead of mount, keep the copy,
/// and put the runtime's `TMPDIR` there, with the caller's carried in
/// [`ORIGINAL_TMPDIR`], or [`TMPDIR_WAS_UNSET`] when it had none, for AppRun
/// to restore before it runs the daemon. An explicitly empty `TMPDIR` is
/// restored empty, not unset. `base` is never empty, which matters because
/// the runtime reads an empty `TMPDIR` as a base of `/`.
///
/// # Arguments
///
/// * `base` - The private folder the runtime unpacks into.
/// * `tmpdir` - The caller's `TMPDIR`, if any.
#[must_use]
pub fn daemon_extract_env(base: &Path, tmpdir: Option<OsString>) -> Vec<(&'static str, OsString)> {
    let original = tmpdir.map_or((TMPDIR_WAS_UNSET, "1".into()), |value| {
        (ORIGINAL_TMPDIR, value)
    });
    vec![
        (EXTRACT_AND_RUN, "1".into()),
        (NO_CLEANUP, "1".into()),
        ("TMPDIR", base.as_os_str().to_owned()),
        original,
    ]
}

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

    use super::{daemon_extract_env, is_extracted, is_leaked, launcher};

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

    #[test]
    fn extract_mode_is_the_variable_or_the_runtimes_folder() {
        let folder = OsString::from("/tmp/appimage_extracted_0123abcd");
        assert!(is_extracted(Some(OsStr::new("1")), None));
        assert!(is_extracted(None, Some(folder.as_os_str())));
        assert!(is_extracted(
            None,
            Some(OsStr::new("/c/appimage_extracted_9/squashfs-root"))
        ));
        assert!(!is_extracted(
            Some(OsStr::new("")),
            Some(OsStr::new("/tmp/.mount_x"))
        ));
        assert!(!is_extracted(None, None));
    }

    #[test]
    fn the_daemon_unpacks_privately_and_keeps_the_callers_tmpdir() {
        let env = daemon_extract_env(Path::new("/c/extract"), Some("/var/tmp".into()));
        assert_eq!(env[0], ("APPIMAGE_EXTRACT_AND_RUN", "1".into()));
        assert_eq!(env[1], ("NO_CLEANUP", "1".into()));
        assert_eq!(env[2], ("TMPDIR", "/c/extract".into()));
        assert_eq!(env[3], ("ENSEMBLR_ORIGINAL_TMPDIR", "/var/tmp".into()));
        let empty = daemon_extract_env(Path::new("/c/extract"), Some(OsString::new()));
        assert_eq!(empty[3], ("ENSEMBLR_ORIGINAL_TMPDIR", OsString::new()));
        let none = daemon_extract_env(Path::new("/c/extract"), None);
        assert_eq!(none[3], ("ENSEMBLR_TMPDIR_WAS_UNSET", "1".into()));
        assert_eq!(none.len(), 4);
    }

    #[test]
    fn the_runtimes_variables_are_leaks_and_others_are_not() {
        for leaked in ["APPIMAGE", "APPDIR", "ARGV0", "OWD", "NO_CLEANUP"] {
            assert!(is_leaked(OsStr::new(leaked)), "{leaked}");
        }
        assert!(is_leaked(OsStr::new("APPIMAGE_EXTRACT_AND_RUN")));
        assert!(!is_leaked(OsStr::new("PATH")));
        assert!(!is_leaked(OsStr::new("APPIMAGE_OTHER")));
    }
}
