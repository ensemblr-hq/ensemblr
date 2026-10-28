//! Create from…, a Project header's dialog (0.2's guide 05): the Project's
//! open pull requests, its branches and the issues it takes, each filtered
//! by what was typed, and what picking a row does. A branch or pull
//! request head a live Workspace already has offers Open and Duplicate
//! branch, as git allows a branch in one worktree at a time; one another
//! worktree has, the Project's own checkout say, only cuts a new branch;
//! so does the default branch, through `DefaultBranch`, which fetches it
//! first as New workspace does.

use ensemblr_client::{BranchInfo, PullRequestInfo, SourceRequest};
use ensemblr_core::{ProjectId, WorkspaceId};

use crate::model::workspaces::Store;

/// The dialog's tabs, in their order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    /// The Project's open pull requests.
    #[default]
    PullRequests,
    /// Its local and remote branches.
    Branches,
    /// The Tracker issues it takes.
    Issues,
}

impl Tab {
    /// Every tab, in order.
    pub(crate) const ALL: [Self; 3] = [Self::PullRequests, Self::Branches, Self::Issues];
}

/// What picking a branch or a pull request does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pick {
    /// A new Workspace from `source`, which takes the branch over when
    /// `adopts` (Use branch) or cuts a new one (Create).
    New {
        /// Where its branch comes from.
        source: SourceRequest,
        /// It takes an existing branch over.
        adopts: bool,
    },
    /// A live Workspace has the branch: Open it, or Duplicate branch with
    /// `duplicate`.
    Held {
        /// The Workspace.
        workspace: WorkspaceId,
        /// A new branch from the held one's tip.
        duplicate: SourceRequest,
    },
    /// Nothing: the pull request's head is in a fork, which no Workspace
    /// can take over.
    Fork,
}

/// The live Workspace of `project` on `branch`, if any.
fn holder(store: &Store, project: ProjectId, branch: &str) -> Option<WorkspaceId> {
    store
        .live()
        .find(|workspace| workspace.project == project && workspace.branch.as_str() == branch)
        .map(|workspace| workspace.id)
}

/// A new branch cut from `name`'s tip.
fn duplicate(name: &str) -> SourceRequest {
    SourceRequest::Branch {
        name: name.to_owned(),
        duplicate: true,
    }
}

/// What picking `branch` of `project` does.
pub(crate) fn branch_pick(store: &Store, project: ProjectId, branch: &BranchInfo) -> Pick {
    if branch.default {
        return Pick::New {
            source: SourceRequest::DefaultBranch,
            adopts: false,
        };
    }
    held_or(store, project, &branch.name, branch.checked_out, || {
        SourceRequest::Branch {
            name: branch.name.clone(),
            duplicate: false,
        }
    })
}

/// What picking pull request `pull` of `project` does; `branches` say
/// whether another worktree has its head.
pub(crate) fn pull_pick(
    store: &Store,
    project: ProjectId,
    pull: &PullRequestInfo,
    branches: &[BranchInfo],
) -> Pick {
    if pull.cross_repository {
        return Pick::Fork;
    }
    let checked_out = branches
        .iter()
        .any(|branch| branch.name == pull.head && branch.checked_out);
    held_or(store, project, &pull.head, checked_out, || {
        SourceRequest::PullRequest {
            number: pull.number,
        }
    })
}

/// Open and Duplicate when a live Workspace has `branch`; a new branch
/// from it when another worktree has it; else `adopt`, which takes it over.
fn held_or(
    store: &Store,
    project: ProjectId,
    branch: &str,
    checked_out: bool,
    adopt: impl FnOnce() -> SourceRequest,
) -> Pick {
    match holder(store, project, branch) {
        Some(workspace) => Pick::Held {
            workspace,
            duplicate: duplicate(branch),
        },
        None if checked_out => Pick::New {
            source: duplicate(branch),
            adopts: false,
        },
        None => Pick::New {
            source: adopt(),
            adopts: true,
        },
    }
}

/// Whether `haystack`, lowercased, holds `needle`, which is already.
fn holds(haystack: &str, needle: &str) -> bool {
    haystack.to_lowercase().contains(needle)
}

/// Indexes into `branches` whose name holds `text`, in the daemon's order.
pub(crate) fn branches(branches: &[BranchInfo], text: &str) -> Vec<usize> {
    let needle = text.trim().to_lowercase();
    branches
        .iter()
        .enumerate()
        .filter(|(_, branch)| holds(&branch.name, &needle))
        .map(|(at, _)| at)
        .collect()
}

/// Indexes into `pulls` whose title or author holds `text`, or whose
/// number it is (`12` or `#12`), in the daemon's order.
pub(crate) fn pulls(pulls: &[PullRequestInfo], text: &str) -> Vec<usize> {
    let needle = text.trim().to_lowercase();
    let number: Option<u64> = needle.trim_start_matches('#').parse().ok();
    pulls
        .iter()
        .enumerate()
        .filter(|(_, pull)| {
            Some(pull.number) == number
                || holds(&pull.title, &needle)
                || holds(&pull.author, &needle)
        })
        .map(|(at, _)| at)
        .collect()
}

#[cfg(test)]
mod tests {
    use ensemblr_client::{BranchInfo, PullRequestInfo, SourceRequest, WorkspaceSummary};
    use ensemblr_core::{BranchName, Lifecycle};

    use super::{Pick, branch_pick, branches, pull_pick, pulls};
    use crate::model::workspaces::Store;
    use crate::model::workspaces::testing::{project_id, workspace, workspace_id};

    fn branch(name: &str, default: bool) -> BranchInfo {
        BranchInfo {
            name: name.to_owned(),
            local: true,
            remote: true,
            default,
            checked_out: false,
            updated: 0,
        }
    }

    fn pull(number: u64, title: &str, author: &str, head: &str) -> PullRequestInfo {
        PullRequestInfo {
            number,
            title: title.to_owned(),
            author: author.to_owned(),
            head: head.to_owned(),
            base: "master".to_owned(),
            url: format!("https://github.com/o/r/pull/{number}"),
            draft: false,
            cross_repository: false,
            updated_at: "2026-10-28T00:00:00Z".to_owned(),
        }
    }

    /// A store whose Project 1 has a live Workspace on `held` and an
    /// archived one on `gone`.
    fn store_holding(held: &str, gone: &str) -> Store {
        let mut store = Store::default();
        for (n, branch, lifecycle) in [(1, held, Lifecycle::Live), (2, gone, Lifecycle::Archived)] {
            store.workspaces.insert(
                workspace_id(n),
                WorkspaceSummary {
                    lifecycle,
                    branch: BranchName::new(branch.to_owned()).expect("a branch name"),
                    ..workspace(n, 1, "work")
                },
            );
        }
        store
    }

    #[test]
    fn a_free_branch_is_taken_over_and_the_default_one_is_cut_from_as_new_workspace_does() {
        let store = store_holding("feature/held", "feature/gone");
        let project = project_id(1);
        assert_eq!(
            branch_pick(&store, project, &branch("feature/free", false)),
            Pick::New {
                source: SourceRequest::Branch {
                    name: "feature/free".to_owned(),
                    duplicate: false,
                },
                adopts: true,
            }
        );
        assert_eq!(
            branch_pick(&store, project, &branch("master", true)),
            Pick::New {
                source: SourceRequest::DefaultBranch,
                adopts: false,
            }
        );
        // An archived Workspace's branch is free again.
        assert!(matches!(
            branch_pick(&store, project, &branch("feature/gone", false)),
            Pick::New { adopts: true, .. }
        ));
    }

    #[test]
    fn a_branch_a_live_workspace_has_offers_open_and_duplicate() {
        let store = store_holding("feature/held", "feature/gone");
        let held = Pick::Held {
            workspace: workspace_id(1),
            duplicate: SourceRequest::Branch {
                name: "feature/held".to_owned(),
                duplicate: true,
            },
        };
        assert_eq!(
            branch_pick(&store, project_id(1), &branch("feature/held", false)),
            held
        );
        assert_eq!(
            pull_pick(
                &store,
                project_id(1),
                &pull(7, "Held", "ann", "feature/held"),
                &[]
            ),
            held
        );
        // Another Project's Workspace holds nothing here.
        assert!(matches!(
            branch_pick(&store, project_id(2), &branch("feature/held", false)),
            Pick::New { adopts: true, .. }
        ));
    }

    #[test]
    fn a_pull_request_is_taken_over_unless_its_head_is_in_a_fork() {
        let store = Store::default();
        assert_eq!(
            pull_pick(
                &store,
                project_id(1),
                &pull(12, "Fix it", "ann", "fix-it"),
                &[]
            ),
            Pick::New {
                source: SourceRequest::PullRequest { number: 12 },
                adopts: true,
            }
        );
        let fork = PullRequestInfo {
            cross_repository: true,
            ..pull(13, "From a fork", "bob", "patch-1")
        };
        assert_eq!(pull_pick(&store, project_id(1), &fork, &[]), Pick::Fork);
    }

    #[test]
    fn a_branch_another_worktree_has_only_cuts_a_new_branch() {
        let store = Store::default();
        let root = BranchInfo {
            checked_out: true,
            ..branch("work", false)
        };
        let cut = Pick::New {
            source: SourceRequest::Branch {
                name: "work".to_owned(),
                duplicate: true,
            },
            adopts: false,
        };
        assert_eq!(branch_pick(&store, project_id(1), &root), cut);
        assert_eq!(
            pull_pick(
                &store,
                project_id(1),
                &pull(5, "Work", "ann", "work"),
                &[root]
            ),
            cut
        );
    }

    #[test]
    fn rows_are_found_by_what_was_typed_whatever_the_case() {
        let listed = [
            branch("master", true),
            branch("feature/Login", false),
            branch("fix/logout", false),
        ];
        assert_eq!(branches(&listed, ""), [0, 1, 2]);
        assert_eq!(branches(&listed, " login "), [1]);
        assert_eq!(branches(&listed, "LOG"), [1, 2]);
        assert_eq!(branches(&listed, "nothing"), Vec::<usize>::new());
        // A pull request by its title, its number with or without `#`, or
        // its author.
        let listed = [
            pull(12, "Fix the login redirect", "ann", "a"),
            pull(120, "Docs", "bob", "b"),
        ];
        assert_eq!(pulls(&listed, ""), [0, 1]);
        assert_eq!(pulls(&listed, "#12"), [0]);
        assert_eq!(pulls(&listed, "120"), [1]);
        assert_eq!(pulls(&listed, "redirect"), [0]);
        assert_eq!(pulls(&listed, "BOB"), [1]);
    }
}
