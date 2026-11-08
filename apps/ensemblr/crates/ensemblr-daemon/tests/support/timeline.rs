//! Helpers for the timeline and feed tests (phase 6, Builder C): a daemon
//! on the fake Harness with the bench's scripts and a test's own, a
//! Workspace to open Sessions in, and waiting on a Session through the
//! summaries.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers fail the test on a broken fixture"
)]

use std::path::Path;
use std::time::Duration;

use ensemblr_client::{
    Client, NewWorkspace, SessionState, SessionSummary, SourceRequest, WorkspacesEvent,
    WorkspacesSubscription,
};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fake_harness::{FakeConfig, Script};
use tokio::time::timeout;

use super::Fixture;

/// Long enough for a slow machine, short enough that a hang fails the test.
pub(crate) const PATIENCE: Duration = Duration::from_secs(30);

/// A daemon on the fake, a client, and a live Workspace.
pub(crate) struct World {
    pub(crate) fixture: Fixture,
    pub(crate) daemon: Daemon,
    pub(crate) client: Client,
    pub(crate) workspace: WorkspaceId,
}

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
    let daemon = Daemon::start(config).await.unwrap();
    let client = Client::connect(daemon.socket(), "timeline test")
        .await
        .unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let workspace = client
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
        .summary
        .id;
    World {
        fixture,
        daemon,
        client,
        workspace,
    }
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
