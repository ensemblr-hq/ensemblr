//! Branches: the one a Workspace owns, the one it merges into, and the
//! rules of Ensemblr 0.2 ADR 0043 that govern them.
//!
//! - R1: the Base branch is the merge target only; the fork point is never
//!   stored.
//! - R2: a branch another worktree holds is refused before git runs, and
//!   the holder is named ([`holder`]).
//! - R3: a Workspace never deletes or renames a branch it didn't cut
//!   ([`may_delete_branch`], [`rename_branch`]).
//! - R4: base resolution skips the adopted branch, comparing bare names
//!   ([`resolve_base`]).
//! - R5: the default branch always cuts, any other branch or pull request
//!   adopts, an issue cuts ([`plan_for`]).
//! - R6: name allocation asks git only when cutting
//!   ([`crate::naming::allocate`]).

use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::id::WorkspaceId;
use crate::workspace::{Ownership, Source, Workspace};

/// A name git takes as a branch, by the rules of
/// `git check-ref-format --branch`. Git has the last word when it runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct BranchName(String);

/// A string git wouldn't take as a branch name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("not a valid branch name")]
pub struct InvalidBranchName;

impl BranchName {
    /// `name`, if git would take it as a branch.
    ///
    /// # Errors
    ///
    /// [`InvalidBranchName`] when it wouldn't.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidBranchName> {
        let name = name.into();
        if is_branch_name(&name) {
            Ok(Self(name))
        } else {
            Err(InvalidBranchName)
        }
    }

    /// The name, as git spells it under `refs/heads/`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Whether git takes `name` as a branch name.
fn is_branch_name(name: &str) -> bool {
    let forbidden = |c: char| c.is_ascii_control() || " ~^:?*[\\".contains(c);
    !name.is_empty()
        && name != "@"
        && !name.starts_with(['-', '/'])
        && !name.ends_with(['/', '.'])
        && !name.contains("..")
        && !name.contains("//")
        && !name.contains("@{")
        && !name.chars().any(forbidden)
        && name
            .split('/')
            .all(|part| !part.starts_with('.') && !part.as_bytes().ends_with(b".lock"))
}

impl TryFrom<String> for BranchName {
    type Error = InvalidBranchName;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<BranchName> for String {
    fn from(name: BranchName) -> Self {
        name.0
    }
}

impl fmt::Display for BranchName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The branch a Workspace merges into, as it was given: `main`, or
/// `origin/main`. It means the merge target and nothing else (R1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct BaseBranch(String);

impl BaseBranch {
    /// `name`, if git would take it as a branch.
    ///
    /// # Errors
    ///
    /// [`InvalidBranchName`] when it wouldn't.
    pub fn new(name: impl Into<String>) -> Result<Self, InvalidBranchName> {
        let name = name.into();
        if is_branch_name(&name) {
            Ok(Self(name))
        } else {
            Err(InvalidBranchName)
        }
    }

    /// The name as it was given.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name without `<remote>/`: `develop` for `origin/develop`.
    #[must_use]
    pub fn bare(&self, remote: &str) -> &str {
        bare(&self.0, remote)
    }
}

impl TryFrom<String> for BaseBranch {
    type Error = InvalidBranchName;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::new(name)
    }
}

impl From<BaseBranch> for String {
    fn from(name: BaseBranch) -> Self {
        name.0
    }
}

impl fmt::Display for BaseBranch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// `name` without `<remote>/`, so `develop` and `origin/develop` compare
/// as the same branch (R4).
#[must_use]
pub fn bare<'a>(name: &'a str, remote: &str) -> &'a str {
    name.strip_prefix(remote)
        .and_then(|rest| rest.strip_prefix('/'))
        .unwrap_or(name)
}

/// Whether a new Workspace adopts a branch or cuts one (R5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchPlan {
    /// Check out this existing branch.
    Adopt {
        /// The branch.
        branch: BranchName,
    },
    /// Cut a new branch. Its name is allocated later
    /// ([`crate::naming::allocate`]).
    Cut {
        /// The branch to fork from, when the source names one (a
        /// duplicated branch). `None` forks from the Project's
        /// `branch_from` or its default branch.
        fork_from: Option<String>,
    },
}

/// What creating a Workspace from `source` does, given the Project's
/// default branch (R5).
#[must_use]
pub fn plan_for(source: &Source, default_branch: Option<&str>) -> BranchPlan {
    match source {
        Source::DefaultBranch | Source::Issue { .. } => BranchPlan::Cut { fork_from: None },
        Source::Branch { name, duplicate }
            if *duplicate || default_branch == Some(name.as_str()) =>
        {
            BranchPlan::Cut {
                fork_from: Some(name.as_str().to_owned()),
            }
        }
        Source::Branch { name, .. } => BranchPlan::Adopt {
            branch: name.clone(),
        },
        Source::PullRequest { from: Some(_), .. } => BranchPlan::Cut { fork_from: None },
        Source::PullRequest { head, .. } => BranchPlan::Adopt {
            branch: head.clone(),
        },
    }
}

/// What git knows about the branch a plan adopts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchFacts {
    /// Whether `refs/heads/<branch>` exists.
    pub local: bool,
    /// `<remote>/<branch>`, when that remote-tracking ref exists.
    pub remote_ref: Option<String>,
}

/// How `git worktree add` places the Owned branch (ADR 0043 §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placement {
    /// Create the branch at `fork_ref`, with `--no-track`.
    Create {
        /// The commit-ish it starts at.
        fork_ref: String,
    },
    /// Check out the existing local branch.
    Checkout,
    /// Create the local branch from `remote_ref`, tracking it.
    Track {
        /// The remote-tracking ref.
        remote_ref: String,
    },
}

/// How to place a plan's branch: a cut creates it at `fork_ref`, an adopted
/// branch is checked out if it exists locally, tracked if only the remote
/// has it, and refused otherwise.
///
/// # Errors
///
/// [`Refusal::BranchNotFound`] when an adopted branch exists nowhere.
pub fn placement(
    plan: &BranchPlan,
    facts: &BranchFacts,
    fork_ref: &str,
) -> Result<Placement, Refusal> {
    match (plan, facts) {
        (BranchPlan::Cut { .. }, _) => Ok(Placement::Create {
            fork_ref: fork_ref.to_owned(),
        }),
        (BranchPlan::Adopt { .. }, BranchFacts { local: true, .. }) => Ok(Placement::Checkout),
        (
            BranchPlan::Adopt { .. },
            BranchFacts {
                remote_ref: Some(remote_ref),
                ..
            },
        ) => Ok(Placement::Track {
            remote_ref: remote_ref.clone(),
        }),
        (BranchPlan::Adopt { branch }, _) => Err(Refusal::BranchNotFound {
            branch: branch.clone(),
        }),
    }
}

/// One entry of `git worktree list --porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    /// The worktree's path, canonicalised by the caller.
    pub path: PathBuf,
    /// The branch it has checked out, without `refs/heads/`, if any.
    pub branch: Option<String>,
}

/// Who holds a branch that another worktree has checked out (R2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Holder {
    /// One of Ensemblr's Workspaces.
    Workspace {
        /// Which.
        workspace: WorkspaceId,
    },
    /// The Project's own checkout.
    ProjectRoot,
    /// A worktree Ensemblr didn't create.
    Elsewhere {
        /// Where it is.
        path: PathBuf,
    },
}

/// Who holds `branch`, if any worktree has it checked out. `ours` says
/// which Workspace a worktree path belongs to; `root` is the Project's
/// checkout. Every path is canonicalised by the caller (R2).
#[must_use]
pub fn holder(
    branch: &BranchName,
    worktrees: &[WorktreeEntry],
    ours: &dyn Fn(&Path) -> Option<WorkspaceId>,
    root: &Path,
) -> Option<Holder> {
    let entry = worktrees
        .iter()
        .find(|entry| entry.branch.as_deref() == Some(branch.as_str()))?;
    Some(if entry.path == root {
        Holder::ProjectRoot
    } else if let Some(workspace) = ours(&entry.path) {
        Holder::Workspace { workspace }
    } else {
        Holder::Elsewhere {
            path: entry.path.clone(),
        }
    })
}

/// The first of `candidates` that is a branch name and isn't the adopted
/// branch, compared bare, so `origin/develop` is skipped when `develop` was
/// adopted (R4).
#[must_use]
pub fn resolve_base<'a>(
    candidates: impl IntoIterator<Item = &'a str>,
    adopted: Option<&BranchName>,
    remote: &str,
) -> Option<BaseBranch> {
    let adopted = adopted.map(|branch| bare(branch.as_str(), remote));
    candidates
        .into_iter()
        .filter(|candidate| Some(bare(candidate, remote)) != adopted)
        .find_map(|candidate| BaseBranch::new(candidate).ok())
}

/// Whether a Workspace may delete its Owned branch: only one it cut (R3).
#[must_use]
pub const fn may_delete_branch(ownership: Ownership) -> bool {
    matches!(ownership, Ownership::Cut)
}

/// A new name asked for a Workspace's branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchRename {
    /// The user named this branch.
    Explicit(BranchName),
    /// Derived from a new Workspace name or a prompt.
    Derived(BranchName),
}

/// What renaming `workspace`'s branch does (ADR 0043 §6): a cut branch is
/// renamed to the new name (`Some`); for an adopted branch a derived name
/// is dropped (`None`) and an explicit one refused. Asking for the name it
/// already has is `None` either way.
///
/// # Errors
///
/// [`Refusal::BranchPinned`] for an explicit rename of an adopted branch.
pub fn rename_branch(
    workspace: &Workspace,
    rename: BranchRename,
) -> Result<Option<BranchName>, Refusal> {
    let (BranchRename::Explicit(name) | BranchRename::Derived(name)) = &rename;
    if *name == workspace.branch {
        return Ok(None);
    }
    match (workspace.ownership, rename) {
        (Ownership::Cut, BranchRename::Explicit(name) | BranchRename::Derived(name)) => {
            Ok(Some(name))
        }
        (Ownership::Adopted, BranchRename::Derived(_)) => Ok(None),
        (Ownership::Adopted, BranchRename::Explicit(_)) => Err(Refusal::BranchPinned {
            branch: workspace.branch.clone(),
        }),
    }
}

/// Why a branch rule refused. The daemon sends each as its own code
/// (ADR 0115); the text is the English fallback for logs.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// Another worktree has the branch checked out (R2).
    #[error("{branch} is checked out in another worktree")]
    BranchCheckedOut {
        /// The branch.
        branch: BranchName,
        /// Who has it.
        holder: Holder,
    },
    /// The branch exists neither locally nor on the remote.
    #[error("there is no branch {branch}")]
    BranchNotFound {
        /// The branch.
        branch: BranchName,
    },
    /// The Workspace adopted the branch, so it can't rename it (R3).
    #[error("{branch} was adopted, so it can't be renamed")]
    BranchPinned {
        /// The branch.
        branch: BranchName,
    },
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{
        BranchFacts, BranchPlan, BranchRename, Holder, Placement, Refusal, WorktreeEntry, bare,
        holder, may_delete_branch, placement, plan_for, rename_branch, resolve_base,
    };
    use crate::events::WorkspaceEvent;
    use crate::review::CommitId;
    use crate::{
        BaseBranch, BoardColumn, BranchName, ForkHead, Lifecycle, NameState, Ownership, Source,
        Tracker, Workspace, WorkspaceId, WorkspaceName,
    };

    fn branch(name: &str) -> BranchName {
        BranchName::new(name).unwrap()
    }

    fn workspace(ownership: Ownership) -> Workspace {
        Workspace {
            id: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap(),
            project: "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6e".parse().unwrap(),
            name: WorkspaceName::new("feature").unwrap(),
            naming: NameState::default(),
            branch: branch("feature"),
            ownership,
            base: Some(BaseBranch::new("main").unwrap()),
            source: Source::DefaultBranch,
            column: BoardColumn::InProgress,
            rank: String::new(),
            pinned: false,
            locked: false,
            lifecycle: Lifecycle::Live,
            sessions: std::collections::BTreeMap::new(),
            permission_mode: None,
            moved_to: None,
            children: std::collections::BTreeMap::new(),
        }
    }

    #[test]
    fn branch_names_follow_git() {
        for good in ["main", "octocat/bach", "fix-1.2", "a@b"] {
            assert!(BranchName::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "@",
            "-x",
            "/x",
            "x/",
            "x.",
            "a..b",
            "a//b",
            "a@{b",
            "a b",
            "a~b",
            "a^b",
            "a:b",
            "a?b",
            "a*b",
            "a[b",
            "a\\b",
            ".x",
            "x/.y",
            "x.lock",
            "x/y.lock/z",
        ] {
            assert!(BranchName::new(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn bare_strips_the_remote_only() {
        assert_eq!(bare("origin/develop", "origin"), "develop");
        assert_eq!(bare("develop", "origin"), "develop");
        assert_eq!(bare("originals/x", "origin"), "originals/x");
        assert_eq!(
            BaseBranch::new("upstream/main").unwrap().bare("upstream"),
            "main"
        );
    }

    // R1: the Base branch is the merge target only; nothing stores a fork point.
    #[test]
    fn r1_a_created_event_holds_no_fork_point() {
        let event = WorkspaceEvent::Created {
            project: workspace(Ownership::Cut).project,
            name: WorkspaceName::new("bach").unwrap(),
            naming: NameState::default(),
            branch: branch("bach"),
            ownership: Ownership::Cut,
            base: Some(BaseBranch::new("main").unwrap()),
            source: Source::Branch {
                name: branch("feature"),
                duplicate: true,
            },
            column: BoardColumn::InProgress,
        };

        let json = serde_json::to_value(event).unwrap();
        let mut keys: Vec<&str> = json
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        keys.sort_unstable();

        assert_eq!(
            keys,
            [
                "base",
                "branch",
                "column",
                "name",
                "naming",
                "ownership",
                "project",
                "source",
                "type"
            ]
        );
    }

    // R2
    #[test]
    fn r2_the_holder_of_a_checked_out_branch_is_named() {
        let root = PathBuf::from("/r/repos/p");
        let ours_path = PathBuf::from("/r/workspaces/p/bach");
        let id: WorkspaceId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d6f".parse().unwrap();
        let worktrees = [
            WorktreeEntry {
                path: root.clone(),
                branch: Some("main".to_owned()),
            },
            WorktreeEntry {
                path: ours_path.clone(),
                branch: Some("octocat/bach".to_owned()),
            },
            WorktreeEntry {
                path: "/elsewhere".into(),
                branch: Some("feature".to_owned()),
            },
            WorktreeEntry {
                path: "/detached".into(),
                branch: None,
            },
        ];
        let ours = |path: &Path| (path == ours_path).then_some(id);
        let held = |name| holder(&branch(name), &worktrees, &ours, &root);

        assert_eq!(held("main"), Some(Holder::ProjectRoot));
        assert_eq!(
            held("octocat/bach"),
            Some(Holder::Workspace { workspace: id })
        );
        assert_eq!(
            held("feature"),
            Some(Holder::Elsewhere {
                path: "/elsewhere".into()
            })
        );
        assert_eq!(held("free"), None);
    }

    // R3
    #[test]
    fn r3_only_a_cut_branch_may_be_deleted_or_renamed() {
        assert!(may_delete_branch(Ownership::Cut));
        assert!(!may_delete_branch(Ownership::Adopted));
        assert!(matches!(
            rename_branch(
                &workspace(Ownership::Adopted),
                BranchRename::Explicit(branch("other"))
            ),
            Err(Refusal::BranchPinned { .. })
        ));
    }

    // R4
    #[test]
    fn r4_base_resolution_skips_the_adopted_branch_by_its_bare_name() {
        let adopted = branch("develop");

        assert_eq!(
            resolve_base(
                ["origin/develop", "develop", "main"],
                Some(&adopted),
                "origin"
            ),
            Some(BaseBranch::new("main").unwrap())
        );
        assert_eq!(
            resolve_base(["develop"], None, "origin"),
            Some(BaseBranch::new("develop").unwrap())
        );
        assert_eq!(resolve_base(["develop"], Some(&adopted), "origin"), None);
    }

    #[test]
    fn base_resolution_skips_a_candidate_that_isnt_a_branch_name() {
        assert_eq!(
            resolve_base(["", "a b", "origin/main"], None, "origin"),
            Some(BaseBranch::new("origin/main").unwrap())
        );
    }

    // R5
    #[test]
    fn r5_the_default_branch_cuts_another_branch_adopts_an_issue_cuts() {
        let main = Some("main");
        let from = |name: &str, duplicate| Source::Branch {
            name: branch(name),
            duplicate,
        };

        assert_eq!(
            plan_for(&Source::DefaultBranch, main),
            BranchPlan::Cut { fork_from: None }
        );
        assert_eq!(
            plan_for(&from("main", false), main),
            BranchPlan::Cut {
                fork_from: Some("main".to_owned())
            }
        );
        assert_eq!(
            plan_for(&from("feature", false), main),
            BranchPlan::Adopt {
                branch: branch("feature")
            }
        );
        assert_eq!(
            plan_for(&from("feature", true), main),
            BranchPlan::Cut {
                fork_from: Some("feature".to_owned())
            }
        );
        assert_eq!(
            plan_for(
                &Source::PullRequest {
                    number: 7,
                    url: "https://github.com/o/r/pull/7".to_owned(),
                    title: "Fix".to_owned(),
                    head: branch("pr-head"),
                    from: None,
                },
                main
            ),
            BranchPlan::Adopt {
                branch: branch("pr-head")
            }
        );
        assert_eq!(
            plan_for(
                &Source::PullRequest {
                    number: 4,
                    url: "https://github.com/o/r/pull/4".to_owned(),
                    title: "Sync".to_owned(),
                    head: branch("main"),
                    from: Some(ForkHead {
                        repository: Some("parent/r".to_owned()),
                        commit: CommitId::from_bytes([1; 20]),
                    }),
                },
                main
            ),
            BranchPlan::Cut { fork_from: None }
        );
        assert_eq!(
            plan_for(
                &Source::Issue {
                    title: "Crash".to_owned(),
                    url: "https://github.com/o/r/issues/3".to_owned(),
                    tracker: Tracker::Github {
                        number: 3,
                        id: None,
                    },
                },
                main
            ),
            BranchPlan::Cut { fork_from: None }
        );
    }

    #[test]
    fn without_a_known_default_branch_a_named_branch_adopts() {
        assert_eq!(
            plan_for(
                &Source::Branch {
                    name: branch("main"),
                    duplicate: false
                },
                None
            ),
            BranchPlan::Adopt {
                branch: branch("main")
            }
        );
    }

    // W4
    #[test]
    fn w4_placement_creates_then_checks_out_then_tracks_then_refuses() {
        let cut = BranchPlan::Cut { fork_from: None };
        let adopt = BranchPlan::Adopt {
            branch: branch("feature"),
        };
        let remote = BranchFacts {
            local: false,
            remote_ref: Some("origin/feature".to_owned()),
        };
        let both = BranchFacts {
            local: true,
            ..remote.clone()
        };

        assert_eq!(
            placement(&cut, &both, "origin/main"),
            Ok(Placement::Create {
                fork_ref: "origin/main".to_owned()
            })
        );
        assert_eq!(placement(&adopt, &both, "x"), Ok(Placement::Checkout));
        assert_eq!(
            placement(&adopt, &remote, "x"),
            Ok(Placement::Track {
                remote_ref: "origin/feature".to_owned()
            })
        );
        assert_eq!(
            placement(&adopt, &BranchFacts::default(), "x"),
            Err(Refusal::BranchNotFound {
                branch: branch("feature")
            })
        );
    }

    // N6
    #[test]
    fn n6_a_cut_branch_is_renamed_whichever_way_it_is_asked() {
        let cut = workspace(Ownership::Cut);

        assert_eq!(
            rename_branch(&cut, BranchRename::Explicit(branch("new"))),
            Ok(Some(branch("new")))
        );
        assert_eq!(
            rename_branch(&cut, BranchRename::Derived(branch("new"))),
            Ok(Some(branch("new")))
        );
    }

    #[test]
    fn n6_an_adopted_branch_drops_a_derived_name_and_refuses_an_explicit_one() {
        let adopted = workspace(Ownership::Adopted);

        assert_eq!(
            rename_branch(&adopted, BranchRename::Derived(branch("new"))),
            Ok(None)
        );
        assert_eq!(
            rename_branch(&adopted, BranchRename::Explicit(branch("new"))),
            Err(Refusal::BranchPinned {
                branch: branch("feature")
            })
        );
    }

    #[test]
    fn renaming_to_the_same_name_does_nothing() {
        for ownership in [Ownership::Cut, Ownership::Adopted] {
            assert_eq!(
                rename_branch(
                    &workspace(ownership),
                    BranchRename::Explicit(branch("feature"))
                ),
                Ok(None)
            );
        }
    }

    #[test]
    fn a_holder_is_written_tagged_by_kind() {
        assert_eq!(
            serde_json::to_value(Holder::ProjectRoot).unwrap(),
            serde_json::json!({ "kind": "project_root" })
        );
    }
}
