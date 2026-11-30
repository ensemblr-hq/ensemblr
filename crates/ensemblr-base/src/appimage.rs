//! What the AppImage runtime puts in an app's environment (ADR 0024), and
//! keeping it from the programs the app's daemon starts.
//!
//! A daemon may keep these variables for itself, as its updater needs
//! `APPIMAGE`. Every command it builds for another program goes through
//! [`scrub`] instead of the daemon changing its own environment.

use std::ffi::{OsStr, OsString};
use std::path::{Component, Path};
use std::process::Command;

/// The variable that makes an AppImage unpack itself instead of mounting.
pub const EXTRACT_AND_RUN: &str = "APPIMAGE_EXTRACT_AND_RUN";

/// The variable that keeps an unpacked copy after its process exits.
pub const NO_CLEANUP: &str = "NO_CLEANUP";

/// The prefix of the folder the runtime unpacks an image to.
const EXTRACTED_PREFIX: &str = "appimage_extracted_";

/// Every variable the AppImage runtime or its launcher leaves in the
/// environment of what it starts. A daemon removes them from every agent,
/// MCP server, terminal and script it starts: `APPIMAGE` and `APPDIR` make a
/// program take itself for part of the image, `ARGV0` makes zsh name every
/// external command after it, and the two extract variables make any other
/// AppImage unpack itself and leave its copy behind.
pub const LEAKED: [&str; 8] = [
    "APPIMAGE",
    "APPDIR",
    "ARGV0",
    "OWD",
    EXTRACT_AND_RUN,
    NO_CLEANUP,
    "TARGET_APPIMAGE",
    "FUSERMOUNT_PROG",
];

/// Whether `name` is one of [`LEAKED`].
#[must_use]
pub fn is_leaked(name: &OsStr) -> bool {
    LEAKED.iter().any(|leaked| name == OsStr::new(leaked))
}

/// Removes every [`LEAKED`] variable from what `command` will run with: the
/// inherited ones, and those set on it so far. One set on it afterwards
/// stays, so call this after the login shell's environment and before
/// anything the user chose for this program. Starts nothing, and leaves
/// this process's own environment alone.
pub fn scrub(command: &mut Command) {
    for name in LEAKED {
        command.env_remove(name);
    }
}

/// Reports whether `appdir` names the runtime's unpacked AppImage directory.
#[must_use]
pub fn is_extracted(appdir: Option<&OsStr>) -> bool {
    appdir.is_some_and(|appdir| {
        matches!(Path::new(appdir).components().next_back(), Some(Component::Normal(name))
            if name.as_encoded_bytes().strip_prefix(EXTRACTED_PREFIX.as_bytes())
                .is_some_and(|suffix| !suffix.is_empty()))
    })
}

/// The variable that carries the caller's `TMPDIR`, possibly empty, to the
/// entry point, which restores it after the runtime unpacked into a
/// private one.
pub const ORIGINAL_TMPDIR: &str = "ENSEMBLR_ORIGINAL_TMPDIR";

/// Set to `1`, in place of [`ORIGINAL_TMPDIR`], when the caller had no
/// `TMPDIR`: `AppRun` then unsets it rather than restoring an empty one.
pub const TMPDIR_WAS_UNSET: &str = "ENSEMBLR_TMPDIR_WAS_UNSET";

/// The variables that start a program from an unpacked image into `base`,
/// a private folder of its own: unpack instead of mounting and put the
/// runtime's `TMPDIR` there, with the caller's carried in
/// [`ORIGINAL_TMPDIR`], or [`TMPDIR_WAS_UNSET`] when it had none, for `AppRun`
/// to restore before it runs the program. An explicitly empty `TMPDIR` is
/// restored empty, not unset. `base` is never empty, which matters because
/// the runtime reads an empty `TMPDIR` as a base of `/`.
///
/// # Arguments
///
/// * `base` - The private folder the runtime unpacks into.
/// * `tmpdir` - The caller's `TMPDIR`, if any.
#[must_use]
pub fn private_extract_env(base: &Path, tmpdir: Option<OsString>) -> [(&'static str, OsString); 3] {
    let original = tmpdir.map_or((TMPDIR_WAS_UNSET, "1".into()), |value| {
        (ORIGINAL_TMPDIR, value)
    });
    [
        (EXTRACT_AND_RUN, "1".into()),
        ("TMPDIR", base.as_os_str().to_owned()),
        original,
    ]
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::path::Path;
    use std::process::Command;

    use super::{LEAKED, is_extracted, is_leaked, private_extract_env, scrub};

    #[test]
    fn a_scrubbed_command_drops_the_runtimes_variables_and_keeps_others() {
        let mut command = Command::new("/usr/bin/env");
        command.env("KEEP_ME", "kept");
        for name in LEAKED {
            command.env(name, "leaked");
        }

        scrub(&mut command);

        let envs: Vec<_> = command.get_envs().collect();
        for name in [
            "APPIMAGE",
            "APPDIR",
            "ARGV0",
            "OWD",
            "APPIMAGE_EXTRACT_AND_RUN",
            "NO_CLEANUP",
            "TARGET_APPIMAGE",
            "FUSERMOUNT_PROG",
        ] {
            assert!(envs.contains(&(OsStr::new(name), None)), "{name}");
        }
        assert!(envs.contains(&(OsStr::new("KEEP_ME"), Some(OsStr::new("kept")))));
    }

    /// Detects an unpacked image from `APPDIR` alone, even after `AppRun` clears the flags.
    #[test]
    fn extract_mode_uses_the_runtimes_folder() {
        assert!(is_extracted(Some(OsStr::new(
            "/tmp/appimage_extracted_0123abcd"
        ))));
        assert!(!is_extracted(Some(OsStr::new("/tmp/.mount_image"))));
        assert!(!is_extracted(Some(OsStr::new(
            "/tmp/appimage_extracted_9/other"
        ))));
        assert!(!is_extracted(None));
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

    #[test]
    fn a_private_extraction_and_keeps_the_callers_tmpdir() {
        let env = private_extract_env(Path::new("/c/extract"), Some("/var/tmp".into()));
        assert_eq!(env[0], ("APPIMAGE_EXTRACT_AND_RUN", "1".into()));
        assert_eq!(env[1], ("TMPDIR", "/c/extract".into()));
        assert_eq!(env[2], ("ENSEMBLR_ORIGINAL_TMPDIR", "/var/tmp".into()));
        let empty = private_extract_env(Path::new("/c/extract"), Some(OsString::new()));
        assert_eq!(empty[2], ("ENSEMBLR_ORIGINAL_TMPDIR", OsString::new()));
        let none = private_extract_env(Path::new("/c/extract"), None);
        assert_eq!(none[2], ("ENSEMBLR_TMPDIR_WAS_UNSET", "1".into()));
    }
}
