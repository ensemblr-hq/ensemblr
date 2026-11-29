//! This process's places, from its environment: the one place that reads
//! the variables of [`ensemblr_core::paths`], for the daemon and the
//! clients alike.

use std::ffi::OsString;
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
/// Invalid values or a developer build's use of an installed place.
pub fn places() -> Result<Places, PlacesError> {
    let places = resolve()?;
    if !Product::built().is_release_build() {
        check(
            &places,
            &scratch(),
            &[&places.log_file(), &places.refusal_file()],
        )?;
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
    paths::resolve_for(
        &environment(|name| std::env::var_os(name)),
        platform(),
        product,
    )
}

/// Scratch isolation for the installed places in this process's environment.
#[must_use]
pub fn scratch() -> Isolation {
    Isolation::scratch(&environment(|name| std::env::var_os(name)))
}

/// Reads places from `lookup`. An ephemeral Nix build directory uses the
/// stable /tmp default so separate dev shells reach one checkout's daemon.
fn environment(lookup: impl Fn(&str) -> Option<OsString>) -> Env {
    let env = Env::from_vars(Product::built().channel, &lookup);
    if env.tmpdir.is_some()
        && lookup("IN_NIX_SHELL").is_some()
        && env.tmpdir == lookup("NIX_BUILD_TOP")
    {
        return Env {
            tmpdir: None,
            ..env
        };
    }
    env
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
/// A developer build cannot dial a protected place.
pub fn check_socket(socket: &Path) -> Result<(), PlacesError> {
    if Product::built().is_release_build() {
        return Ok(());
    }
    check_paths([socket].into_iter(), &scratch())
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
            if let Ok(target) = std::fs::read_link(&resolved) {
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

#[cfg(test)]
mod tests {
    use super::environment;

    /// Nix's per-invocation directory is ignored, while a caller's TMPDIR wins.
    #[test]
    fn a_dev_shell_keeps_a_stable_socket_base() {
        for (tmpdir, expected) in [
            ("/tmp/nix-shell.new", None),
            ("/tmp/custom", Some("/tmp/custom")),
        ] {
            let env = environment(|name| match name {
                "IN_NIX_SHELL" => Some("impure".into()),
                "NIX_BUILD_TOP" => Some("/tmp/nix-shell.new".into()),
                "TMPDIR" => Some(tmpdir.into()),
                _ => None,
            });
            assert_eq!(env.tmpdir, expected.map(std::ffi::OsString::from));
        }
    }
}
