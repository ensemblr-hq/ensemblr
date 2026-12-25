//! `SearchFiles` through the daemon (phase 8, Builder A): a followed
//! Workspace's index ranks the file name's matches first and follows the
//! watcher; one nobody follows is walked for the search alone; and what
//! the daemon refuses. The cap is `files::index`'s own unit test: a
//! worktree of 200,000 files is too slow for one here.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_client::{
    Client, ClientError, Failure, FileMatches, IndexState, NewWorkspace, SourceRequest, WatchState,
    WorkspaceEvent, WorkspaceSubscription,
};
use ensemblr_core::WorkspaceId;
use ensemblr_daemon::{Config, Daemon};
use support::Fixture;
use tokio::time::{Instant, sleep, timeout};

/// Long enough for a slow machine, short enough that a hang fails the test.
const PATIENCE: Duration = Duration::from_secs(30);

/// A daemon, a client and a live Workspace, with its worktree.
struct World {
    _fixture: Fixture,
    daemon: Daemon,
    client: Client,
    workspace: WorkspaceId,
    worktree: PathBuf,
}

async fn world() -> World {
    let fixture = Fixture::new();
    let daemon = Daemon::start(Config {
        watch_files: true,
        ..fixture.config()
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "files test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let summary = client
        .create_workspace(NewWorkspace {
            id: None,
            project: project.id,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary;
    let worktree = fixture.worktree(&summary);
    World {
        _fixture: fixture,
        daemon,
        client,
        workspace: summary.id,
        worktree,
    }
}

fn write(worktree: &Path, path: &str) {
    let file = worktree.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "x\n").unwrap();
}

fn paths(found: &FileMatches) -> Vec<&Path> {
    found.matches.iter().map(|one| one.path.as_path()).collect()
}

/// Searches `query` until `done` holds of the answer.
async fn until(world: &World, query: &str, done: impl Fn(&FileMatches) -> bool) -> FileMatches {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let found = world
            .client
            .search_files(world.workspace, query, 50)
            .await
            .unwrap();
        if done(&found) {
            return found;
        }
        assert!(Instant::now() < deadline, "never got there: {found:?}");
        sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_followed_workspace_ranks_the_name_first_and_bolds_the_match() {
    let world = world().await;
    write(&world.worktree, "src/lib.rs");
    write(&world.worktree, "lists/library.txt");
    write(&world.worktree, "a/l/i/b.txt");
    let _following = world
        .client
        .subscribe_workspace(world.workspace)
        .await
        .unwrap();

    let found = until(&world, "lib", |found| found.state == IndexState::Ready).await;
    assert_eq!(
        paths(&found),
        [
            Path::new("src/lib.rs"),
            Path::new("lists/library.txt"),
            Path::new("a/l/i/b.txt")
        ]
    );
    assert_eq!(found.matches[0].positions, [4, 5, 6]);
    let top = until(&world, "", |found| found.state == IndexState::Ready).await;
    let top = paths(&top);
    assert!(top.contains(&Path::new("src")) && top.contains(&Path::new("README.md")));
    assert!(
        !top.iter().any(|path| path.starts_with(".git")),
        "never .git: {top:?}"
    );
    drop(world.client);
    world.daemon.shutdown().await;
}

/// Waits until `following` says the watcher watches its Workspace.
async fn until_watching(following: &mut WorkspaceSubscription) {
    let mut watch = following.detail().watch;
    while watch != WatchState::Watching {
        match timeout(PATIENCE, following.next()).await.unwrap().unwrap() {
            WorkspaceEvent::Changed(detail) => watch = detail.watch,
            other => panic!("expected a detail, got {other:?}"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn opening_a_workspace_builds_its_index_before_the_first_search() {
    let world = world().await;
    // More than a walk puts in at once, so a walk the search started
    // would still be running when it answers.
    for folder in 0..40 {
        for file in 0..100 {
            write(&world.worktree, &format!("deep/{folder}/file{file}.txt"));
        }
    }
    let mut following = world
        .client
        .subscribe_workspace(world.workspace)
        .await
        .unwrap();
    until_watching(&mut following).await;
    // The walk runs in the background from the open; nothing asks for it.
    sleep(Duration::from_secs(3)).await;

    let first = world
        .client
        .search_files(world.workspace, "file99", 5)
        .await
        .unwrap();
    assert_eq!(first.state, IndexState::Ready, "{first:?}");
    assert_eq!(first.matches.len(), 5, "{first:?}");
    drop(world.client);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_index_follows_the_watcher() {
    let world = world().await;
    let mut following = world
        .client
        .subscribe_workspace(world.workspace)
        .await
        .unwrap();
    // The watcher opens after the subscription answers, and macOS's takes
    // its time: a file written before it watches is never reported.
    until_watching(&mut following).await;
    let before = until(&world, "fresh", |found| found.state == IndexState::Ready).await;
    assert_eq!(before.matches.len(), 0, "{before:?}");

    write(&world.worktree, "notes/fresh.md");
    let added = until(&world, "fresh", |found| !found.matches.is_empty()).await;
    assert_eq!(paths(&added), [Path::new("notes/fresh.md")]);
    let folder = until(&world, "notes", |found| !found.matches.is_empty()).await;
    assert!(folder.matches[0].dir);

    std::fs::remove_dir_all(world.worktree.join("notes")).unwrap();
    until(&world, "fresh", |found| found.matches.is_empty()).await;
    drop(world.client);
    world.daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workspace_nobody_follows_is_walked_for_the_search_alone() {
    let world = world().await;
    write(&world.worktree, "src/lib.rs");
    let found = world
        .client
        .search_files(world.workspace, "lib.rs", 5)
        .await
        .unwrap();
    assert_eq!(found.state, IndexState::Ready);
    assert_eq!(paths(&found), [Path::new("src/lib.rs")]);

    let nowhere: WorkspaceId = "0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5dff".parse().unwrap();
    let unknown = world.client.search_files(nowhere, "x", 5).await;
    assert!(
        matches!(
            unknown,
            Err(ClientError::Daemon(Failure::UnknownWorkspace { .. }))
        ),
        "{unknown:?}"
    );
    let none = world.client.search_files(world.workspace, "x", 0).await;
    assert!(
        matches!(
            &none,
            Err(ClientError::Daemon(Failure::InvalidRequest { field })) if field == "limit"
        ),
        "{none:?}"
    );
    drop(world.client);
    world.daemon.shutdown().await;
}
