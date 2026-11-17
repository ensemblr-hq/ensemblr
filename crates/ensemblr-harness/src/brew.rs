//! Finding Homebrew without a login shell.
//!
//! A daemon started by launchd has a `PATH` of `/usr/bin:/bin:/usr/sbin:/sbin`,
//! so `brew` isn't on it, and asking the login shell for one costs seconds
//! the wizard can't spare. Homebrew lives at one of two prefixes.

use std::path::{Path, PathBuf};

use crate::locate::find_executable;

/// The directories Homebrew's `brew` is in: Apple Silicon's prefix, then
/// Intel's.
pub const BREW_DIRECTORIES: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

/// Homebrew's `brew`, at its usual places.
pub async fn find_brew() -> Option<PathBuf> {
    let directories: Vec<PathBuf> = BREW_DIRECTORIES.iter().map(PathBuf::from).collect();
    find_brew_in(&directories).await
}

/// The first executable `brew` in `directories`: [`find_brew`] with the
/// places named by the caller, for a test.
pub async fn find_brew_in(directories: &[impl AsRef<Path>]) -> Option<PathBuf> {
    let directories: Vec<PathBuf> = directories
        .iter()
        .map(|directory| directory.as_ref().to_path_buf())
        .collect();
    find_executable("brew", &directories).await
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;

    use super::{BREW_DIRECTORIES, find_brew_in};

    fn brew_at(directory: &std::path::Path, mode: u32) -> std::path::PathBuf {
        let path = directory.join("brew");
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
        path
    }

    #[tokio::test]
    async fn the_first_directory_with_an_executable_brew_wins() {
        let silicon = tempfile::tempdir().unwrap();
        let intel = tempfile::tempdir().unwrap();
        let _not_executable = brew_at(silicon.path(), 0o644);
        let found = brew_at(intel.path(), 0o755);

        assert_eq!(
            find_brew_in(&[silicon.path(), intel.path()]).await,
            Some(found)
        );
        assert_eq!(find_brew_in(&[silicon.path()]).await, None);
        let none: [&std::path::Path; 0] = [];
        assert_eq!(find_brew_in(&none).await, None);
    }

    #[test]
    fn homebrew_has_its_two_prefixes() {
        assert_eq!(BREW_DIRECTORIES, ["/opt/homebrew/bin", "/usr/local/bin"]);
    }
}
