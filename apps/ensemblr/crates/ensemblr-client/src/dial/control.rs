//! Where `ssh` keeps an [`super::SshDial`]'s control sockets.
//!
//! `ControlPath` is `<folder>/%C`, a 40-character hash, and the master first
//! binds `<that>.<16 random characters>`. The whole path has to fit in
//! `sun_path`, or `ssh` logs in and then quits with "too long for Unix domain
//! socket". Under `~/Library/Application Support/` it doesn't fit, so a
//! folder that deep gives way to a private one of this user's in `/tmp`.

use std::io;
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

/// `sun_path`'s size, its terminating NUL included.
const SUN_PATH: usize = if cfg!(target_os = "macos") { 104 } else { 108 };

/// What `ssh` puts after the folder: `/`, `%C`, `.` and 16 random characters.
const AFTER_FOLDER: usize = 1 + 40 + 1 + 16;

/// The folder for `ssh`'s control sockets: `preferred` when the longest
/// socket `ssh` makes there fits in `sun_path`, else `/tmp/ensemblr-<uid>`.
#[must_use]
pub fn ssh_control_dir(preferred: &Path) -> PathBuf {
    if fits(preferred) {
        preferred.to_path_buf()
    } else {
        PathBuf::from(format!(
            "/tmp/ensemblr-{}",
            rustix::process::getuid().as_raw()
        ))
    }
}

fn fits(folder: &Path) -> bool {
    folder.as_os_str().len() + AFTER_FOLDER < SUN_PATH
}

/// Makes `folder` if it isn't there and keeps it this user's alone: a link,
/// or a folder someone else made first in `/tmp`, is refused.
pub(super) fn prepare(folder: &Path) -> io::Result<()> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    let meta = std::fs::symlink_metadata(folder)?;
    if !meta.is_dir() || meta.uid() != rustix::process::getuid().as_raw() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "isn't a folder of this user's own",
        ));
    }
    // A folder an older build made with the default mode.
    if meta.mode() & 0o077 != 0 {
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_whose_sockets_fit_is_kept() {
        let folder = Path::new("/run/user/1000/ensemblr/ssh");

        assert_eq!(ssh_control_dir(folder), folder);
    }

    #[test]
    fn the_macos_app_folder_gives_way_to_a_short_one_that_fits() {
        // The folder that broke Add Environment on a Mac, with a long user name.
        let home = format!("/Users/{}", "a".repeat(32));
        let deep = Path::new(&home).join("Library/Application Support/Ensemblr Next/ssh");

        let folder = ssh_control_dir(&deep);

        assert!(folder.starts_with("/tmp"), "{}", folder.display());
        assert!(fits(&folder), "{}", folder.display());
        assert!(!fits(&deep));
    }

    #[test]
    fn prepare_makes_a_private_folder() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("run").join("ssh");

        prepare(&folder).unwrap();

        let mode = std::fs::metadata(&folder).unwrap().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }

    #[test]
    fn prepare_tightens_a_folder_others_could_read() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("ssh");
        std::fs::create_dir(&folder).unwrap();
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();

        prepare(&folder).unwrap();

        let mode = std::fs::metadata(&folder).unwrap().mode() & 0o777;
        assert_eq!(mode, 0o700);
    }

    #[test]
    fn prepare_refuses_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("elsewhere");
        std::fs::create_dir(&target).unwrap();
        let link = dir.path().join("ssh");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let error = prepare(&link).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }
}
