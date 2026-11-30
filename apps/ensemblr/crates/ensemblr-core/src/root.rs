//! The root directory (phase 15 §1.7; ADR 0106; Ensemblr 0.2 ADR 0010,
//! 0017): where new clones and Workspaces go. It is `~/Ensemblr`, the user may
//! change it once they confirm, and `ENSEMBLR_ROOT` or `ENSEMBLR_DIRS` set it
//! and lock it. It is
//! kept per Machine in the daemon's local table, never in `config.json`.
//!
//! [`verdict`] judges a folder from a [`RootListing`] the daemon reads, so
//! the rules stay pure.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::{Env, Isolation, Places, PlacesError, Platform};
use crate::product::Channel;

/// A folder the daemon keeps under the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManagedDir {
    /// `repos/`, the clones.
    Repos,
    /// `workspaces/`, the worktrees.
    Workspaces,
    /// `worktrees/`, the Child worktrees (ADR 0205).
    Worktrees,
    /// `archived-contexts/`, archived Workspaces' `.context/`.
    ArchivedContexts,
}

impl ManagedDir {
    /// Every one.
    pub const ALL: [Self; 4] = [
        Self::Repos,
        Self::Workspaces,
        Self::Worktrees,
        Self::ArchivedContexts,
    ];

    /// Its folder's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Repos => "repos",
            Self::Workspaces => "workspaces",
            Self::Worktrees => "worktrees",
            Self::ArchivedContexts => "archived-contexts",
        }
    }
}

/// What the daemon found at a folder offered as the root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootListing {
    /// The folder, as the user gave it.
    pub path: PathBuf,
    /// Something is there.
    pub exists: bool,
    /// It is a directory.
    pub is_dir: bool,
    /// The daemon can create files in it, or create it.
    pub writable: bool,
    /// The names at its top level.
    pub entries: Vec<String>,
    /// The managed folders that already hold something.
    pub nonempty: Vec<ManagedDir>,
}

/// Why a folder can't be the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "problem", rename_all = "snake_case")]
pub enum RootProblem {
    /// The path isn't absolute.
    Relative,
    /// Something other than a directory is there.
    NotADirectory,
    /// The daemon can't write there.
    NotWritable,
    /// It holds things the daemon doesn't manage: anything but a
    /// [`ManagedDir`], `.DS_Store` and legacy `concierge/`.
    UnmanagedContent {
        /// How many.
        entries: u32,
    },
    /// It is, or is under, `~/Ensemblr`, `~/.config/ensemblr` or
    /// Concierge's state (ADR 0106), until cutover.
    Forbidden,
}

/// Whether a folder can be the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "verdict", rename_all = "snake_case")]
pub enum RootVerdict {
    /// It can.
    Usable,
    /// It can, but these managed folders already hold something: a root
    /// shared or used before.
    Shared {
        /// Which.
        dirs: Vec<ManagedDir>,
    },
    /// It can't.
    Refused {
        /// Why.
        problem: RootProblem,
    },
}

/// Where the root in use came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RootSource {
    /// The default, `~/Ensemblr`.
    Default,
    /// The user chose it; the local table keeps it.
    Stored,
    /// `ENSEMBLR_ROOT` or `ENSEMBLR_DIRS` set it, so it can't be changed from
    /// the app.
    Environment,
}

/// The root in use and where it came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RootInfo {
    /// The root.
    pub path: PathBuf,
    /// Where it came from.
    pub source: RootSource,
}

/// What may sit at a root's top level besides the managed folders.
const ALSO_ALLOWED: &[&str] = &[".DS_Store", "concierge"];

/// `listing`'s verdict. `home` is the user's home, which the forbidden
/// places are under, and `isolation` says which of them this run keeps off. The first problem wins, in this order: a relative
/// path, a forbidden place, something that isn't a folder, a folder the
/// daemon can't write, content it doesn't manage.
#[must_use]
pub fn verdict(listing: &RootListing, home: &Path, isolation: &Isolation) -> RootVerdict {
    let refused = |problem| RootVerdict::Refused { problem };
    if !listing.path.is_absolute() {
        return refused(RootProblem::Relative);
    }
    if is_forbidden(&listing.path, home, isolation) {
        return refused(RootProblem::Forbidden);
    }
    if listing.exists && !listing.is_dir {
        return refused(RootProblem::NotADirectory);
    }
    if !listing.writable {
        return refused(RootProblem::NotWritable);
    }
    let unmanaged = listing
        .entries
        .iter()
        .filter(|name| {
            !ALSO_ALLOWED.contains(&name.as_str())
                && !ManagedDir::ALL
                    .iter()
                    .any(|dir| dir.name() == name.as_str())
        })
        .count();
    if unmanaged > 0 {
        return refused(RootProblem::UnmanagedContent {
            entries: u32::try_from(unmanaged).unwrap_or(u32::MAX),
        });
    }
    if listing.nonempty.is_empty() {
        RootVerdict::Usable
    } else {
        let mut dirs = listing.nonempty.clone();
        dirs.sort_unstable();
        dirs.dedup();
        RootVerdict::Shared { dirs }
    }
}

/// Whether `path` is, or is under, a place `isolation` keeps this run off:
/// [`crate::paths::forbidden`] is the one list of them.
fn is_forbidden(path: &Path, home: &Path, isolation: &Isolation) -> bool {
    let only = Places {
        root: path.to_owned(),
        config_dir: path.to_owned(),
        data_dir: path.to_owned(),
        socket: path.to_owned(),
    };
    crate::paths::forbidden(&only, home, isolation).is_some()
}

/// The places, with the root the local table keeps (`stored`) unless the
/// environment sets one: [`crate::paths::resolve`] stays the one resolver
/// (ADR 0106), and this only says which root wins.
///
/// # Errors
///
/// What [`crate::paths::resolve`] refuses.
pub fn places(
    env: &Env,
    platform: Platform,
    channel: Channel,
    stored: Option<&Path>,
) -> Result<(Places, RootSource), PlacesError> {
    let set =
        |value: &Option<std::ffi::OsString>| value.as_ref().is_some_and(|value| !value.is_empty());
    if set(&env.root) || set(&env.dirs) {
        return Ok((
            crate::paths::resolve(env, platform, channel)?,
            RootSource::Environment,
        ));
    }
    let Some(stored) = stored else {
        return Ok((
            crate::paths::resolve(env, platform, channel)?,
            RootSource::Default,
        ));
    };
    let with_root = Env {
        root: Some(stored.as_os_str().to_owned()),
        ..env.clone()
    };
    Ok((
        crate::paths::resolve(&with_root, platform, channel)?,
        RootSource::Stored,
    ))
}

#[cfg(test)]
mod tests;
