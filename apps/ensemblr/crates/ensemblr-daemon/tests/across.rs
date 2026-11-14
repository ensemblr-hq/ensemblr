//! `ensemblr_client::across` against two real daemons (phase 19 part B4):
//! the picker's switch, cloning a Project that isn't there, copying
//! settings and copying a sign-in. The second daemon is reached through a
//! forwarded socket, so the client never touches its socket itself, as it
//! won't over SSH.
#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ensemblr_client::across::{self, AcrossError};
use ensemblr_client::{Client, Dial, DialError, Dialing};
use ensemblr_core::ProjectId;
use ensemblr_core::WorkspaceId;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_daemon::{Config, Daemon};
use ensemblr_fake_harness::FakeConfig;
use ensemblr_protocol::{NewWorkspace, SourceRequest};
use serde_json::json;
use support::Fixture;
use tokio::net::UnixStream;

/// A test route: connects the daemon's socket and copies bytes through an
/// in-memory pipe, as a forwarded socket would.
struct Forwarded {
    socket: PathBuf,
}

impl Dial for Forwarded {
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            let mut stream =
                UnixStream::connect(&self.socket)
                    .await
                    .map_err(|source| DialError::Socket {
                        socket: self.socket.clone(),
                        source,
                    })?;
            let (near, mut far) = tokio::io::duplex(64 * 1024);
            tokio::spawn(async move {
                let _ = tokio::io::copy_bidirectional(&mut far, &mut stream).await;
            });
            let (read, write) = tokio::io::split(near);
            Ok((
                Box::new(read) as ensemblr_client::Reader,
                Box::new(write) as ensemblr_client::Writer,
            ))
        })
    }

    fn describe(&self) -> String {
        format!("forwarded {}", self.socket.display())
    }
}

/// One Environment: its own temp places, its daemon on the fake Harness,
/// its Project, and a client.
struct Env {
    fixture: Fixture,
    daemon: Daemon,
    client: Client,
    project: ProjectId,
}

fn config(fixture: &Fixture) -> Config {
    let scripts = ensemblr_fake_harness::load_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts"),
    )
    .unwrap();
    Config {
        fake: Some(FakeConfig {
            rate: 50.0,
            ..FakeConfig::new(scripts)
        }),
        ..fixture.config()
    }
}

/// The first Environment, reached on its socket; `forwarded` reaches the
/// second as the SSH route would.
async fn env(forwarded: bool) -> Env {
    let fixture = Fixture::new();
    let daemon = Daemon::start(config(&fixture)).await.unwrap();
    let client = if forwarded {
        let route = Arc::new(Forwarded {
            socket: daemon.socket().to_owned(),
        });
        Client::dial(route, "across test").await.unwrap()
    } else {
        Client::connect(daemon.socket(), "across test")
            .await
            .unwrap()
    };
    let project = client.add_project(&fixture.root).await.unwrap().id;
    Env {
        fixture,
        daemon,
        client,
        project,
    }
}

async fn pair() -> (Env, Env) {
    (env(false).await, env(true).await)
}

fn new_workspace(project: ProjectId) -> NewWorkspace {
    NewWorkspace {
        id: None,
        project,
        source: SourceRequest::DefaultBranch,
        base: None,
        name: None,
        prompt: None,
    }
}

async fn live(client: &Client) -> Vec<WorkspaceId> {
    client
        .list_workspaces(None, false)
        .await
        .unwrap()
        .into_iter()
        .map(|summary| summary.id)
        .collect()
}

#[tokio::test]
async fn switching_an_untouched_workspace_leaves_exactly_one_on_the_environment_picked() {
    let (first, second) = pair().await;
    let made = first
        .client
        .create_workspace(new_workspace(first.project))
        .await
        .unwrap()
        .summary;

    let moved = across::recreate_on(
        &first.client,
        made.id,
        &second.client,
        new_workspace(second.project),
    )
    .await
    .unwrap();

    assert!(live(&first.client).await.is_empty());
    assert_eq!(live(&second.client).await, vec![moved.id]);
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

#[tokio::test]
async fn switching_refuses_once_a_message_was_sent() {
    let (first, second) = pair().await;
    let made = first
        .client
        .create_workspace(new_workspace(first.project))
        .await
        .unwrap()
        .summary;
    first
        .client
        .start_session(made.id, "fake/e2e", "go")
        .await
        .unwrap();

    let refused = across::recreate_on(
        &first.client,
        made.id,
        &second.client,
        new_workspace(second.project),
    )
    .await;

    assert!(matches!(refused, Err(AcrossError::Touched)), "{refused:?}");
    assert_eq!(live(&first.client).await, vec![made.id]);
    assert!(live(&second.client).await.is_empty());
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

#[tokio::test]
async fn a_switch_that_fails_halfway_leaves_the_original_as_it_was() {
    let (first, second) = pair().await;
    let made = first
        .client
        .create_workspace(new_workspace(first.project))
        .await
        .unwrap()
        .summary;

    // The target knows no such Project, so creating there fails.
    let failed = across::recreate_on(
        &first.client,
        made.id,
        &second.client,
        new_workspace(ProjectId::from_uuid(uuid::Uuid::nil())),
    )
    .await;

    assert!(matches!(failed, Err(AcrossError::Client(_))), "{failed:?}");
    // Setup may have moved its state on since `made`, so compare what names it.
    let kept = first.client.list_workspaces(None, false).await.unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!((kept[0].id, &kept[0].branch), (made.id, &made.branch));
    assert_eq!(kept[0].lifecycle, made.lifecycle);
    assert!(live(&second.client).await.is_empty());
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

#[tokio::test]
async fn ensure_project_clones_a_missing_project_with_progress() {
    let first = env(false).await;
    // The second daemon has no Project; the fake `gh` clones `octocat/demo`
    // from the fixture's bare origin.
    let fixture = Fixture::new();
    let daemon = Daemon::start(config(&fixture)).await.unwrap();
    let client = Client::connect(daemon.socket(), "across test")
        .await
        .unwrap();
    assert!(client.list_projects().await.unwrap().is_empty());

    let mut lines = Vec::new();
    let project = across::ensure_project(&client, "github.com/octocat/demo", "octocat/demo", |l| {
        lines.push(l);
    })
    .await
    .unwrap();

    assert!(project.cloned);
    assert!(!lines.is_empty());
    assert_eq!(client.list_projects().await.unwrap().len(), 1);
    let none = across::ensure_project(&client, "github.com/x/y", "", |_| {}).await;
    assert!(matches!(none, Err(AcrossError::NoRemote)), "{none:?}");
    first.daemon.shutdown().await;
    daemon.shutdown().await;
}

#[tokio::test]
async fn copy_settings_carries_only_what_the_user_set() {
    let (first, second) = pair().await;
    let set = |id, value| ConfigChange {
        id,
        value: Some(value),
    };
    first
        .client
        .patch_config(vec![
            set(SettingId::Language, json!("el")),
            // Machine-bound: stays where it was set.
            set(SettingId::Theme, json!("light")),
        ])
        .await
        .unwrap();

    let copied = across::copy_settings(&first.client, &second.client)
        .await
        .unwrap();

    assert_eq!(copied.count, 1);
    let snapshot = second.client.subscribe_config().await.unwrap();
    assert_eq!(snapshot.current().revision, copied.revision);
    let value = |id| {
        snapshot
            .current()
            .values
            .iter()
            .find(|v| v.id == id)
            .map(|v| v.value.clone())
    };
    assert_eq!(value(SettingId::Language), Some(json!("el")));
    assert_ne!(value(SettingId::Theme), Some(json!("light")));
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

/// Waits for part B2b's daemon half: `ExportSignIn` and `ImportGhToken`
/// answer `Unsupported` until it lands.
#[tokio::test]
#[ignore = "waits for B2b: ExportSignIn and ImportGhToken in the daemon"]
async fn copy_gh_gives_the_target_the_sources_token() {
    let (first, second) = pair().await;
    across::copy_gh(&first.client, &second.client)
        .await
        .unwrap();
    // The fake `gh`'s log on the target shows `auth login --with-token`.
    let calls = std::fs::read_to_string(second.fixture.gh.join("log")).unwrap();
    assert!(calls.contains("auth login"), "{calls}");
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

#[tokio::test]
#[ignore = "waits for B2b: ExportSignIn in the daemon, and ensemblr-infisical's fake wired in"]
async fn copy_infisical_adds_the_account() {
    // Sign an account in on the first daemon against `FakeInfisical`
    // (tests/integrations_infisical.rs shows how), then
    // `across::copy_infisical(&first.client, account, &second.client)`, and
    // the second's `infisical_accounts()` lists it.
    panic!("not written until B2b's daemon half lands");
}
