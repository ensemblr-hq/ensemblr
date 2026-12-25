//! Create from…, a Project header's dialog (0.2's guide 05): the Project's
//! open pull requests, its branches and the issues it takes, each filtered
//! by what was typed, and what picking a row does. A branch or pull
//! request head a live Workspace already has offers Open and New branch,
//! as git allows a branch in one worktree at a time. Any other offers
//! Continue, which takes the branch over with its pull request, and New
//! branch, which cuts one from its tip that merges back into it; when
//! another worktree has the branch, the daemon's refusal of Continue says
//! which. The default branch only cuts, through `DefaultBranch`, which
//! fetches it first as New workspace does, and another repository's pull
//! request only cuts, at its head commit.

use ensemblr_client::{BranchInfo, PullRequestInfo, SourceRequest};
use ensemblr_core::forge::Forge;
use ensemblr_core::{ProjectId, WorkspaceId};

use crate::model::workspaces::Store;

mod issues;

#[cfg(test)]
pub(crate) use issues::Service;
pub(crate) use issues::{IssueOrganization, IssueProject, keeps, organizations, projects};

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

/// The dialog choices remembered until the app closes.
#[derive(Default)]
pub(crate) struct Preferences {
    /// The last tab the user selected.
    pub(crate) tab: Tab,
    /// The selected Linear or Kaneo organization, if narrowed.
    pub(crate) organization: Option<IssueOrganization>,
    /// The selected Linear or Kaneo project, if narrowed.
    pub(crate) project: Option<IssueProject>,
}

/// What picking a branch or a pull request does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Pick {
    /// A new Workspace on a new branch from `source` (Create).
    New {
        /// Where its branch comes from.
        source: SourceRequest,
    },
    /// No live Workspace has the branch: Continue on it with `adopt`, or
    /// start a New branch from its tip with `fresh`.
    Free {
        /// Takes the branch over, its pull request with it.
        adopt: SourceRequest,
        /// Cuts a new branch from its tip.
        fresh: SourceRequest,
    },
    /// A live Workspace has the branch: Open it, or New branch with
    /// `duplicate`.
    Held {
        /// The Workspace.
        workspace: WorkspaceId,
        /// A new branch from the held one's tip.
        duplicate: SourceRequest,
    },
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

/// What picking `branch` does when the Workspace is made in the clone
/// `project`; with `None` the clone doesn't exist yet, so no Workspace holds
/// the branch. `elsewhere` says the list is another clone's: the default it
/// names may not be the destination's, so it is cut from by name.
pub(crate) fn branch_pick(
    store: &Store,
    (project, elsewhere): (Option<ProjectId>, bool),
    branch: &BranchInfo,
) -> Pick {
    if branch.default {
        return Pick::New {
            source: if elsewhere {
                duplicate(&branch.name)
            } else {
                SourceRequest::DefaultBranch
            },
        };
    }
    held_or(store, project, &branch.name, || SourceRequest::Branch {
        name: branch.name.clone(),
        duplicate: false,
    })
}

/// What picking pull request `pull` does when the Workspace is made in the
/// clone `project`, as [`branch_pick`]. Another repository's only creates: a
/// Workspace on a branch of the same name doesn't hold its head.
pub(crate) fn pull_pick(store: &Store, project: Option<ProjectId>, pull: &PullRequestInfo) -> Pick {
    let request = || SourceRequest::PullRequest {
        number: pull.number,
        accepted: None,
    };
    if pull.cross_repository {
        return Pick::New { source: request() };
    }
    held_or(store, project, &pull.head, request)
}

/// Open and New branch when a live Workspace has `branch`; else Continue
/// with `adopt`, which takes it over, and New branch.
fn held_or(
    store: &Store,
    project: Option<ProjectId>,
    branch: &str,
    adopt: impl FnOnce() -> SourceRequest,
) -> Pick {
    match project.and_then(|project| holder(store, project, branch)) {
        Some(workspace) => Pick::Held {
            workspace,
            duplicate: duplicate(branch),
        },
        None => Pick::Free {
            adopt: adopt(),
            fresh: duplicate(branch),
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

/// How a row names `pull`: `!12` for a GitLab merge request, `#12` for
/// a GitHub pull request or when the forge isn't known.
pub(crate) fn pull_label(pull: &PullRequestInfo) -> String {
    request_label(pull.forge, pull.number)
}

/// How pull request or merge request `number` of `forge` is named, as
/// [`pull_label`] does.
pub(crate) fn request_label(forge: Option<Forge>, number: u64) -> String {
    let mark = if forge == Some(Forge::Gitlab) {
        '!'
    } else {
        '#'
    };
    format!("{mark}{number}")
}

/// Indexes into `pulls` whose title or author holds `text`, or whose
/// number it is (`12`, `#12` or `!12`), in the daemon's order.
pub(crate) fn pulls(pulls: &[PullRequestInfo], text: &str) -> Vec<usize> {
    let needle = text.trim().to_lowercase();
    let number: Option<u64> = needle.trim_start_matches(['#', '!']).parse().ok();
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
            state: ensemblr_client::PullRequestState::Open,
            cross_repository: false,
            head_repository: None,
            updated_at: "2026-10-28T00:00:00Z".to_owned(),
            forge: None,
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

    /// Continue on `name`, or a new branch from its tip.
    fn free(name: &str) -> Pick {
        Pick::Free {
            adopt: SourceRequest::Branch {
                name: name.to_owned(),
                duplicate: false,
            },
            fresh: SourceRequest::Branch {
                name: name.to_owned(),
                duplicate: true,
            },
        }
    }

    #[test]
    fn a_free_branch_offers_continue_and_new_branch_and_the_default_one_only_cuts() {
        let store = store_holding("feature/held", "feature/gone");
        let project = project_id(1);
        assert_eq!(
            branch_pick(
                &store,
                (Some(project), false),
                &branch("feature/free", false)
            ),
            free("feature/free")
        );
        assert_eq!(
            branch_pick(&store, (Some(project), false), &branch("master", true)),
            Pick::New {
                source: SourceRequest::DefaultBranch,
            }
        );
        assert_eq!(
            branch_pick(
                &store,
                (Some(project), false),
                &branch("feature/gone", false)
            ),
            free("feature/gone")
        );
    }

    #[test]
    fn a_clone_that_doesnt_exist_yet_holds_no_branch() {
        let store = store_holding("feature/held", "feature/gone");
        assert_eq!(
            branch_pick(&store, (None, false), &branch("feature/held", false)),
            free("feature/held")
        );
    }

    #[test]
    fn a_branch_a_live_workspace_has_offers_open_and_new_branch() {
        let store = store_holding("feature/held", "feature/gone");
        let held = Pick::Held {
            workspace: workspace_id(1),
            duplicate: SourceRequest::Branch {
                name: "feature/held".to_owned(),
                duplicate: true,
            },
        };
        assert_eq!(
            branch_pick(
                &store,
                (Some(project_id(1)), false),
                &branch("feature/held", false)
            ),
            held
        );
        assert_eq!(
            pull_pick(
                &store,
                Some(project_id(1)),
                &pull(7, "Held", "ann", "feature/held")
            ),
            held
        );
        assert_eq!(
            branch_pick(
                &store,
                (Some(project_id(2)), false),
                &branch("feature/held", false)
            ),
            free("feature/held")
        );
    }

    #[test]
    fn a_pull_request_offers_continue_or_new_branch_and_a_forks_only_creates() {
        let store = store_holding("patch-1", "gone");
        assert_eq!(
            pull_pick(
                &store,
                Some(project_id(1)),
                &pull(12, "Fix it", "ann", "fix-it")
            ),
            Pick::Free {
                adopt: SourceRequest::PullRequest {
                    number: 12,
                    accepted: None,
                },
                fresh: SourceRequest::Branch {
                    name: "fix-it".to_owned(),
                    duplicate: true,
                },
            }
        );
        let fork = PullRequestInfo {
            cross_repository: true,
            ..pull(13, "From a fork", "bob", "patch-1")
        };
        assert_eq!(
            pull_pick(&store, Some(project_id(1)), &fork),
            Pick::New {
                source: SourceRequest::PullRequest {
                    number: 13,
                    accepted: None,
                },
            }
        );
    }

    #[test]
    fn a_branch_another_worktree_has_still_offers_continue() {
        let store = Store::default();
        let root = BranchInfo {
            checked_out: true,
            ..branch("work", false)
        };
        assert_eq!(
            branch_pick(&store, (Some(project_id(1)), false), &root),
            free("work")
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

    #[test]
    fn a_gitlab_merge_request_is_named_by_bang_iid_and_found_by_it() {
        let mr = PullRequestInfo {
            forge: Some(ensemblr_core::forge::Forge::Gitlab),
            ..pull(12, "Redirect", "alice", "feature")
        };
        assert_eq!(super::pull_label(&mr), "!12");
        assert_eq!(
            super::pull_label(&pull(12, "Redirect", "alice", "f")),
            "#12"
        );
        assert_eq!(pulls(&[mr], "!12"), [0]);
    }
}
