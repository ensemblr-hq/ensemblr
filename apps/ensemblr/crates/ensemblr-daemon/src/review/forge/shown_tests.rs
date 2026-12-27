//! What a Workspace may show of, and do with, a stored pull request: only
//! while its remote names the repository a refresh verified, which it is told
//! from what is stored and what git says, never by asking a forge.

use ensemblr_core::SessionId;
use ensemblr_core::review::DiffSource;
use ensemblr_core::review::pr::{PrPill, PrSnapshot};
use ensemblr_protocol::{
    DocumentSelection, Failure, RequestId, Response, ReviewFailure, ReviewRequest, ReviewResponse,
    ReviewUpdate, ServerFrame, Update,
};
use tokio::sync::mpsc::Receiver;

use super::fixture::{NUMBER, World, git};
use super::monitor::RemoteRef;
use super::refresh::{self, refresh};
use super::{facts, store, view};
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::review::changes::change_list;
use crate::review::comments;
use crate::stats::Stats;
use crate::watch::Batch;
use crate::workspaces;

/// The fixture's repository, whose review is stored first.
const FIRST: &str = "octocat/demo";

/// The repository the remote names afterwards.
const SECOND: &str = "fork/demo";

/// An SSH alias of the first repository, which only `gh` can name.
const ALIAS: &str = "git@github-work:octocat/demo.git";

/// The link of the one thread on `repository`'s pull request `number`.
fn thread_url(repository: &str, number: u64) -> String {
    format!("https://github.com/{repository}/pull/{number}#discussion_r1")
}

/// Gives `repository`'s pull request `number` in `world` one unresolved thread.
fn write_thread(world: &World, repository: &str, number: u64) {
    let url = thread_url(repository, number);
    world.write(
        &format!("threads-{number}.json"),
        &format!(
            r#"{{"data":{{"repository":{{"pullRequest":{{"reviewThreads":{{"nodes":[{{"isResolved":false,"isOutdated":false,"path":"README.md","line":1,"originalLine":1,"diffSide":"RIGHT","comments":{{"nodes":[{{"author":{{"login":"hubot"}},"body":"Nice.","url":"{url}","createdAt":"2026-10-20T09:12:44Z"}}]}}}}],"pageInfo":{{"hasNextPage":false,"endCursor":null}}}}}}}}}}}}"#
        ),
    );
}

/// Has the fake `gh` answer for `SECOND` what it answered for `FIRST`.
fn become_second(world: &World) {
    world.name_repository(SECOND);
    let name = format!("pr-{}.json", world.branch);
    let first = std::fs::read_to_string(world.gh.join(&name)).unwrap();
    world.write(&name, &first.replace(FIRST, SECOND));
}

/// Refreshes `world`'s Workspace as the user's Refresh does.
async fn press_refresh(world: &World) -> Result<Response, Failure> {
    let workspace = world.workspace;
    super::handle(
        &world.shared,
        ReviewRequest::RefreshPullRequest { workspace },
    )
    .await
}

/// How many documents `selection` renders in `world`'s Workspace.
async fn documents(world: &World, selection: DocumentSelection) -> usize {
    let request = ReviewRequest::RenderDocuments {
        workspace: world.workspace,
        selection,
    };
    let answer = comments::handle(&world.shared, request).await.unwrap();
    let Response::Review(ReviewResponse::Documents { documents, .. }) = answer else {
        panic!("{answer:?}");
    };
    documents.len()
}

/// How many documents each way to add `repository`'s thread to a chat makes.
async fn added(world: &World, repository: &str) -> [usize; 2] {
    let urls = vec![thread_url(repository, NUMBER)];
    [
        documents(world, DocumentSelection::Github { urls }).await,
        documents(world, DocumentSelection::AllUnresolved).await,
    ]
}

/// What `world` shows of its pull request: the hub's pill and number, whether
/// Checks has it, and how many threads the review has.
async fn shows(world: &World) -> (Option<PrPill>, Option<u64>, bool, usize) {
    let (shared, workspace) = (&world.shared, world.workspace);
    let checks = view::checks_view(shared, workspace).await;
    let threads = super::threads(shared, workspace).await;
    let hub = &shared.live.hub;
    (
        hub.pr(workspace),
        hub.pr_number(workspace),
        checks.pr.is_some(),
        threads.threads.len(),
    )
}

/// How many calls `world`'s `gh` had that ask a forge something.
fn asked(world: &World) -> usize {
    let log = world.log();
    log.lines().filter(|line| *line != "--version").count()
}

/// Nothing of a pull request.
const NOTHING: (Option<PrPill>, Option<u64>, bool, usize) = (None, None, false, 0);

/// The merged pull request with its one thread.
const MERGED: (Option<PrPill>, Option<u64>, bool, usize) =
    (Some(PrPill::Merged), Some(NUMBER), true, 1);

/// Has `world`'s monitor publish what a starting daemon shows, and waits until
/// it did. Its timers are stopped before they first run: a probe of the
/// repository or a due refresh would ask the forge under load.
async fn start(world: &World) {
    let shared = &world.shared;
    super::started(shared);
    super::stopping(shared);
    tokio::time::timeout(crate::PATIENCE, async {
        while shared.review.forge.inner.with(world.workspace, |watched| {
            watched.remote_ref == RemoteRef::Unread
        }) {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    refresh::put(shared, world.workspace, false).await;
}

/// Follows the review of `world`'s Workspace.
async fn follow(world: &World) -> Receiver<ServerFrame> {
    let (sender, frames) = tokio::sync::mpsc::channel(32);
    let subscriber = Subscriber::new(RequestId(1), Outbox::new(ConnectionId(1), sender));
    comments::subscribe(&world.shared, world.workspace, subscriber)
        .await
        .unwrap();
    frames
}

/// Waits until `frames` say the review's threads are `expected`, by link,
/// failing the test when one says the first repository's still are.
async fn until_threads(frames: &mut Receiver<ServerFrame>, expected: &[String]) {
    tokio::time::timeout(crate::PATIENCE, async {
        loop {
            let frame = frames.recv().await.unwrap();
            let ServerFrame::Update {
                update: Update::Review(ReviewUpdate::Review { view }),
                ..
            } = frame
            else {
                continue;
            };
            let threads = view.github.threads.iter();
            let urls: Vec<String> = threads.map(|one| one.comments[0].url.clone()).collect();
            assert!(!urls.contains(&thread_url(FIRST, NUMBER)));
            if urls == expected {
                return;
            }
        }
    })
    .await
    .unwrap();
}

/// A stored review of a repository the remote no longer names stays stored and
/// is shown nowhere; the next repository's comes without the first's threads,
/// after a restart too.
#[tokio::test]
async fn an_unverified_review_is_stored_and_shown_nowhere() {
    let mut world = World::new().await;
    let workspace = world.workspace;
    write_thread(&world, FIRST, NUMBER);
    refresh(&world.shared, workspace, false).await.unwrap();
    assert_eq!(
        shows(&world).await,
        (Some(PrPill::Ready), Some(NUMBER), true, 1)
    );
    assert_eq!(added(&world, FIRST).await, [1, 1]);
    let mut frames = follow(&world).await;

    world.set_origin("git@github-work:fork/demo.git");
    assert_eq!(
        refresh(&world.shared, workspace, false).await,
        Err(Failure::Review(ReviewFailure::NotGithub))
    );
    until_threads(&mut frames, &[]).await;
    assert_eq!(shows(&world).await, NOTHING);
    assert_eq!(added(&world, FIRST).await, [0, 0]);
    let stored = store::load(&world.shared, workspace);
    assert!(stored.snapshot.is_some());
    assert_eq!(stored.threads.len(), 1);

    world.restart();
    let hub = &world.shared.live.hub;
    hub.put_pr(workspace, Some(PrPill::Merged), Some(NUMBER));
    start(&world).await;
    assert_eq!(shows(&world).await, NOTHING);

    become_second(&world);
    world.write("threads-7.json", "unreadable");
    press_refresh(&world).await.unwrap();
    assert_eq!(world.shared.live.hub.pr_number(workspace), Some(NUMBER));
    let threads = super::threads(&world.shared, workspace).await;
    assert!(threads.threads.is_empty() && threads.failure.is_some());
    assert_eq!(added(&world, FIRST).await, [0, 0]);

    world.restart();
    let threads = super::threads(&world.shared, workspace).await;
    assert!(threads.threads.is_empty() && threads.fetched_at.is_none());
    let mut frames = follow(&world).await;
    write_thread(&world, SECOND, NUMBER);
    refresh(&world.shared, workspace, false).await.unwrap();
    until_threads(&mut frames, &[thread_url(SECOND, NUMBER)]).await;
    assert_eq!(added(&world, SECOND).await, [1, 1]);
}

/// The next pull request of a branch never comes back from a restart with the
/// one before's threads, and has its own read without a new comment.
#[tokio::test]
async fn a_second_pull_request_of_a_branch_drops_the_firsts_threads_for_good() {
    let mut world = World::new().await;
    write_thread(&world, FIRST, NUMBER);
    press_refresh(&world).await.unwrap();
    world.pull_request(8, "OPEN");
    world.write("threads-8.json", "unreadable");
    press_refresh(&world).await.unwrap();

    world.restart();
    let threads = super::threads(&world.shared, world.workspace).await;
    assert!(threads.threads.is_empty() && threads.fetched_at.is_none());
    write_thread(&world, FIRST, 8);
    press_refresh(&world).await.unwrap();
    let threads = super::threads(&world.shared, world.workspace).await;
    assert_eq!(threads.threads[0].comments[0].url, thread_url(FIRST, 8));
}

/// Remotes and a rewrite beside `origin`.
const BESIDE: &str = r#"
[remote "mirror"]
    url = https://old@git.test/a/mirror.git
    fetch = +refs/heads/*:refs/remotes/mirror/*
[remote "backup"]
    url = short:a/backup.git
    pushurl = https://old@git.test/a/push.git
[url "https://old@git.test/"]
    insteadOf = short:
"#;

/// [`BESIDE`] in another order and layout, fetching other branches, with new
/// credentials.
const BESIDE_EDITED: &str = r#"
[url "https://new@git.test/"]
    insteadOf = "short:" ; rotated
[remote "backup"]
    # kept off site
    pushurl = https://new@git.test/a/push.git
    url = short:a/backup.git
[remote "mirror"]
    fetch = +refs/heads/main:refs/remotes/mirror/main
    url = https://new@git.test/a/mirror.git
"#;

/// Has `world`'s checkout include a file that says `text`.
fn include(world: &World, text: &str) {
    let path = world.temp.path().join("included");
    std::fs::write(&path, text).unwrap();
    let path = path.to_str().unwrap();
    git(&world.root(), &["config", "include.path", path]);
}

/// A renamed repository's and an alias's merged review are shown after a
/// restart with no network, no upstream and no call, whatever was edited that
/// names no other repository; another remote's isn't.
#[tokio::test]
async fn a_verified_review_is_shown_after_a_restart_without_asking_anyone() {
    for origin in ["https://github.com/old/name.git", ALIAS] {
        let mut world = World::new().await;
        world.set_origin(origin);
        include(&world, BESIDE);
        world.pull_request(NUMBER, "MERGED");
        write_thread(&world, FIRST, NUMBER);
        press_refresh(&world).await.unwrap();
        assert_eq!(shows(&world).await, MERGED, "{origin}");
        world.write("repo.fail", "error connecting to api.github.com");
        world.write("log", "");

        include(&world, BESIDE_EDITED);
        world.restart();
        start(&world).await;
        assert_eq!(shows(&world).await, MERGED, "{origin}");
        assert_eq!(deadline(&world), None, "{origin}");
        assert_eq!(asked(&world), 0, "{origin}: {}", world.log());

        world.set_origin("https://github.com/other/repo.git");
        refresh::put(&world.shared, world.workspace, false).await;
        assert_eq!(shows(&world).await, NOTHING, "{origin}");
        assert_eq!(asked(&world), 0, "{origin}: {}", world.log());
    }
}

/// When `world`'s monitor asks a forge next.
fn deadline(world: &World) -> Option<tokio::time::Instant> {
    let inner = &world.shared.review.forge.inner;
    crate::state::lock(&inner.state).queue.next()
}

/// Waits until the hub has `pill` for `world`'s Workspace.
async fn until_pill(world: &World, pill: Option<PrPill>) {
    tokio::time::timeout(crate::PATIENCE, async {
        while world.shared.live.hub.pr(world.workspace) != pill {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

/// A merged pull request has no deadline until a local read hides it. Any
/// reader then sets one, later reads leave it alone, and the refresh it brings
/// shows the pull request again.
#[tokio::test]
async fn a_read_that_hides_a_merged_review_has_it_verified_again() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    world.set_origin(ALIAS);
    world.pull_request(NUMBER, "MERGED");
    refresh(shared, workspace, false).await.unwrap();
    assert!(super::current(shared, workspace).await.is_some());
    assert_eq!(deadline(&world), None);

    include(
        &world,
        "[remote \"mirror\"]\n\turl = git@git.test:a/b.git\n\tgh-resolved = base\n",
    );
    assert_eq!(super::current(shared, workspace).await, None);
    let due = deadline(&world).unwrap();
    refresh::put(shared, workspace, false).await;
    assert_eq!(shared.live.hub.pr(workspace), None);
    assert_eq!(deadline(&world), Some(due));

    shared.review.forge.inner.start(shared);
    tokio::time::pause();
    tokio::time::advance(due - tokio::time::Instant::now()).await;
    tokio::time::resume();
    until_pill(&world, Some(PrPill::Merged)).await;
    super::stopping(shared);
}

/// A remote switched with no tip moved clears the sidebar's pill and number
/// though nobody follows Checks, before a forge says anything. An edited file
/// has nothing sent.
#[tokio::test]
async fn a_switched_remote_clears_the_sidebar_with_no_checks_open() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    world.pull_request(NUMBER, "MERGED");
    refresh(shared, workspace, false).await.unwrap();
    assert_eq!(shared.live.hub.pr_number(workspace), Some(NUMBER));
    let before = asked(&world);
    world.set_origin("https://github.com/other/repo.git");

    let edited = Batch {
        paths: ["README.md".into()].into(),
        ..Batch::default()
    };
    crate::review::worktree_changed(shared, workspace, None, &edited);
    let inner = &shared.review.forge.inner;
    assert!(!inner.with(workspace, |watched| watched.resending));
    let moved = Batch {
        refs: true,
        ..Batch::default()
    };
    crate::review::worktree_changed(shared, workspace, None, &moved);
    until_pill(&world, None).await;
    assert_eq!(shared.live.hub.pr_number(workspace), None);
    assert!(deadline(&world).is_some());
    assert_eq!(asked(&world), before);
}

/// Local work on a review never waits for `gh` or asks it anything, and shows
/// no thread of a repository only `gh` could name, whoever saw the remote move.
#[tokio::test]
async fn local_work_waits_for_no_lookup() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    write_thread(&world, FIRST, NUMBER);
    refresh(shared, workspace, false).await.unwrap();
    world.set_origin(ALIAS);
    let held = world.hold_gh();
    let (by, at) = (shared.clone(), facts::live(shared, workspace).unwrap());
    let lookup = tokio::spawn(async move { refresh::forge_of(&by, &at).await });
    held.entered().await;

    let local = async {
        let mut frames = follow(&world).await;
        let text = "Write the changelog".to_owned();
        let todo = ReviewRequest::AddTodo { workspace, text };
        comments::handle(shared, todo).await.unwrap();
        until_threads(&mut frames, &[]).await;
        assert_eq!(added(&world, FIRST).await, [0, 0]);
        start(&world).await;
        assert_eq!(shows(&world).await, NOTHING);
    };
    tokio::time::timeout(crate::PATIENCE, local).await.unwrap();
    assert!(!lookup.is_finished());
    assert_eq!(world.lookups(), 1);

    world.set_origin("https://github.com/octocat/demo.git");
    refresh(shared, workspace, false).await.unwrap();
    held.release().await;
    assert!(lookup.await.unwrap().is_ok());
    let shown = shows(&world).await;
    assert_eq!((shown.1, shown.2, shown.3), (Some(NUMBER), true, 1));
}

/// A pull request read while the remote moved elsewhere is thrown away: it is
/// not answered, stored or closed out, and the next refresh is due.
#[tokio::test]
async fn a_refresh_the_remote_moved_under_is_thrown_away() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    world.set_origin(ALIAS);
    world.pull_request(NUMBER, "MERGED");
    let held = world.hold_gh();
    let by = shared.clone();
    let late = tokio::spawn(async move { refresh(&by, workspace, false).await });
    held.entered().await;
    world.set_origin("https://github.com/other/repo.git");
    held.release().await;

    assert_eq!(late.await.unwrap(), Ok(None));
    assert_eq!(shows(&world).await, NOTHING);
    assert_eq!(store::load(shared, workspace), store::Stored::default());
    assert!(shared.review.records.read(workspace, |state| {
        state.pr.is_none() && state.closed_out.is_empty()
    }));
    assert!(deadline(&world).is_some());
}

/// While `gh` can't say whose repository an alias is, Checks says the refresh
/// failed and since when, and offers nothing to act on.
#[tokio::test]
async fn a_failed_lookup_shows_its_failure_without_a_target() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    refresh(shared, workspace, false).await.unwrap();
    world.set_origin(ALIAS);
    world.write("repo.fail", "error connecting to api.github.com");
    assert!(refresh(shared, workspace, false).await.is_err());
    shared.review.forge.inner.with(workspace, |watched| {
        watched.stored.failure.as_mut().unwrap().since = 1;
    });

    assert!(press_refresh(&world).await.is_err());
    let checks = view::checks_view(shared, workspace).await;
    assert_eq!(checks.failure.unwrap().since, 1);
    assert_eq!((checks.forge, checks.pr, checks.pill), (None, None, None));

    std::fs::remove_file(world.gh.join("repo.fail")).unwrap();
    press_refresh(&world).await.unwrap();
    let checks = view::checks_view(shared, workspace).await;
    assert_eq!(checks.failure, None);
    assert!(checks.pr.is_some());
}

/// Merges the pull request of `world`'s branch into a base that holds it, one
/// commit past where the forge says it forked, and reads it.
async fn merged_past_its_fork(world: &World) {
    git(
        &world.worktree,
        &["commit", "--quiet", "--allow-empty", "-m", "one"],
    );
    std::fs::write(world.worktree.join("mine.txt"), "mine\n").unwrap();
    git(&world.worktree, &["add", "mine.txt"]);
    git(&world.worktree, &["commit", "--quiet", "-m", "mine"]);
    git(&world.worktree, &["push", "--quiet", "origin", "HEAD:main"]);
    git(&world.worktree, &["fetch", "--quiet", "origin"]);
    git(&world.seed, &["pull", "--quiet", "origin", "main"]);
    world.pull_request(NUMBER, "MERGED");
    let fork = git(&world.worktree, &["rev-parse", "HEAD~2"]);
    refresh(&world.shared, world.workspace, false)
        .await
        .unwrap();
    let inner = &world.shared.review.forge.inner;
    inner.with(world.workspace, |watched| {
        watched.stored.snapshot.as_mut().unwrap().base_commit = Some(fork.parse().unwrap());
    });
}

/// Another repository's merged request says nothing about this one: Continue
/// refuses before it fetches, or before it switches when the remote moved
/// during its fetch, and the change stats leave the request's base alone.
#[tokio::test]
async fn another_repositorys_merge_moves_no_branch_and_no_stats() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    merged_past_its_fork(&world).await;
    let retained = workspaces::git(shared, workspace).unwrap();
    let changed = |git: &crate::git::WorkspaceGit| Stats::compute(git, None).unwrap().files().len();
    assert_eq!(changed(&retained), 1);
    let head = git(&world.worktree, &["rev-parse", "HEAD"]);
    world.merge_on_github();
    let unmoved = || {
        assert_eq!(git(&world.worktree, &["rev-parse", "HEAD"]), head);
        let on = git(&world.worktree, &["branch", "--show-current"]);
        assert_eq!(on, world.branch);
        let branches = git(&world.root(), &["branch", "--list", "*-v1"]);
        assert_eq!(branches, "");
        let (session, next) = (uuid::Uuid::now_v7(), format!("{}-v1", world.branch));
        let notes = &shared.agent.continued;
        let note = notes.peek(workspace, SessionId::from_uuid(session), &next);
        assert_eq!(note, None);
    };

    let script = world.temp.path().join("switching-upload-pack");
    let moved = format!(
        "#!/bin/sh\ngit -C '{}' remote set-url origin https://github.com/fork/demo.git\nexec git-upload-pack \"$@\"\n",
        world.root().display()
    );
    super::fixture::executable(&script, &moved);
    git(
        &world.root(),
        &[
            "config",
            "remote.origin.uploadpack",
            script.to_str().unwrap(),
        ],
    );
    let continued = workspaces::continue_on(shared, workspace).await;
    assert_eq!(continued.unwrap_err(), Failure::NotMerged);
    unmoved();

    assert_eq!(changed(&retained), 0, "a view kept from before the switch");
    let base = || git(&world.root(), &["rev-parse", "refs/remotes/origin/main"]);
    let before = base();
    world.merge_on_github();
    world.write("repo.fail", "error connecting to api.github.com");
    assert!(refresh(shared, workspace, false).await.is_err());
    let continued = workspaces::continue_on(shared, workspace).await;
    assert_eq!(continued.unwrap_err(), Failure::NotMerged);
    unmoved();
    assert_eq!(base(), before, "refused before the fetch");
    let list = change_list(shared, workspace, DiffSource::AllChanges).await;
    assert_eq!(list.unwrap().files.len(), 0);
}

/// Stores `snapshot` as the daemon before this one did, with no identity.
fn store_legacy(world: &World, snapshot: &PrSnapshot) {
    let text = serde_json::to_string(&Some(snapshot)).unwrap();
    let mut store = world.shared.state.store();
    store
        .local(|sql| Ok(sql.execute("UPDATE pr_snapshots SET snapshot = ?1", [&text])?))
        .unwrap();
}

/// The daemon before this one reads what is stored now, and what it stored is
/// shown while the address itself names the repository; under an alias it stays
/// hidden, on a timer until a refresh verifies it.
#[tokio::test]
async fn the_release_before_reads_the_row_and_its_own_rows_need_a_plain_address() {
    let mut world = World::new().await;
    let workspace = world.workspace;
    world.pull_request(NUMBER, "MERGED");
    write_thread(&world, FIRST, NUMBER);
    let snapshot = refresh(&world.shared, workspace, false)
        .await
        .unwrap()
        .unwrap();
    let sql = "SELECT snapshot FROM pr_snapshots";
    let text: String = world
        .shared
        .state
        .store()
        .read(|connection| Ok(connection.query_row(sql, [], |row| row.get(0))?))
        .unwrap();
    let old: Option<PrSnapshot> = serde_json::from_str(&text).unwrap();
    assert_eq!(old.as_ref(), Some(&snapshot));

    store_legacy(&world, &snapshot);
    world.restart();
    start(&world).await;
    let plain = shows(&world).await;
    assert_eq!((plain.0, plain.1, plain.2), (MERGED.0, MERGED.1, true));

    world.set_origin(ALIAS);
    world.restart();
    start(&world).await;
    assert_eq!(shows(&world).await, NOTHING);
    assert!(refresh::has_tier(&world.shared, workspace));
    refresh(&world.shared, workspace, false).await.unwrap();
    assert_eq!(shows(&world).await, MERGED);
    assert!(!refresh::has_tier(&world.shared, workspace));
}
