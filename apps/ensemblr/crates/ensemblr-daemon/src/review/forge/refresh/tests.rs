use super::{Watched, facts, lock, look, repo, store};
use crate::review::forge::fixture::{NUMBER, World, demo, git};
use ensemblr_core::forge::ForgeSetting;
use ensemblr_protocol::{Failure, ReviewFailure};

/// A new pull request drops the old deployment, check grace and awaited head.
#[tokio::test]
async fn a_new_pull_request_number_drops_the_old_deployment() {
    let world = World::new().await;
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
    super::apply(&world.shared, world.workspace, same).await;
    assert!(
        inner
            .with(world.workspace, |watched| watched.deployment.clone())
            .is_some()
    );
    snapshot.pr.number += 1;
    snapshot.pr.url = ensemblr_core::forge::change_url(&demo(), snapshot.pr.number);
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
    super::apply(&world.shared, world.workspace, next).await;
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
    super::apply(&world.shared, world.workspace, super::Fetched::default()).await;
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
    let (_, scope) = look(&world.shared, world.workspace).await.unwrap();
    let inner = &world.shared.review.forge.inner;
    inner.stop();
    lock(&inner.state).queue = super::super::queue::Queue::new();
    let failure = Failure::Review(ReviewFailure::HeadMoved {
        expected: snapshot.head,
        actual: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".parse().unwrap(),
    });
    super::failed(&world.shared, world.workspace, &scope, &failure).await;
    super::schedule_next(&world.shared, world.workspace);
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
    tokio::time::timeout(crate::PATIENCE, async {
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

    world.pull_request(NUMBER, "MERGED");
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
    world.pull_request(NUMBER, "MERGED");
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

/// What a repository is and allows is read once per repository its remote names,
/// from the store or by its explicit name: again for a fork, once for one the
/// forge redirects, not again for another case, and by an unknown host's own
/// lookup. An earlier answer that named nothing doesn't stand in the way.
#[tokio::test]
async fn a_repository_is_read_once_for_each_one_the_remote_names() {
    let world = World::new().await;
    let facts = facts::live(&world.shared, world.workspace).unwrap();
    let read = async |origin: &str| {
        world.set_origin(origin);
        world.write("log", "");
        let repo = repo(&world.shared, &facts).await?;
        assert_eq!(repo, super::repo(&world.shared, &facts).await?);
        assert_eq!(
            store::repo(&world.shared, facts.project),
            Some(repo.clone())
        );
        Ok::<_, Failure>((repo.forge.path, world.log()))
    };
    std::fs::remove_file(world.gh.join("repo.json")).unwrap();
    let missing = read("https://github.com/octocat/demo.git").await;
    assert_eq!(missing, Err(Failure::Review(ReviewFailure::NotGithub)));
    for (origin, answer, asked) in [
        (
            "https://github.com/octocat/demo.git",
            "octocat/demo",
            "github.com/octocat/demo ",
        ),
        ("https://github.com/OctoCat/Demo.git", "octocat/demo", ""),
        (
            "git@github.com:contributor/demo.git",
            "contributor/demo",
            "github.com/contributor/demo ",
        ),
        (
            "https://github.com/old/name.git",
            "new/name",
            "github.com/old/name ",
        ),
        ("https://github.example.com/new/name.git", "new/name", ""),
    ] {
        world.name_repository(answer);
        let (slug, log) = read(origin).await.unwrap();
        assert_eq!(slug, answer, "{origin}");
        let calls = usize::from(!asked.is_empty() || origin.contains("example"));
        assert_eq!(log.lines().count(), calls, "{log}");
        let expected = format!("repo view {asked}--json ");
        assert!(calls == 0 || log.starts_with(&expected), "{log}");
    }
}

/// Keeps upstream PR numbers out of fork actions and links the fork's PR.
#[tokio::test]
async fn switching_repositories_relinks_the_same_number_without_editing_the_wrong_pr() {
    let world = World::new().await;
    let upstream = super::refresh(&world.shared, world.workspace, false)
        .await
        .unwrap()
        .unwrap();
    let fork_url = "https://github.com/contributor/demo";
    world.set_origin(fork_url);
    world.name_repository("contributor/demo");
    world.write("log", "");

    assert!(matches!(
        super::super::actions::mark_ready(&world.shared, world.workspace).await,
        Err(Failure::Review(ReviewFailure::NoPullRequest))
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
/// A refresh that found nothing to ask stops the timer only while the remote
/// says the same, and until the Project's cached answer is dropped.
#[tokio::test]
async fn a_remote_that_names_nothing_stops_the_timer_until_something_changes() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    let inner = &shared.review.forge.inner;
    let timed = async || {
        look(shared, workspace).await.unwrap();
        inner.with(workspace, |watched: &mut Watched| {
            watched.scope.as_mut().unwrap().tip = Some(gix::ObjectId::null(gix::hash::Kind::Sha1));
        });
        super::has_tier(shared, workspace)
    };
    let nowhere = world.seed.to_str().unwrap();
    world.set_origin(nowhere);
    assert!(super::refresh(shared, workspace, false).await.is_err());
    assert!(!timed().await);
    world.set_forge(Some(ForgeSetting::Github));
    assert!(timed().await);
    world.set_forge(None);
    assert!(!timed().await);
    world.set_origin("git@github-work:octocat/demo.git");
    assert!(timed().await);
    world.set_origin(nowhere);
    let project = facts::live(shared, workspace).unwrap().project;
    super::forget_repo(shared, project);
    assert!(timed().await);
    assert!(!lock(&inner.state).repos.contains_key(&project));
}

/// A refresh must not swallow a tracking-ref transition the watcher has not observed yet.
#[tokio::test]
async fn refresh_preserves_the_watchers_last_tracking_ref() {
    let world = World::new().await;
    let before = crate::review::forge::monitor::RemoteRef::Read(None);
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
