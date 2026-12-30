//! The shared memory's requests and its list's subscription, through the
//! socket (ADR 0318).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use ensemblr_client::{
    Client, ClientError, DraftProblem, MemoryDraft, MemoryEvent, MemoryFailure, MemoryFeed,
    MemoryId, MemoryKind, MemoryList, MemoryPlace, SavedBy,
};
use ensemblr_core::paths::Places;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_protocol::Failure;
use tempfile::TempDir;
use tokio::time::timeout;

use crate::support::PATIENCE;

/// A daemon on places under a temporary directory and a client of it.
async fn daemon() -> (TempDir, Daemon, Client) {
    let directory = tempfile::tempdir().unwrap();
    let daemon = Daemon::start(Config {
        harnesses: false,
        ..Config::new(Places::under(directory.path()))
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "memory tests")
        .await
        .unwrap();
    (directory, daemon, client)
}

/// A note named `name` that says `text`.
fn draft(name: &str, text: &str) -> MemoryDraft {
    MemoryDraft {
        name: name.to_owned(),
        kind: MemoryKind::Reference,
        description: "Where the build runs".to_owned(),
        text: text.to_owned(),
    }
}

/// The next list `feed` hears.
async fn next(feed: &mut MemoryFeed) -> MemoryList {
    match timeout(PATIENCE, feed.next()).await.unwrap().unwrap() {
        MemoryEvent::Changed(list) => list,
        MemoryEvent::Disconnected => panic!("the daemon went"),
    }
}

/// The names in `list`, group by group.
fn names(list: &MemoryList) -> Vec<Vec<&str>> {
    list.groups
        .iter()
        .map(|group| group.rows.iter().map(|row| row.name.as_str()).collect())
        .collect()
}

/// The refusal `result` carries.
fn refused<T: std::fmt::Debug>(result: Result<T, ClientError>) -> MemoryFailure {
    match result {
        Err(ClientError::Daemon(Failure::Memory(failure))) => failure,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn the_list_hears_every_change_the_app_makes() {
    let (_directory, daemon, client) = daemon().await;
    let mut feed = client.subscribe_memory().await.unwrap();
    assert_eq!(feed.list().groups, []);
    let repository = MemoryPlace::Repository {
        origin: "github.com/example/heron".to_owned(),
    };

    let note = draft("build-host", "heron-seven");
    let id = client
        .save_memory(repository.clone(), note, None)
        .await
        .unwrap();
    assert_eq!(names(&next(&mut feed).await), [["build-host"]]);
    let memory = client.memory(id).await.unwrap();
    assert_eq!(memory.draft.text, "heron-seven");
    assert!(matches!(memory.by, SavedBy::User { .. }), "{memory:?}");

    let note = draft("build-host", "heron-eight");
    let edited = client
        .save_memory(repository, note, Some(id))
        .await
        .unwrap();
    assert_eq!(names(&next(&mut feed).await), [["build-host"]]);

    client
        .move_memories(vec![edited], MemoryPlace::All)
        .await
        .unwrap();
    let list = next(&mut feed).await;
    assert_eq!(list.groups[0].place, MemoryPlace::All);
    let moved: MemoryId = list.groups[0].rows[0].id;
    client.delete_memory(moved).await.unwrap();
    assert_eq!(next(&mut feed).await.groups, []);
    daemon.shutdown().await;
}

#[tokio::test]
async fn a_refused_save_says_why() {
    let (_directory, daemon, client) = daemon().await;
    let token = format!("glpat-{}", "a1".repeat(12));

    let secret = client
        .save_memory(MemoryPlace::All, draft("token", &token), None)
        .await;
    assert_eq!(refused(secret), MemoryFailure::Secret);
    let empty = client
        .save_memory(MemoryPlace::All, draft("empty", ""), None)
        .await;
    assert_eq!(
        refused(empty),
        MemoryFailure::Invalid {
            problem: DraftProblem::Text
        }
    );
    let gone = MemoryId::from_uuid(uuid::Uuid::from_u128(7));
    assert_eq!(
        refused(client.delete_memory(gone).await),
        MemoryFailure::Gone
    );
    assert_eq!(refused(client.memory(gone).await), MemoryFailure::Gone);
    daemon.shutdown().await;
}
