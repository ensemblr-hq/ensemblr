//! What a Workspace can be created from, as the Create from… dialog lists
//! it: a Project's branches, read from its checkout without fetching, so
//! the list is instant and works offline, and its open pull requests, from
//! `gh pr list`; and the open issues the composer's `#` lists, from
//! `gh issue list`.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use ensemblr_core::{ProjectId, layers};
use ensemblr_protocol::{BranchInfo, Failure, Response};

use super::{base, create};
use crate::git::cli::{self, BranchTip};
use crate::shared::Shared;
use crate::{gh, settings};

/// `ListBranches`.
pub(crate) async fn branches(shared: &Shared, project: ProjectId) -> Result<Response, Failure> {
    let (root, _, _) = create::project_place(shared, project)?;
    let layers = settings::layer_data(shared, project, settings::read(&root).settings)?;
    let remote = layers::remote(&layers.layers());
    let default = base::default_branch(&shared.config, &root, &remote).await?;
    // What `SourceRequest::DefaultBranch` cuts from, as `create` decides it.
    let cuts_from = layers::branch_from(&layers.layers()).or(default);
    let tips = cli::branch_tips(&shared.config, &root, &remote).await?;
    Ok(Response::Branches {
        branches: listed(&tips, &remote, cuts_from.as_deref()),
    })
}

/// `ListPullRequests`.
pub(crate) async fn pull_requests(
    shared: &Shared,
    project: ProjectId,
) -> Result<Response, Failure> {
    let (root, _, repository) = create::project_place(shared, project)?;
    let mut pull_requests = gh::pr_list(&shared.config, &root, repository.as_deref()).await?;
    // GitHub gives every time in UTC as `…Z`, so the text sorts as time does.
    pull_requests.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    Ok(Response::PullRequests { pull_requests })
}

/// `ListIssues`: every open issue GitHub's search finds for `search`.
pub(crate) async fn issues(
    shared: &Shared,
    project: ProjectId,
    search: &str,
) -> Result<Response, Failure> {
    let (root, _, repository) = create::project_place(shared, project)?;
    let issues = gh::issue_list(&shared.config, &root, repository.as_deref(), search).await?;
    Ok(Response::Issues { issues })
}

/// The branch `tips` name, merged by short name, without `<remote>/HEAD`:
/// `cuts_from` first, then the newest tip first, then by name.
fn listed(tips: &[BranchTip], remote: &str, cuts_from: Option<&str>) -> Vec<BranchInfo> {
    let tracking = format!("refs/remotes/{remote}/");
    let mut by_name: BTreeMap<&str, BranchInfo> = BTreeMap::new();
    for tip in tips {
        let (short, on_remote) = match tip.name.strip_prefix("refs/heads/") {
            Some(short) => (short, false),
            None => match tip.name.strip_prefix(&tracking) {
                Some("HEAD") | None => continue,
                Some(short) => (short, true),
            },
        };
        let branch = by_name.entry(short).or_insert_with(|| BranchInfo {
            name: short.to_owned(),
            local: false,
            remote: false,
            default: cuts_from == Some(short),
            checked_out: false,
            updated: tip.updated,
        });
        branch.local |= !on_remote;
        branch.remote |= on_remote;
        branch.checked_out |= tip.checked_out;
        branch.updated = branch.updated.max(tip.updated);
    }
    let mut branches: Vec<BranchInfo> = by_name.into_values().collect();
    // Stable, so equal tips keep the map's name order.
    branches.sort_by_key(|branch| (!branch.default, Reverse(branch.updated)));
    branches
}

#[cfg(test)]
mod tests {
    use super::{BranchTip, listed};

    #[test]
    fn branches_merge_by_short_name_with_the_one_cut_from_first_then_the_newest() {
        let tips: Vec<BranchTip> = [
            ("refs/heads/main", 100),
            ("refs/heads/work", 300),
            ("refs/remotes/origin/HEAD", 100),
            ("refs/remotes/origin/main", 150),
            ("refs/remotes/origin/feature/x", 200),
            ("refs/remotes/origin/b", 200),
            ("refs/remotes/upstream/elsewhere", 900),
        ]
        .into_iter()
        .map(|(name, updated)| BranchTip {
            name: name.to_owned(),
            updated,
            checked_out: name == "refs/heads/work",
        })
        .collect();

        let branches = listed(&tips, "origin", Some("main"));

        let shown: Vec<_> = branches
            .iter()
            .map(|branch| {
                (
                    branch.name.as_str(),
                    branch.local,
                    branch.remote,
                    branch.default,
                    branch.checked_out,
                    branch.updated,
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("main", true, true, true, false, 150),
                ("work", true, false, false, true, 300),
                ("b", false, true, false, false, 200),
                ("feature/x", false, true, false, false, 200),
            ]
        );
    }
}
