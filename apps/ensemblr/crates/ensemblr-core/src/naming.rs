//! How Workspaces and their branches get their names (Ensemblr 0.2
//! ADR 0043 §7-8, ADR 0050; the guide's "Branch naming").
//!
//! A cut Workspace starts on a generated placeholder, which also names its
//! folder and never moves. Its first prompt may give it a provisional name,
//! an agent may name it once, and a user rename makes the name the user's.

use std::collections::BTreeSet;

use crate::workspace::{Workspace, WorkspaceName};

/// The longest slug, in characters, cut back to a word boundary.
pub const SLUG_MAX: usize = 40;

/// `text` as a branch slug: kebab-case, lower case, at most [`SLUG_MAX`]
/// characters cut at a word boundary, no stop words dropped. "Add a dark
/// mode toggle to the settings page" is `add-a-dark-mode-toggle-to-the-settings`.
/// `None` when nothing usable is left, and the placeholder stays.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn slug(text: &str) -> Option<String> {
    let _ = text;
    unimplemented!()
}

/// `label`, from a pull request or an issue, as a display name: allowed
/// characters kept, runs of others collapsed to one space, leading dots
/// dropped, cut back to the last whole word. `None` when nothing usable is
/// left (ADR 0043 §8).
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn display_name(label: &str) -> Option<WorkspaceName> {
    let _ = label;
    unimplemented!()
}

/// `slug` under the branch prefix, which is taken literally:
/// [`crate::layers::branch_prefix`] says what it is.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn with_prefix(prefix: &str, slug: &str) -> String {
    let _ = (prefix, slug);
    unimplemented!()
}

/// What a new name must not collide with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Taken {
    /// Every local branch, by its full name (`octocat/bach`). A slug is
    /// taken when any `/`-segment of one equals it.
    pub branches: BTreeSet<String>,
    /// Every folder under the Project's `workspaces/<project>/`, and every
    /// slug a Workspace record of the Project holds, archived ones
    /// included, since a restore puts a Workspace back where it was.
    pub slugs: BTreeSet<String>,
}

/// `slug` if nothing has it, else `slug-2`, `slug-3` and so on. Only a cut
/// consults this; adopting never does (R6).
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn allocate(slug: &str, taken: &Taken) -> String {
    let _ = (slug, taken);
    unimplemented!()
}

/// A placeholder name for a new cut Workspace, from this crate's own list
/// of composer surnames, picked by `seed` and allocated against `taken`.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn placeholder(seed: u64, taken: &Taken) -> String {
    let _ = (seed, taken);
    unimplemented!()
}

/// Whether the first prompt may name `workspace` provisionally: it still
/// carries its placeholder, has no provisional or agent name yet, and cut
/// its branch (ADR 0050). The daemon asks again under the Workspace's lock.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn may_name_provisionally(workspace: &Workspace) -> bool {
    let _ = workspace;
    unimplemented!()
}

/// Whether an agent may still name `workspace`: nobody named it yet, and
/// it cut its branch.
#[must_use]
#[expect(clippy::unimplemented, reason = "step 0 stub; Builder A implements it")]
pub fn may_name(workspace: &Workspace) -> bool {
    let _ = workspace;
    unimplemented!()
}
