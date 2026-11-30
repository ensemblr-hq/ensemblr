//! Running from inside an AppImage (ADR 0024).
//!
//! A program started from inside the image's mount loses its files when the
//! process that mounted the image exits. Anything that has to outlive it, the
//! daemon or a login entry, starts through the AppImage file instead, which
//! mounts a copy of its own.

use rustix::fs::{Mode, OFlags};
use std::ffi::OsString;
use std::fs::{File, Permissions};
use std::io;
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

pub use ensemblr_base::appimage::{
    EXTRACT_AND_RUN, LEAKED, NO_CLEANUP, is_extracted, is_leaked, private_extract_env,
};

/// Opens the app cache at `path` without following a symlink and removes its
/// group and other write bits. Returns the checked directory handle.
///
/// # Errors
///
/// The cache could not be opened or secured, or is owned by another user.
pub fn secure_cache(path: &Path) -> io::Result<File> {
    secure_cache_with(path, |handle, mode| {
        handle.set_permissions(Permissions::from_mode(mode))
    })
}

/// Secures the cache at `path` with `set_mode`, then verifies its owner and mode.
fn secure_cache_with(
    path: &Path,
    set_mode: impl FnOnce(&File, u32) -> io::Result<()>,
) -> io::Result<File> {
    let handle = File::from(rustix::fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )?);
    let before = handle.metadata()?;
    let uid = rustix::process::geteuid().as_raw();
    if before.uid() != uid {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "AppImage cache belongs to another user",
        ));
    }
    if before.mode() & 0o022 != 0 {
        set_mode(&handle, before.mode() & !0o022)?;
    }
    let after = handle.metadata()?;
    if after.uid() != uid || after.mode() & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "AppImage cache is still writable by other users",
        ));
    }
    Ok(handle)
}

/// Returns the image named by `appimage` if the running `program` is inside
/// `appdir`, the runtime's mount or extraction directory. If either path
/// cannot be resolved, prefer the image launcher so a daemon gets its own copy.
#[must_use]
pub fn launcher(
    program: Option<&Path>,
    appimage: Option<OsString>,
    appdir: Option<OsString>,
) -> Option<PathBuf> {
    let appimage = appimage.filter(|value| !value.is_empty())?;
    let executable = program.and_then(|path| path.canonicalize().ok());
    let mount = appdir
        .filter(|value| !value.is_empty())
        .and_then(|path| Path::new(&path).canonicalize().ok());
    match (executable, mount) {
        (Some(executable), Some(mount)) if !executable.starts_with(&mount) => None,
        _ => Some(PathBuf::from(appimage)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    const IMAGE: &str = "/home/a/E.AppImage";

    /// Checks real containment with a relative TMPDIR and a symlinked TMPDIR.
    #[test]
    fn launcher_resolves_relative_and_symlinked_tmpdir() {
        let scratch = tempfile::tempdir_in(".").unwrap();
        let relative = Path::new(scratch.path().file_name().unwrap());
        let mount = relative.join("appimage_extracted_fixture");
        fs::create_dir(&mount).unwrap();
        let executable = fs::canonicalize(&mount).unwrap().join("app");
        File::create(&executable).unwrap();
        let alias = relative.join("symlink-tmpdir");
        symlink(relative.canonicalize().unwrap(), &alias).unwrap();

        for appdir in [mount, alias.join("appimage_extracted_fixture")] {
            assert_eq!(
                launcher(Some(&executable), Some(IMAGE.into()), Some(appdir.into())),
                Some(IMAGE.into())
            );
        }
    }

    /// Checks component boundaries and the safe launcher when a path is unknown.
    #[test]
    fn launcher_checks_components_and_falls_back_on_unresolved_paths() {
        let scratch = tempfile::tempdir().unwrap();
        let mount = scratch.path().join("mount");
        let outside = scratch.path().join("mount-other");
        fs::create_dir(&mount).unwrap();
        File::create(&outside).unwrap();
        let dir = Some(mount.into_os_string());
        assert_eq!(
            launcher(Some(&outside), Some(IMAGE.into()), dir.clone()),
            None
        );
        assert_eq!(
            launcher(None, Some(IMAGE.into()), dir.clone()),
            Some(IMAGE.into())
        );
        assert_eq!(
            launcher(
                Some(&outside),
                Some(IMAGE.into()),
                Some(scratch.path().join("missing").into())
            ),
            Some(IMAGE.into())
        );
        assert_eq!(launcher(Some(&outside), None, dir), None);
    }

    /// Checks cache hardening, symlink refusal, and a mode change that did not take.
    #[test]
    fn secure_cache_checks_the_open_directory_after_hardening() {
        let scratch = tempfile::tempdir().unwrap();
        let cache = scratch.path().join("app-cache");
        fs::create_dir(&cache).unwrap();
        fs::set_permissions(&cache, Permissions::from_mode(0o775)).unwrap();
        let error = secure_cache_with(&cache, |_, _| Ok(())).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(
            error.to_string(),
            "AppImage cache is still writable by other users"
        );
        let mode = |handle: File| handle.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(secure_cache(&cache).unwrap()), 0o755);
        fs::set_permissions(&cache, Permissions::from_mode(0o700)).unwrap();
        assert_eq!(mode(secure_cache(&cache).unwrap()), 0o700);
        let alias = scratch.path().join("alias");
        symlink(&cache, &alias).unwrap();
        assert!(secure_cache(&alias).is_err());
        assert_eq!(mode(File::open(cache).unwrap()), 0o700);
    }
}
