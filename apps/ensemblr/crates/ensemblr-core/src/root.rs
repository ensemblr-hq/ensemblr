//! The root directory (phase 15 §1.7; ADR 0106; Ensemblr 0.2 ADR 0010,
//! 0017): where new clones and Workspaces go. It is `~/Ensemblr-next` until
//! cutover, the user may change it once they confirm, and
//! `ENSEMBLR_NEXT_ROOT` or `ENSEMBLR_NEXT_DIRS` set it and lock it. It is
//! kept per Machine in the daemon's local table, never in `config.json`.
//!
//! [`verdict`] judges a folder from a [`RootListing`] the daemon reads, so
//! the rules stay pure.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::paths::{Env, Places, PlacesError, Platform};

/// A folder the daemon keeps under the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManagedDir {
    /// `repos/`, the clones.
    Repos,
    /// `workspaces/`, the worktrees.
    Workspaces,
    /// `archived-contexts/`, archived Workspaces' `.context/`.
    ArchivedContexts,
}

impl ManagedDir {
    /// Every one.
    pub const ALL: [Self; 3] = [Self::Repos, Self::Workspaces, Self::ArchivedContexts];

    /// Its folder's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Repos => "repos",
            Self::Workspaces => "workspaces",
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
    /// It holds things the daemon doesn't manage: anything but `repos/`,
    /// `workspaces/`, `archived-contexts/` and `.DS_Store`.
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
    /// The default, `~/Ensemblr-next`.
    Default,
    /// The user chose it; the local table keeps it.
    Stored,
    /// `ENSEMBLR_NEXT_ROOT` or `ENSEMBLR_NEXT_DIRS` set it, so it can't be
    /// changed from the app.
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

/// `listing`'s verdict. `home` is the user's home, which the forbidden
/// places are under.
#[must_use]
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder A writes the rules"
)]
pub fn verdict(listing: &RootListing, home: &Path) -> RootVerdict {
    let _ = (listing, home);
    unimplemented!("phase 15, Builder A")
}

/// The places, with the root the local table keeps (`stored`) unless the
/// environment sets one: [`crate::paths::resolve`] stays the one resolver
/// (ADR 0106), and this only says which root wins.
///
/// # Errors
///
/// What [`crate::paths::resolve`] refuses.
#[expect(
    clippy::unimplemented,
    reason = "phase 15 step 0: Builder A writes the precedence"
)]
pub fn places(
    env: &Env,
    platform: Platform,
    stored: Option<&Path>,
) -> Result<(Places, RootSource), PlacesError> {
    let _ = (env, platform, stored);
    unimplemented!("phase 15, Builder A")
}
