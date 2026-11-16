//! Whose a pull request is: `gh pr view <branch>` matches by head branch
//! name alone, in any state, from forks too.

use ensemblr_core::BranchName;
use ensemblr_core::review::pr::PrState;

use super::fetch;
use super::fixture::{NUMBER, World, git};
use super::store::Repo;

fn repo() -> Repo {
    Repo {
        owner: "octocat".to_owned(),
        name: "demo".to_owned(),
        url: "https://github.com/octocat/demo".to_owned(),
        methods: Vec::new(),
    }
}

async fn view(world: &World) -> Option<ensemblr_core::review::pr::PrSnapshot> {
    let branch = BranchName::new(world.branch.clone()).unwrap();
    fetch::pr_view(&world.shared.config, &world.worktree, &repo(), &branch)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_merged_pull_request_of_an_older_branch_with_the_same_name_is_nobody_s() {
    let world = World::new().await;
    // The pull request's head is a commit this branch never had.
    let old = git(
        &world.worktree,
        &["commit-tree", "HEAD^{tree}", "-m", "old"],
    );
    let path = world.gh.join(format!("pr-{}.json", world.branch));
    let head = git(&world.worktree, &["rev-parse", "HEAD"]);
    let json = std::fs::read_to_string(&path)
        .unwrap()
        .replace(&head, &old)
        .replace(r#""state":"OPEN""#, r#""state":"MERGED""#);
    std::fs::write(path, json).unwrap();

    assert!(view(&world).await.is_none());
}

#[tokio::test]
async fn the_app_s_own_merged_pull_request_still_shows_as_merged() {
    let world = World::new().await;
    world.pull_request(NUMBER, "MERGED");

    let snapshot = view(&world).await.unwrap();

    assert!(matches!(snapshot.state, PrState::Merged { .. }));
}

#[tokio::test]
async fn a_pull_request_from_a_fork_is_nobody_s() {
    let world = World::new().await;
    let path = world.gh.join(format!("pr-{}.json", world.branch));
    let json = std::fs::read_to_string(&path)
        .unwrap()
        .replace(r#""mergedAt""#, r#""isCrossRepository":true,"mergedAt""#);
    std::fs::write(path, json).unwrap();

    assert!(view(&world).await.is_none());
}
