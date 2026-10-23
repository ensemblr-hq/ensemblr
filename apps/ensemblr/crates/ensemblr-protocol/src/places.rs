//! This process's places, from its environment: the one place that reads
//! the variables of [`ensemblr_core::paths`], for the daemon and the
//! clients alike.

use std::path::PathBuf;

use ensemblr_core::paths::{self, Env, Places, PlacesError, Platform};

/// The platform this was built for.
#[must_use]
pub const fn platform() -> Platform {
    if cfg!(target_os = "macos") {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

/// The places, from this process's environment.
///
/// # Errors
///
/// As [`paths::resolve`].
pub fn places() -> Result<Places, PlacesError> {
    paths::resolve(&Env::from_vars(|name| std::env::var_os(name)), platform())
}

/// This user's home, which [`paths::forbidden`] measures from.
#[must_use]
pub fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}
