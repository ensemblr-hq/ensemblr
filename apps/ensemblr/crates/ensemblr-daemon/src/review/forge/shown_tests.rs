//! What a Workspace may show of a stored pull request whose repository its
//! remote no longer names, or can't be asked about.

use ensemblr_core::review::pr::PrPill;
use ensemblr_protocol::{
    DocumentSelection, Failure, RequestId, Response, ReviewFailure, ReviewRequest, ReviewResponse,
    ReviewUpdate, ServerFrame, Update,
};
use tokio::sync::mpsc::Receiver;

use super::fixture::{NUMBER, World, git};
use super::refresh::refresh;
use super::{facts, store, view};
use crate::outbox::{ConnectionId, Outbox, Subscriber};
use crate::review::comments;

/// The fixture's repository, whose review is stored first.
const FIRST: &str = "octocat/demo";

/// The repository the remote names afterwards.
const SECOND: &str = "fork/demo";

/// The link of the one thread on `repository`'s pull request.
fn thread_url(repository: &str) -> String {
    format!("https://github.com/{repository}/pull/{NUMBER}#discussion_r1")
}

/// Gives `repository`'s pull request in `world` one unresolved thread.
fn write_thread(world: &World, repository: &str) {
    let url = thread_url(repository);
    world.write(
        "threads-7.json",
        &format!(
            r#"{{"data":{{"repository":{{"pullRequest":{{"reviewThreads":{{"nodes":[{{"isResolved":false,"isOutdated":false,"path":"README.md","line":1,"originalLine":1,"diffSide":"RIGHT","comments":{{"nodes":[{{"author":{{"login":"hubot"}},"body":"Nice.","url":"{url}","createdAt":"2026-10-20T09:12:44Z"}}]}}}}],"pageInfo":{{"hasNextPage":false,"endCursor":null}}}}}}}}}}}}"#
        ),
    );
}

/// Points `world`'s Project `origin` at `url`.
fn set_origin(world: &World, url: &str) {
    let root = facts::live(&world.shared, world.workspace).unwrap().root;
    git(&root, &["remote", "set-url", "origin", url]);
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
    let urls = vec![thread_url(repository)];
    [
        documents(world, DocumentSelection::Github { urls }).await,
        documents(world, DocumentSelection::AllUnresolved).await,
    ]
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
            assert!(!urls.contains(&thread_url(FIRST)));
            if urls == expected {
                return;
            }
        }
    })
    .await
    .unwrap();
}

/// A stored review of a repository the remote no longer names stays stored and
/// is shown nowhere; the next repository's comes without the first's threads.
#[tokio::test]
async fn an_unverified_review_is_stored_and_shown_nowhere() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    let hub = &shared.live.hub;
    write_thread(&world, FIRST);
    refresh(shared, workspace, false).await.unwrap();
    assert_eq!(hub.pr_number(workspace), Some(NUMBER));
    assert_eq!(added(&world, FIRST).await, [1, 1]);
    let (sender, mut frames) = tokio::sync::mpsc::channel(32);
    let subscriber = Subscriber::new(RequestId(1), Outbox::new(ConnectionId(1), sender));
    comments::subscribe(shared, workspace, subscriber)
        .await
        .unwrap();

    set_origin(&world, "git@github-work:fork/demo.git");
    assert_eq!(
        refresh(shared, workspace, false).await,
        Err(Failure::Review(ReviewFailure::NotGithub))
    );
    until_threads(&mut frames, &[]).await;
    assert_eq!((hub.pr(workspace), hub.pr_number(workspace)), (None, None));
    assert_eq!(added(&world, FIRST).await, [0, 0]);
    let stored = store::load(shared, workspace);
    assert!(stored.snapshot.is_some());
    assert_eq!(stored.threads.len(), 1);

    hub.put_pr(workspace, Some(PrPill::Merged), Some(NUMBER));
    super::started(shared);
    tokio::time::timeout(crate::PATIENCE, async {
        while hub.pr_number(workspace).is_some() {
            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
    super::stopping(shared);

    for name in ["repo.json".to_owned(), format!("pr-{}.json", world.branch)] {
        let first = std::fs::read_to_string(world.gh.join(&name)).unwrap();
        world.write(&name, &first.replace(FIRST, SECOND));
    }
    world.write("threads-7.json", "unreadable");
    press_refresh(&world).await.unwrap();
    assert_eq!(hub.pr_number(workspace), Some(NUMBER));
    let threads = super::threads(shared, workspace).await;
    assert!(threads.threads.is_empty() && threads.failure.is_some());
    assert_eq!(threads.fetched_at, None);
    assert_eq!(added(&world, FIRST).await, [0, 0]);

    write_thread(&world, SECOND);
    press_refresh(&world).await.unwrap();
    until_threads(&mut frames, &[thread_url(SECOND)]).await;
    assert_eq!(added(&world, SECOND).await, [1, 1]);
}

/// While `gh` can't say whose repository an alias is, Checks says the refresh
/// failed and since when, and offers nothing to act on.
#[tokio::test]
async fn a_failed_lookup_shows_its_failure_without_a_target() {
    let world = World::new().await;
    let (shared, workspace) = (&world.shared, world.workspace);
    refresh(shared, workspace, false).await.unwrap();
    set_origin(&world, "git@github-work:octocat/demo.git");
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
