//! What the Create from… dialog lists: a Project's branches, read from its
//! root clone without fetching, and its open pull requests from the fake
//! `gh`; a branch only the remote has, duplicated or adopted; and a
//! Workspace's Base branch moved to another of them.

use std::fs;

use crate::support::{
    Fixture, add_project, create, git, git_dated, git_ok, git_out, new_workspace,
};
use ensemblr_core::forge::Forge;
use ensemblr_core::layers::PersonalSetting;
use ensemblr_core::{Ownership, ProjectId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    BranchInfo, Failure, GhCommand, PullRequestInfo, PullRequestState, Request, Response,
    SourceRequest,
};

/// 2099-01-01T00:00:00Z, later than any fixture commit; git takes no year
/// after 2099.
const LATER: i64 = 4_070_908_800;

async fn branches(daemon: &InProcess, project: ProjectId) -> Result<Vec<BranchInfo>, Failure> {
    match daemon.request(Request::ListBranches { project }).await? {
        Response::Branches { branches } => Ok(branches),
        other => panic!("ListBranches answered {other:?}"),
    }
}

async fn pull_requests(
    daemon: &InProcess,
    project: ProjectId,
    every_state: bool,
    search: &str,
) -> Result<Vec<PullRequestInfo>, Failure> {
    match daemon
        .request(Request::ListPullRequests {
            project,
            every_state,
            search: search.to_owned(),
        })
        .await?
    {
        Response::PullRequests { pull_requests } => Ok(pull_requests),
        other => panic!("ListPullRequests answered {other:?}"),
    }
}

/// Each branch as `(name, local, remote, default, checked_out)`.
fn shown(branches: &[BranchInfo]) -> Vec<(&str, bool, bool, bool, bool)> {
    branches
        .iter()
        .map(|branch| {
            (
                branch.name.as_str(),
                branch.local,
                branch.remote,
                branch.default,
                branch.checked_out,
            )
        })
        .collect()
}

fn unknown() -> ProjectId {
    ProjectId::from_uuid(uuid::Uuid::from_u128(1))
}

#[tokio::test]
async fn branches_list_the_one_cut_from_first_then_the_newest_without_fetching() {
    let fixture = Fixture::new();
    git_dated(
        &fixture.root,
        &format!("{LATER} +0000"),
        &["commit", "--quiet", "--allow-empty", "--message", "later"],
    );
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let listed = branches(&daemon, project.id).await.unwrap();
    daemon
        .request(Request::SetPersonalSetting {
            project: project.id,
            setting: PersonalSetting::BranchFrom(Some("feature".to_owned())),
        })
        .await
        .unwrap();
    let from_feature = branches(&daemon, project.id).await.unwrap();

    // `origin/HEAD` is left out, and so is `pr-head`, which origin got
    // after the clone: nothing fetched it. The root clone is on `work`.
    assert_eq!(
        shown(&listed),
        [
            ("main", true, true, true, false),
            ("work", true, false, false, true),
            ("feature", false, true, false, false),
        ]
    );
    assert_eq!(listed[1].updated, LATER);
    assert_eq!(
        shown(&from_feature),
        [
            ("feature", false, true, true, false),
            ("work", true, false, false, true),
            ("main", true, true, false, false),
        ]
    );
    assert_eq!(
        branches(&daemon, unknown()).await,
        Err(Failure::UnknownProject { project: unknown() })
    );
    daemon.close();
}

/// Lists and searches explicitly target the Project, order by update and deduplicate requests.
#[tokio::test]
async fn pull_requests_come_from_gh_the_most_recently_updated_first() {
    let fixture = Fixture::new();
    let json = serde_json::json!([
        {
            "number": 7, "title": "Older", "author": {"login": "octocat"},
            "headRefName": "pr-head", "baseRefName": "main",
            "url": "https://github.com/octocat/demo/pull/7", "isDraft": false,
            "isCrossRepository": false, "updatedAt": "2026-01-01T00:00:00Z",
        },
        {
            "number": 8, "title": "Newer", "author": {"login": "hubot"},
            "headRefName": "fork-head", "baseRefName": "main",
            "url": "https://github.com/octocat/demo/pull/8", "isDraft": true,
            "state": "OPEN", "isCrossRepository": true, "updatedAt": "2026-10-28T12:00:00Z",
            "headRepository": {"name": "demo"}, "headRepositoryOwner": {"login": "hubot"},
        },
    ]);
    fs::write(fixture.gh.join("prs.json"), json.to_string()).unwrap();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;

    let listed = pull_requests(&daemon, project.id, false, "").await.unwrap();
    let every = pull_requests(&daemon, project.id, true, "").await.unwrap();
    let _found = pull_requests(&daemon, project.id, true, "247")
        .await
        .unwrap();
    fs::write(fixture.gh.join("prs.fail"), "HTTP 502: Bad Gateway\n").unwrap();
    let failed = pull_requests(&daemon, project.id, false, "").await;

    assert_eq!(
        listed[0],
        PullRequestInfo {
            number: 8,
            title: "Newer".to_owned(),
            author: "hubot".to_owned(),
            head: "fork-head".to_owned(),
            base: "main".to_owned(),
            url: "https://github.com/octocat/demo/pull/8".to_owned(),
            draft: true,
            state: PullRequestState::Open,
            cross_repository: true,
            head_repository: Some("hubot/demo".to_owned()),
            updated_at: "2026-10-28T12:00:00Z".to_owned(),
            forge: Some(Forge::Github),
        }
    );
    assert_eq!(listed[1].number, 7);
    assert_eq!(listed.len(), 2);
    assert_eq!(every, listed);
    let log = fs::read_to_string(fixture.gh.join("log")).unwrap();
    let fields = "number,title,author,headRefName,baseRefName,url,isDraft,state,isCrossRepository,\
                  headRepository,headRepositoryOwner,updatedAt";
    for state in ["open", "all"] {
        assert!(
            log.lines()
                .any(|line| line == format!("pr list --state {state} --limit 200 --json {fields} --repo github.com/octocat/demo")),
            "{log}"
        );
    }
    assert!(
        log.lines().any(|line| line
            == format!(
                "pr list --state all --limit 200 --search 247 sort:updated-desc --json {fields} --repo github.com/octocat/demo"
            )),
        "{log}"
    );
    assert_eq!(
        failed,
        Err(Failure::GhFailed {
            command: GhCommand::PrList,
            status: Some(1)
        })
    );
    assert_eq!(
        pull_requests(&daemon, unknown(), false, "").await,
        Err(Failure::UnknownProject { project: unknown() })
    );
    daemon.close();
}

#[tokio::test]
async fn a_branch_only_the_remote_has_is_duplicated_or_adopted_tracking_it() {
    let fixture = Fixture::new();
    let local = ["rev-parse", "--verify", "--quiet", "refs/heads/feature"];
    assert!(!git_ok(&fixture.root, &local));
    let remote_tip = git_out(&fixture.root, &["rev-parse", "origin/feature"]);
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let feature = |duplicate| SourceRequest::Branch {
        name: "feature".to_owned(),
        duplicate,
    };

    let (duplicate, _) = create(&daemon, new_workspace(project.id, feature(true)))
        .await
        .unwrap();
    let still_remote_only = !git_ok(&fixture.root, &local);
    let (adopted, _) = create(&daemon, new_workspace(project.id, feature(false)))
        .await
        .unwrap();

    assert_eq!(duplicate.ownership, Ownership::Cut);
    assert_ne!(duplicate.branch.as_str(), "feature");
    // The new branch merges back into the one it was cut from.
    assert_eq!(
        duplicate
            .base
            .as_ref()
            .map(ensemblr_core::BaseBranch::as_str),
        Some("feature")
    );
    assert_eq!(
        git_out(&fixture.worktree(&duplicate), &["rev-parse", "HEAD"]),
        remote_tip
    );
    assert!(still_remote_only);
    assert_eq!(adopted.ownership, Ownership::Adopted);
    assert_eq!(adopted.branch.as_str(), "feature");
    let worktree = fixture.worktree(&adopted);
    assert_eq!(git_out(&worktree, &["rev-parse", "HEAD"]), remote_tip);
    assert_eq!(
        git_out(&worktree, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        "origin/feature"
    );
    daemon.close();
}

/// `SetBase` of `workspace` to `base`: the Workspace's Base branch after it,
/// or the daemon's refusal.
async fn set_base(
    daemon: &InProcess,
    workspace: ensemblr_core::WorkspaceId,
    base: &str,
) -> Result<Option<String>, Failure> {
    match daemon
        .request(Request::SetBase {
            workspace,
            base: base.to_owned(),
        })
        .await?
    {
        Response::Workspace { summary, .. } => {
            Ok(summary.base.map(|base| base.as_str().to_owned()))
        }
        other => panic!("SetBase answered {other:?}"),
    }
}

#[tokio::test]
async fn a_base_moves_to_any_branch_there_and_leaves_the_worktree_alone() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    let (created, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    let worktree = fixture.worktree(&created);
    let head = git_out(&worktree, &["rev-parse", "HEAD"]);

    let remote_only = set_base(&daemon, created.id, "feature").await;
    let local_only = set_base(&daemon, created.id, "work").await;
    let tracking = set_base(&daemon, created.id, "origin/main").await;
    let nowhere = set_base(&daemon, created.id, "nowhere").await;
    let own = set_base(&daemon, created.id, created.branch.as_str()).await;
    let listed = match daemon
        .request(Request::ListWorkspaces {
            project: Some(project.id),
            archived: false,
        })
        .await
        .unwrap()
    {
        Response::Workspaces { workspaces } => workspaces,
        other => panic!("ListWorkspaces answered {other:?}"),
    };

    assert_eq!(remote_only, Ok(Some("feature".to_owned())));
    assert_eq!(local_only, Ok(Some("work".to_owned())));
    assert_eq!(tracking, Ok(Some("origin/main".to_owned())));
    assert_eq!(
        nowhere,
        Err(Failure::BranchNotFound {
            branch: ensemblr_core::BranchName::new("nowhere").unwrap()
        })
    );
    assert_eq!(
        own,
        Err(Failure::InvalidBranchName {
            branch: created.branch.to_string()
        })
    );
    assert_eq!(
        listed[0]
            .base
            .as_ref()
            .map(ensemblr_core::BaseBranch::as_str),
        Some("origin/main")
    );
    assert_eq!(git_out(&worktree, &["rev-parse", "HEAD"]), head);
    assert_eq!(
        git_out(&worktree, &["rev-parse", "--abbrev-ref", "HEAD"]),
        created.branch.as_str()
    );
    daemon.close();
}

#[tokio::test]
async fn a_project_with_no_recorded_remote_asks_its_origin_not_ghs_default() {
    let fixture = Fixture::new();
    let daemon = fixture.open();
    let project = add_project(&daemon, &fixture.root).await;
    git(
        &fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/octocat/demo.git",
        ],
    );

    pull_requests(&daemon, project.id, false, "").await.unwrap();

    let asked = fs::read_to_string(fixture.gh.join("log")).unwrap();
    let listed: Vec<&str> = asked
        .lines()
        .filter(|call| call.starts_with("pr list"))
        .collect();
    assert!(
        !listed.is_empty()
            && listed
                .iter()
                .all(|call| call.contains("--repo github.com/octocat/demo")),
        "{asked}"
    );
    daemon.close();
}
