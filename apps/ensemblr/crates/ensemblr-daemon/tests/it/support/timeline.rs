//! Helpers for the timeline and feed tests (phase 6, Builder C): a daemon
//! on the fake Harness with the bench's scripts and a test's own, a
//! Workspace to open Sessions in, and waiting on a Session through the
//! summaries.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers fail the test on a broken fixture"
)]

use super::PATIENCE;
use std::path::Path;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent, WorkspacesSubscription};
use ensemblr_core::SessionId;
use ensemblr_daemon::Config;
use ensemblr_fake_harness::{FakeConfig, Script};
use tokio::time::timeout;

use super::{Fixture, sessions};

/// The timeline tests' World: the daemon as [`sessions::start`] made it.
pub(crate) use sessions::Started as World;

/// A daemon whose fake plays at `rate` the bench's scripts and `scripts`,
/// each a name and its JSON Lines.
pub(crate) async fn world(rate: f64, scripts: &[(&str, &str)]) -> World {
    let fixture = Fixture::new();
    let mut loaded = ensemblr_fake_harness::load_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts"),
    )
    .unwrap();
    for (name, text) in scripts {
        let script = Script::parse(Path::new(&format!("{name}.jsonl")), text).unwrap();
        loaded.insert((*name).to_owned(), script);
    }
    let config = Config {
        fake: Some(FakeConfig {
            rate,
            ..FakeConfig::new(loaded)
        }),
        ..fixture.config()
    };
    sessions::start(fixture, config).await
}

/// Whether a turn in `state` has ended.
pub(crate) const fn ended(state: SessionState) -> bool {
    matches!(state, SessionState::Idle | SessionState::Failed { .. })
}

/// Reads `summaries` until `session`'s summary satisfies `done`; answers
/// it, and every update read on the way.
pub(crate) async fn until(
    summaries: &mut WorkspacesSubscription,
    session: SessionId,
    done: impl Fn(&SessionSummary) -> bool,
) -> (SessionSummary, Vec<WorkspacesEvent>) {
    let mut read = Vec::new();
    loop {
        let event = timeout(PATIENCE, summaries.next()).await.unwrap().unwrap();
        let found = match &event {
            WorkspacesEvent::SessionsChanged(changed) => changed
                .iter()
                .find(|summary| summary.id == session && done(summary))
                .cloned(),
            _ => None,
        };
        read.push(event);
        if let Some(summary) = found {
            return (summary, read);
        }
    }
}

/// A daemon whose `e2e` Session has run to its end: the daemon's world, the
/// subscription that watched the run, held through the reads, and the Session.
pub(crate) async fn ran_e2e() -> (World, WorkspacesSubscription, SessionId) {
    let world = world(50.0, &[]).await;
    let mut summaries = world.client.subscribe_workspaces().await.unwrap();
    let session = world
        .client
        .start_session(world.workspace, "fake/e2e", "go")
        .await
        .unwrap()
        .id;
    until(&mut summaries, session, |summary| ended(summary.state)).await;
    (world, summaries, session)
}
