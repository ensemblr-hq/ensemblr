//! The record of one Workspace bundle part: the git state of a Workspace
//! (its branch, a WIP commit, the refs and objects origin lacks) written so
//! another clone can take it over. Phase 19's Move builds and restores it.
//!
//! Nothing here is trusted: an oid is checked when read ([`GitOid`]), and the
//! daemon checks a bundled ref's name before any git command sees it.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::branch::{BaseBranch, BranchName};

/// Where Ensemblr's own refs live in a Project's clone. Every ref a bundle
/// carries is under it, and under the Workspace's id below that.
pub const REF_ROOT: &str = "refs/ensemblr/";

/// A git object id: 40 lowercase hex characters (SHA-1), or 64 (SHA-256).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitOid(String);

/// Text that isn't a git object id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a git object id: {0:?}")]
pub struct InvalidGitOid(pub String);

impl GitOid {
    /// Reads `text` as git prints an oid.
    ///
    /// # Errors
    ///
    /// [`InvalidGitOid`] when it isn't 40 or 64 lowercase hex characters,
    /// so it can never reach a git command as an option.
    pub fn parse(text: &str) -> Result<Self, InvalidGitOid> {
        let hex = text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if hex && matches!(text.len(), 40 | 64) {
            Ok(Self(text.to_owned()))
        } else {
            Err(InvalidGitOid(text.to_owned()))
        }
    }

    /// The oid as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for GitOid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for GitOid {
    type Err = InvalidGitOid;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl Serialize for GitOid {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for GitOid {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// The remote-tracking tip a bundle left out: what the claimer fetches
/// from origin before it applies the bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleBase {
    /// The Base branch.
    pub branch: BaseBranch,
    /// Its tip when the bundle was written.
    pub tip: GitOid,
}

/// A ref a bundle carries: a checkpoint or the archive ref, under [`REF_ROOT`] and the Workspace's id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundledRef {
    /// The full ref name, `refs/ensemblr/…`.
    pub name: String,
    /// Its tip.
    pub tip: GitOid,
}

/// One Bundle part: one upload of a Workspace bundle. Part 0 holds
/// everything origin doesn't have; part `n` only what changed since part
/// `n - 1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BundleRecord {
    /// Its number in the chain since the last part 0.
    pub part: u32,
    /// The Owned branch's tip. The claimer takes it from here, never from
    /// the bundle's ref list, which leaves out a ref origin already has.
    pub head: GitOid,
    /// The Owned branch.
    pub branch: BranchName,
    /// What the bundle left out, if it left out a base.
    pub base: Option<BundleBase>,
    /// The WIP commit: its tree is the worktree, uncommitted and untracked
    /// files included, its parent `head`.
    pub wip: GitOid,
    /// What the claimer must have before the bundle applies.
    pub prerequisites: Vec<GitOid>,
    /// The checkpoint and archive refs, as bundled.
    pub refs: Vec<BundledRef>,
    /// Always written as `[]` and never read. A daemon from before this field
    /// emptied requires the key in a Move's `state.json`, so that a rollback
    /// before Commit still reads the file.
    #[serde(skip_deserializing)]
    pub chunks: [(); 0],
    /// The bundle's length in bytes.
    pub size: u64,
}

#[cfg(test)]
mod tests;
