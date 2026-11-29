//! This process's places, from its environment: the one place that reads
//! the variables of [`ensemblr_core::paths`], for the daemon and the
//! clients alike.

use std::fs::{self, DirBuilder, Permissions};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

use ensemblr_core::paths::{self, Env, Isolation, Places, PlacesError, Platform};
use ensemblr_core::product::Product;

/// The platform this was built for.
#[must_use]
pub const fn platform() -> Platform {
    if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

/// This process's places, checked before a client uses them.
///
/// # Errors
///
/// Invalid values, protected places, or a developer socket directory that cannot be made private.
pub fn places() -> Result<Places, PlacesError> {
    let places = resolve()?;
    if !Product::built().is_release_build() {
        check(
            &places,
            &scratch(),
            &[&places.log_file(), &places.refusal_file()],
        )?;
        prepare_developer_socket(&places.socket)?;
    }
    Ok(places)
}

/// Resolves this process's places. A daemon checks them with its startup policy.
///
/// # Errors
///
/// As [`paths::resolve_for`].
pub fn resolve() -> Result<Places, PlacesError> {
    let product = Product::built();
    paths::resolve_for(&environment(), platform(), product)
}

/// Scratch isolation for the installed places in this process's environment.
#[must_use]
pub fn scratch() -> Isolation {
    Isolation::scratch(&environment())
}

/// Gets the places environment for the build's channel.
fn environment() -> Env {
    Env::from_vars(Product::built().channel, |name| std::env::var_os(name))
}

/// Checks `places` and any `extra` files against the protected namespaces.
///
/// # Errors
///
/// [`PlacesError::Forbidden`] for a protected path or an alias to one.
pub fn check(places: &Places, isolation: &Isolation, extra: &[&Path]) -> Result<(), PlacesError> {
    check_paths(
        [
            places.root.as_path(),
            places.config_dir.as_path(),
            places.data_dir.as_path(),
            places.socket.as_path(),
        ]
        .into_iter()
        .chain(extra.iter().copied()),
        isolation,
    )
}

/// Checks the client's explicit `socket` before dialing it.
///
/// # Errors
///
/// A developer build cannot dial protected places or use an unsafe default socket directory.
pub fn check_socket(socket: &Path) -> Result<(), PlacesError> {
    if Product::built().is_release_build() {
        return Ok(());
    }
    check_paths([socket].into_iter(), &scratch())?;
    prepare_developer_socket(socket)
}

/// Makes the default developer socket's parent safe before clients or the app use it.
fn prepare_developer_socket(socket: &Path) -> Result<(), PlacesError> {
    if socket == paths::developer_socket()
        && let Some(directory) = socket.parent()
    {
        prepare_socket_directory(directory).map_err(|error| PlacesError::SocketDirectory {
            path: directory.to_owned(),
            reason: error.to_string(),
        })?;
    }
    Ok(())
}

/// Creates `directory` with mode 0700, or verifies its owner and sets that mode.
///
/// # Errors
///
/// Returns the filesystem error or refuses a symlink, non-directory or foreign owner.
pub fn prepare_socket_directory(directory: &Path) -> io::Result<()> {
    const DIRECTORY_MODE: u32 = 0o700;

    let metadata = match fs::symlink_metadata(directory) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            DirBuilder::new()
                .recursive(true)
                .mode(DIRECTORY_MODE)
                .create(directory)?;
            fs::symlink_metadata(directory)?
        }
        Err(error) => return Err(error),
    };
    if !metadata.is_dir() || metadata.uid() != rustix::process::getuid().as_raw() {
        return Err(io::Error::new(
            ErrorKind::PermissionDenied,
            "not a directory of this user's",
        ));
    }
    if metadata.mode() & 0o777 != DIRECTORY_MODE {
        fs::set_permissions(directory, Permissions::from_mode(DIRECTORY_MODE))?;
    }
    Ok(())
}

/// Rejects the first protected path in `candidates`, including symlink aliases.
fn check_paths<'a>(
    candidates: impl Iterator<Item = &'a Path> + Clone,
    isolation: &Isolation,
) -> Result<(), PlacesError> {
    let home = home()
        .filter(|home| home.is_absolute())
        .ok_or(PlacesError::Unset { variable: "HOME" })?;
    if let Some(path) = paths::forbidden_paths(candidates.clone(), &home, isolation, paths::lexical)
        .or_else(|| paths::forbidden_paths(candidates, &home, isolation, physical))
    {
        return Err(PlacesError::Forbidden { path });
    }
    Ok(())
}

/// Stops resolution of symlink loops at the Linux kernel's traversal limit.
const MAX_SYMLINKS: usize = 40;

/// Resolves `path` by component, following symlinks even when their
/// destination does not exist yet. The remaining suffix is lexical.
#[must_use]
pub fn physical(path: &Path) -> PathBuf {
    let mut path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
    'links: for _ in 0..MAX_SYMLINKS {
        let mut resolved = PathBuf::new();
        let mut components = path.components();
        while let Some(component) = components.next() {
            match component {
                Component::ParentDir => {
                    resolved.pop();
                }
                Component::CurDir => {}
                other => resolved.push(other),
            }
            if let Ok(target) = fs::read_link(&resolved) {
                resolved.pop();
                path = resolved.join(target).join(components.as_path());
                continue 'links;
            }
        }
        return resolved;
    }
    paths::lexical(&path)
}

/// This user's home, which [`paths::forbidden`] measures from.
#[must_use]
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Whether an explicit place override is present in this process's environment.
#[must_use]
pub fn overridden() -> bool {
    paths::VARIABLES
        .iter()
        .any(|name| std::env::var_os(name).is_some_and(|value| !value.is_empty()))
}
