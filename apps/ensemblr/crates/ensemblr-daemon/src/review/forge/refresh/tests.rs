use super::{Negative, Scope, Watched, facts, lock, repo, store};
use crate::review::forge::fixture::{World, git};
use ensemblr_core::forge::ForgeSetting;

/// A new pull request drops the old deployment, check grace and awaited head.
#[tokio::test]
async fn a_new_pull_request_number_drops_the_old_deployment() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let mut snapshot = super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    let inner = &world.shared.review.forge.inner;
    inner.with(world.workspace, |watched| {
        watched.deployment = Some("https://old.example.test".to_owned());
        watched.stored.checks_seen_at = Some(1);
        watched.awaiting = Some(super::Awaiting {
            pushed: snapshot.head,
            at: 1,
        });
    });
    let same = super::Fetched {
        snapshot: Some(snapshot.clone()),
        ..Default::default()
    };
    super::apply(&world.shared, &facts, same).await;
    assert!(
        inner
            .with(world.workspace, |watched| watched.deployment.clone())
            .is_some()
    );
    snapshot.pr.number += 1;
    snapshot.pr.url = ensemblr_core::forge::change_url(
        &ensemblr_core::forge::ForgeRepo::new(
            ensemblr_core::forge::Forge::Github,
            "github.com",
            "octocat/demo",
        ),
        snapshot.pr.number,
    );
    snapshot.checks.clear();
    inner.with(world.workspace, |watched| {
        watched.awaiting = Some(super::Awaiting {
            pushed: snapshot.head,
            at: 1,
        });
    });
    let next = super::Fetched {
        snapshot: Some(snapshot),
        ..Default::default()
    };
    super::apply(&world.shared, &facts, next).await;
    assert_eq!(
        inner.with(world.workspace, |watched| watched.deployment.clone()),
        None
    );
    assert!(inner.with(
        world.workspace,
        |watched| watched.stored.checks_seen_at.is_none() && watched.awaiting.is_none()
    ));
    inner.with(world.workspace, |watched| {
        watched.stored.checks_seen_at = Some(1);
    });
    super::apply(&world.shared, &facts, super::Fetched::default()).await;
    assert!(inner.with(
        world.workspace,
        |watched| watched.stored.checks_seen_at.is_none() && watched.awaiting.is_none()
    ));
}

/// A head race preserves the good snapshot and schedules a complete refresh without a CLI failure.
#[tokio::test]
async fn a_moved_gitlab_head_retries_without_a_github_failure() {
    let world = World::new().await;
    let snapshot = super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let inner = &world.shared.review.forge.inner;
    inner.stop();
    lock(&inner.state).queue = super::super::queue::Queue::new();
    let failure = ensemblr_protocol::Failure::Review(ensemblr_protocol::ReviewFailure::HeadMoved {
        expected: snapshot.head,
        actual: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".parse().unwrap(),
    });
    super::failed(&world.shared, &facts, &failure).await;
    super::schedule_next(&world.shared, &facts, true);
    inner.with(world.workspace, |watch| {
        assert_eq!(watch.stored.snapshot.as_ref(), Some(&snapshot));
        assert!(watch.stored.failure.is_none());
        assert_eq!(watch.failures, 0);
    });
    let due = lock(&inner.state).queue.next().unwrap();
    assert!(due > tokio::time::Instant::now() + std::time::Duration::from_secs(5));
    assert!(due <= tokio::time::Instant::now() + super::HEAD_MOVED_RETRY);
}

/// Waits until the hub counts `files` changed files in `world`'s Workspace.
async fn until_changed(world: &World, files: u32) {
    let hub = &world.shared.live.hub;
    tokio::time::timeout(std::time::Duration::from_secs(20), async {
        while hub.changes(world.workspace).map(|totals| totals.files) != Some(files) {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("never {files} changed files"));
}

/// Commits a file in `world`'s Workspace, merges its branch into `main` with a
/// merge commit, and waits until the fetched merge leaves no changes.
async fn merge_unread(world: &World) {
    std::fs::write(world.worktree.join("mine.txt"), "mine\n").unwrap();
    git(&world.worktree, &["add", "mine.txt"]);
    git(&world.worktree, &["commit", "--quiet", "--message", "mine"]);
    until_changed(world, 1).await;
    git(&world.worktree, &["push", "--quiet", "origin", "HEAD"]);
    git(&world.seed, &["fetch", "--quiet", "origin"]);
    let branch = format!("origin/{}", world.branch);
    git(
        &world.seed,
        &["merge", "--quiet", "--no-ff", "--no-edit", &branch],
    );
    git(&world.seed, &["push", "--quiet", "origin", "main"]);
    git(&world.worktree, &["fetch", "--quiet", "origin"]);
    until_changed(world, 0).await;
}

/// The base branch can hold a merge before the pull request is read; reading it
/// then brings the branch's changes back.
#[tokio::test]
async fn a_merge_fetched_before_its_pull_request_was_read_keeps_its_changes() {
    let world = World::watching().await;
    merge_unread(&world).await;

    world.pull_request(super::super::fixture::NUMBER, "MERGED");
    super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();

    until_changed(&world, 1).await;
}

/// Turning the forge off drops the pull request, and with it the changes it
/// alone could measure.
#[tokio::test]
async fn opting_out_of_the_forge_drops_a_merged_branchs_changes() {
    let world = World::watching().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    merge_unread(&world).await;
    world.pull_request(super::super::fixture::NUMBER, "MERGED");
    super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    until_changed(&world, 1).await;

    crate::projects::set_personal(
        &world.shared,
        facts.project,
        ensemblr_core::layers::PersonalSetting::Forge(Some(ForgeSetting::None)),
    )
    .unwrap();
    assert!(
        super::refresh(&world.shared, world.workspace, false)
            .await
            .is_err()
    );

    until_changed(&world, 0).await;
}

/// An opt-out hides cached metadata immediately and clears its snapshot on refresh.
#[tokio::test]
async fn opting_out_hides_and_clears_a_cached_review() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    git(
        &facts.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/octocat/demo.git",
        ],
    );
    super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    let before = super::view::checks_view(&world.shared, world.workspace).await;
    assert_eq!(before.forge, Some(ensemblr_core::forge::Forge::Github));
    assert!(before.pr.is_some());
    crate::projects::set_personal(
        &world.shared,
        facts.project,
        ensemblr_core::layers::PersonalSetting::Forge(Some(ForgeSetting::None)),
    )
    .unwrap();
    let view = super::view::checks_view(&world.shared, world.workspace).await;
    assert!(view.forge.is_none());
    assert!(view.pr.is_none());
    assert!(view.merge_policy.is_none());
    assert!(view.failure.is_none());
    assert!(
        super::refresh(&world.shared, world.workspace, false)
            .await
            .is_err()
    );
    world
        .shared
        .review
        .forge
        .inner
        .with(world.workspace, |watch| {
            assert!(watch.stored.snapshot.is_none());
            assert!(watch.stored.failure.is_none());
        });
    assert!(
        store::load(&world.shared, world.workspace)
            .snapshot
            .is_none()
    );
}

/// Switches the Workspace's remote to a fork after caching the upstream.
#[tokio::test]
async fn a_fork_remote_replaces_the_cached_and_stored_upstream() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let upstream = repo(&world.shared, &facts).await.unwrap();
    assert_eq!(upstream.slug(), "octocat/demo");
    assert_eq!(store::repo(&world.shared, facts.project), Some(upstream));

    git(
        &facts.root,
        &[
            "remote",
            "set-url",
            &facts.remote,
            "git@github.com:contributor/demo.git",
        ],
    );
    world.write(
        "repo.json",
        r#"{"nameWithOwner":"contributor/demo","url":"https://github.com/contributor/demo","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#,
    );
    world.write("log", "");

    let fork = repo(&world.shared, &facts).await.unwrap();
    assert_eq!(fork.slug(), "contributor/demo");
    assert_eq!(store::repo(&world.shared, facts.project), Some(fork));
    assert!(
        world
            .log()
            .starts_with("repo view github.com/contributor/demo --json ")
    );
}

/// Reuses the canonical repository returned for the remote's old name.
#[tokio::test]
async fn a_renamed_repository_is_fetched_once_for_its_old_remote_slug() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    git(
        &facts.root,
        &[
            "remote",
            "set-url",
            &facts.remote,
            "https://github.com/old/name.git",
        ],
    );
    world.write(
        "repo.json",
        r#"{"nameWithOwner":"new/name","url":"https://github.com/new/name","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#,
    );
    world.write("log", "");

    assert_eq!(
        repo(&world.shared, &facts).await.unwrap().slug(),
        "new/name"
    );
    assert_eq!(
        repo(&world.shared, &facts).await.unwrap().slug(),
        "new/name"
    );
    let calls = world.log();
    assert_eq!(calls.lines().count(), 1, "{calls}");
    assert!(
        calls.starts_with("repo view github.com/old/name --json "),
        "{calls}"
    );
}

/// Reuses matching repository metadata across case differences.
#[tokio::test]
async fn a_matching_cached_repository_skips_the_github_cli() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let cached = repo(&world.shared, &facts).await.unwrap();
    git(
        &facts.root,
        &[
            "remote",
            "set-url",
            &facts.remote,
            "https://github.com/OctoCat/Demo.git",
        ],
    );
    world.write("log", "");

    assert_eq!(repo(&world.shared, &facts).await.unwrap(), cached);
    assert!(world.log().is_empty(), "{}", world.log());
}

/// Preserves the checkout lookup for a remote on a host other than github.com.
#[tokio::test]
async fn a_non_github_com_remote_uses_bare_repo_view() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    git(
        &facts.root,
        &[
            "remote",
            "set-url",
            &facts.remote,
            "https://github.example.com/octocat/demo.git",
        ],
    );
    world.write("log", "");

    assert_eq!(
        repo(&world.shared, &facts).await.unwrap().slug(),
        "octocat/demo"
    );
    assert!(
        world.log().starts_with("repo view --json "),
        "{}",
        world.log()
    );
}

/// Looks up a GitHub remote even after caching a negative checkout lookup.
#[tokio::test]
async fn a_github_remote_overrides_the_cached_not_github_result() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    std::fs::remove_file(world.gh.join("repo.json")).unwrap();
    assert!(matches!(
        repo(&world.shared, &facts).await,
        Err(ensemblr_protocol::Failure::Review(
            ensemblr_protocol::ReviewFailure::NotGithub
        ))
    ));
    git(
        &facts.root,
        &[
            "remote",
            "set-url",
            &facts.remote,
            "https://github.com/octocat/demo.git",
        ],
    );
    world.write(
        "repo.json",
        r#"{"nameWithOwner":"octocat/demo","url":"https://github.com/octocat/demo","squashMergeAllowed":true,"mergeCommitAllowed":true,"rebaseMergeAllowed":false}"#,
    );
    world.write("log", "");

    assert_eq!(
        repo(&world.shared, &facts).await.unwrap().slug(),
        "octocat/demo"
    );
    assert!(
        world
            .log()
            .starts_with("repo view github.com/octocat/demo --json ")
    );
}

/// Keeps upstream PR numbers out of fork actions and links the fork's PR.
#[tokio::test]
async fn switching_repositories_relinks_the_same_number_without_editing_the_wrong_pr() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let upstream = super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    let fork_url = "https://github.com/contributor/demo";
    git(&facts.root, &["remote", "set-url", &facts.remote, fork_url]);
    let repo_json = std::fs::read_to_string(world.gh.join("repo.json")).unwrap();
    world.write(
        "repo.json",
        &repo_json.replace("octocat/demo", "contributor/demo"),
    );
    world.write("log", "");

    assert!(matches!(
        super::super::actions::mark_ready(&world.shared, world.workspace).await,
        Err(ensemblr_protocol::Failure::Review(
            ensemblr_protocol::ReviewFailure::NoPullRequest
        ))
    ));
    super::super::actions::retarget(&world.shared, world.workspace, "develop")
        .await
        .unwrap();
    assert!(
        !world
            .log()
            .lines()
            .any(|line| line.starts_with("pr ready ") || line.starts_with("pr edit "))
    );

    let pr_file = format!("pr-{}.json", world.branch);
    let pr_json = std::fs::read_to_string(world.gh.join(&pr_file)).unwrap();
    world.write(
        &pr_file,
        &pr_json.replace("octocat/demo", "contributor/demo"),
    );
    let fork = super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(fork.pr.number, upstream.pr.number);
    assert!(fork.pr.belongs_to(&ensemblr_core::forge::ForgeRepo::new(
        ensemblr_core::forge::Forge::Github,
        "github.com",
        "contributor/demo"
    )));
    assert_eq!(
        world.shared.review.records.read(world.workspace, |state| {
            state.pr.as_ref().map(|record| record.pr.url.clone())
        }),
        Some(fork.pr.url)
    );
}

/// Ignores a numeric selector that GitHub CLI resolves to another branch.
#[tokio::test]
async fn a_numeric_branch_does_not_match_an_unrelated_pull_request_number() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let repo = repo(&world.shared, &facts).await.unwrap();
    let pr_file = format!("pr-{}.json", world.branch);
    let pr_json = std::fs::read_to_string(world.gh.join(pr_file)).unwrap();
    world.write("pr-7.json", &pr_json);

    let snapshot = super::fetch::pr_view(
        &world.shared.config,
        &facts.worktree,
        &repo,
        &ensemblr_core::BranchName::new("7").unwrap(),
    )
    .await
    .unwrap();

    assert!(snapshot.is_none());
}
/// A negative lookup applies only under its own settings and raw remote address.
#[tokio::test]
async fn a_negative_lookup_applies_only_under_its_own_settings_and_remote() {
    let world = World::new().await;
    let mut facts = facts::live(&world.shared, world.workspace).unwrap();
    let mut watched = Watched {
        remote_url: Some("git@alias-one:o/r.git".to_owned()),
        negative: Some(Negative {
            setting: ForgeSetting::Auto,
            remote: Some("git@alias-one:o/r.git".to_owned()),
        }),
        ..Watched::default()
    };
    facts.layers.committed.git.forge = Some(ForgeSetting::Auto);
    assert!(super::suspended(&watched, &facts));
    watched.remote_url = Some("git@alias-two:o/r.git".to_owned());
    assert!(!super::suspended(&watched, &facts));
    watched.remote_url = Some("git@alias-one:o/r.git".to_owned());
    facts.layers.committed.git.forge = Some(ForgeSetting::Github);
    assert!(!super::suspended(&watched, &facts));
}

/// Dropping a Project's cached answer clears its Workspaces' negative state too.
#[tokio::test]
async fn forgetting_a_repository_clears_negative_state_of_its_workspaces() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    repo(&world.shared, &facts).await.unwrap();
    world
        .shared
        .review
        .forge
        .inner
        .with(world.workspace, |watched| {
            watched.scope = Some(Scope {
                project: facts.project,
                branch: facts.branch.clone(),
                forge: None,
                upstream: false,
                archived: false,
            });
            watched.negative = Some(Negative {
                setting: ForgeSetting::Auto,
                remote: None,
            });
        });
    super::forget_repo(&world.shared, facts.project);
    assert!(
        !lock(&world.shared.review.forge.inner.state)
            .repos
            .contains_key(&facts.project)
    );
    world
        .shared
        .review
        .forge
        .inner
        .with(world.workspace, |watched| {
            assert!(watched.negative.is_none());
        });
}

/// Explicit forge settings cannot revive cached metadata when the remote no longer resolves.
#[tokio::test]
async fn a_disabled_forge_cannot_reuse_a_cached_repository() {
    let world = World::new().await;
    let mut facts = facts::live(&world.shared, world.workspace).unwrap();
    repo(&world.shared, &facts).await.unwrap();
    facts.layers.committed.git.forge = Some(ForgeSetting::None);
    assert!(matches!(
        super::repo_for(&world.shared, &facts, None).await,
        Err(ensemblr_protocol::Failure::Review(
            ensemblr_protocol::ReviewFailure::NotGithub
        ))
    ));
}

/// A refresh must not swallow a tracking-ref transition the watcher has not observed yet.
#[tokio::test]
async fn refresh_preserves_the_watchers_last_tracking_ref() {
    let world = World::new().await;
    let before = super::RemoteRef::Read(None);
    world
        .shared
        .review
        .forge
        .inner
        .with(world.workspace, |watch| watch.remote_ref = before);
    super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    world
        .shared
        .review
        .forge
        .inner
        .with(world.workspace, |watch| {
            assert_eq!(watch.remote_ref, before);
        });
}
