//! Running from inside an AppImage (ADR 0024).
//!
//! A program started from inside the image's mount loses its files when the
//! process that mounted the image exits. Anything that has to outlive it, the
//! daemon or a login entry, starts through the AppImage file instead, which
//! mounts a copy of its own.

use rustix::fs::{Mode, OFlags};
use std::ffi::{OsStr, OsString};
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
    let mount = appdir.filter(|path| !path.is_empty()).map(PathBuf::from);
    if inside_appdir(program, mount.as_deref()) == Some(false) {
        return None;
    }
    Some(PathBuf::from(appimage))
}

/// Returns the AppImage named by `appimage` only if `program` resolves inside
/// the runtime directory named by `appdir`.
#[must_use]
pub fn verified_launcher(
    program: Option<&Path>,
    appimage: Option<OsString>,
    appdir: Option<&OsStr>,
) -> Option<PathBuf> {
    let appimage = appimage.filter(|value| !value.is_empty())?;
    let mount = appdir.filter(|path| !path.is_empty()).map(Path::new);
    (inside_appdir(program, mount) == Some(true)).then(|| PathBuf::from(appimage))
}

/// Reports whether `program` resolves beneath `appdir`, or returns `None` if
/// either path cannot be resolved.
fn inside_appdir(program: Option<&Path>, appdir: Option<&Path>) -> Option<bool> {
    let executable = program?.canonicalize().ok()?;
    let mount = appdir?.canonicalize().ok()?;
    Some(executable != mount && executable.starts_with(mount))
}

/// Removes runtime variables from `command` before configuring a new extraction.
/// When `inherited_appimage` is set, also drops the parent image's library search path.
pub fn scrub_launch(command: &mut std::process::Command, inherited_appimage: bool) {
    use ensemblr_base::appimage::{ORIGINAL_TMPDIR, TMPDIR_WAS_UNSET, scrub};

    scrub(command);
    if inherited_appimage {
        command.env_remove("LD_LIBRARY_PATH");
    }
    command
        .env_remove(ORIGINAL_TMPDIR)
        .env_remove(TMPDIR_WAS_UNSET);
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
                verified_launcher(
                    Some(&executable),
                    Some(IMAGE.into()),
                    Some(appdir.as_os_str())
                ),
                Some(IMAGE.into())
            );
        }
    }

    /// Refuses inherited images when the executable's containment is unverified.
    #[test]
    fn verified_launcher_requires_both_paths_and_real_containment() {
        let scratch = tempfile::tempdir().unwrap();
        let mount = scratch.path().join("mount");
        let outside = scratch.path().join("mount-other");
        fs::create_dir(&mount).unwrap();
        File::create(&outside).unwrap();
        let alias = mount.join("cli");
        symlink(&outside, &alias).unwrap();
        for (program, appdir) in [
            (Some(outside.as_path()), Some(mount.as_path())),
            (Some(alias.as_path()), Some(mount.as_path())),
            (None, Some(mount.as_path())),
            (Some(outside.as_path()), None),
            (
                Some(outside.as_path()),
                Some(Path::new("/nonexistent/mount")),
            ),
        ] {
            assert_eq!(
                verified_launcher(program, Some(IMAGE.into()), appdir.map(Path::as_os_str)),
                None
            );
        }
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
