//! `ensemblr_client::across` against two real daemons (phase 19 part B4):
//! the picker's switch, cloning a Project that isn't there, copying
//! settings and copying a sign-in. The second daemon is reached through a
//! forwarded socket, so the client never touches its socket itself, as it
//! won't over SSH.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use crate::support;
use crate::support::PATIENCE;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::support::Fixture;
use ensemblr_client::across::{self, AcrossError};
use ensemblr_client::{Client, Dial, DialError, Dialing};
use ensemblr_core::ProjectId;
use ensemblr_core::WorkspaceId;
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::integrations::{
    IssueState, LinearAccountId, LinearIssueId, LinearOrganizationId, TrackerIssue, TrackerKey,
};
use ensemblr_daemon::{Config, Daemon, IntegrationsConfig, StoreChoice};
use ensemblr_fake_harness::FakeConfig;
use ensemblr_infisical::fake::FakeInfisical;
use ensemblr_linear::fake::{FakeLinear, Organization};
use ensemblr_protocol::{NewWorkspace, SecretValue, SourceRequest};
use serde_json::json;
use tokio::io::AsyncWriteExt as _;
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

    assert_eq!(live(&first.client).await, Vec::new());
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
    assert_eq!(live(&second.client).await, Vec::new());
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
    assert_eq!(live(&second.client).await, Vec::new());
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
    assert_eq!(client.list_projects().await.unwrap(), Vec::new());

    let mut lines = Vec::new();
    let project = across::ensure_project(&client, "github.com/octocat/demo", "octocat/demo", |l| {
        lines.push(l);
    })
    .await
    .unwrap();

    assert!(project.cloned);
    assert_ne!(lines.len(), 0);
    assert_eq!(client.list_projects().await.unwrap().len(), 1);
    let none = across::ensure_project(&client, "github.com/x/y", "", |_| {}).await;
    assert!(matches!(none, Err(AcrossError::NoRemote)), "{none:?}");
    first.daemon.shutdown().await;
    daemon.shutdown().await;
}

#[tokio::test]
async fn ensure_project_adopts_a_checkout_in_the_target_environment() {
    let first = env(false).await;
    support::git(
        &first.fixture.root,
        &[
            "remote",
            "set-url",
            "origin",
            "https://github.com/octocat/demo",
        ],
    );
    let projects = first.client.list_projects().await.unwrap();
    let [source] = projects.as_slice() else {
        panic!("{projects:?}");
    };

    let fixture = Fixture::new();
    let destination = fixture.places.repos().join("demo");
    std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
    std::fs::rename(&fixture.root, &destination).unwrap();
    support::git(
        &destination,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:octocat/demo.git",
        ],
    );
    let daemon = Daemon::start(config(&fixture)).await.unwrap();
    let route = Arc::new(Forwarded {
        socket: daemon.socket().to_owned(),
    });
    let target = Client::dial(route, "across adoption test").await.unwrap();
    assert_eq!(target.list_projects().await.unwrap(), Vec::new());

    let project = across::ensure_project(
        &target,
        source.origin.as_deref().unwrap(),
        source.origin_url.as_deref().unwrap(),
        |_| panic!("adoption should not run a clone"),
    )
    .await
    .unwrap();

    assert!(!project.cloned);
    assert_eq!(project.path, destination.canonicalize().unwrap());
    assert_eq!(target.list_projects().await.unwrap(), vec![project]);
    first.daemon.shutdown().await;
    daemon.shutdown().await;
}

/// The theme is bound to its Machine, so it stays where it was set.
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
            set(SettingId::Theme, json!("light")),
        ])
        .await
        .unwrap();

    let copied = across::copy_settings(&first.client, &second.client)
        .await
        .unwrap();

    assert_eq!(copied.count, 1);
    let snapshot = second.client.subscribe_config().await.unwrap();
    let value = |id| {
        snapshot
            .start()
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

#[tokio::test]
async fn copy_gh_gives_the_target_the_sources_token() {
    let (first, second) = pair().await;
    // The fake `gh` prints `token` for `auth token` and keeps what
    // `auth login --with-token` reads there.
    std::fs::write(first.fixture.gh.join("token"), "ghp_first_machine\n").unwrap();
    assert!(!second.fixture.gh.join("token").exists());

    across::copy_gh(&first.client, &second.client)
        .await
        .unwrap();

    let given = std::fs::read_to_string(second.fixture.gh.join("token")).unwrap();
    assert_eq!(given.trim(), "ghp_first_machine");
    let calls = std::fs::read_to_string(second.fixture.gh.join("log")).unwrap();
    assert!(calls.contains("auth login"), "{calls}");
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

#[tokio::test]
async fn copy_infisical_adds_the_account() {
    const CLIENT_ID: &str = "machine-one";
    const CLIENT_SECRET: &str = "client-secret-one-0d2c";
    let (first, second) = pair().await;
    let fake = FakeInfisical::start().await.unwrap();
    fake.identity(CLIENT_ID, CLIENT_SECRET);
    let info = first
        .client
        .add_infisical_account(
            Some("Web".to_owned()),
            fake.url(),
            CLIENT_ID.to_owned(),
            SecretValue::new(CLIENT_SECRET.to_owned()),
        )
        .await
        .unwrap();
    let account = info.infisical[0].id;
    assert_eq!(
        second.client.infisical_accounts().await.unwrap(),
        Vec::new()
    );

    across::copy_infisical(&first.client, account, &second.client)
        .await
        .unwrap();

    // The target adds an account only after logging in with the secret.
    let copied = second.client.infisical_accounts().await.unwrap();
    assert_eq!(copied.len(), 1);
    assert_eq!(
        (copied[0].label.as_str(), copied[0].client_id.as_str()),
        ("Web", CLIENT_ID)
    );
    assert_eq!(copied[0].site_url, fake.url());
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

/// Holds the picker's final delete while another connection starts a Session.
struct PausedDelete {
    socket: PathBuf,
    reached: Arc<tokio::sync::Notify>,
    release: Arc<tokio::sync::Notify>,
}

impl Dial for PausedDelete {
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            use ensemblr_protocol::frame::{read_message, write_message};
            use ensemblr_protocol::{ClientFrame, Request};
            let stream =
                UnixStream::connect(&self.socket)
                    .await
                    .map_err(|source| DialError::Socket {
                        socket: self.socket.clone(),
                        source,
                    })?;
            let (mut remote_in, mut remote_out) = stream.into_split();
            let (near, far) = tokio::io::duplex(64 * 1024);
            let (mut far_in, mut far_out) = tokio::io::split(far);
            let reached = Arc::clone(&self.reached);
            let release = Arc::clone(&self.release);
            tokio::spawn(async move {
                let Some(hello) = read_message::<serde_json::Value, _>(&mut far_in)
                    .await
                    .unwrap()
                else {
                    return;
                };
                write_message(&mut remote_out, &hello).await.unwrap();
                while let Ok(Some(frame)) = read_message::<ClientFrame, _>(&mut far_in).await {
                    if matches!(frame.request, Request::DeleteUntouchedWorkspace { .. }) {
                        reached.notify_one();
                        release.notified().await;
                    }
                    if write_message(&mut remote_out, &frame).await.is_err() {
                        break;
                    }
                }
            });
            tokio::spawn(async move {
                let _ = tokio::io::copy(&mut remote_in, &mut far_out).await;
            });
            let (read, write) = tokio::io::split(near);
            Ok((
                Box::new(read) as ensemblr_client::Reader,
                Box::new(write) as ensemblr_client::Writer,
            ))
        })
    }
    fn describe(&self) -> String {
        "paused picker delete".to_owned()
    }
}

#[tokio::test]
async fn a_session_arriving_between_the_picker_check_and_delete_is_kept() {
    let (first, second) = pair().await;
    let made = first
        .client
        .create_workspace(new_workspace(first.project))
        .await
        .unwrap()
        .summary;
    let reached = Arc::new(tokio::sync::Notify::new());
    let release = Arc::new(tokio::sync::Notify::new());
    let from = Client::dial(
        Arc::new(PausedDelete {
            socket: first.daemon.socket().to_owned(),
            reached: Arc::clone(&reached),
            release: Arc::clone(&release),
        }),
        "picker-race",
    )
    .await
    .unwrap();
    let target = second.client.clone();
    let new = new_workspace(second.project);
    let switching =
        tokio::spawn(async move { across::recreate_on(&from, made.id, &target, new).await });
    tokio::time::timeout(PATIENCE, reached.notified())
        .await
        .unwrap();
    first
        .client
        .start_session(made.id, "fake/e2e", "keep my Session")
        .await
        .unwrap();
    release.notify_one();
    let refused = switching.await.unwrap();
    assert!(matches!(refused, Err(AcrossError::Touched)), "{refused:?}");
    assert_eq!(live(&first.client).await, [made.id]);
    assert_eq!(live(&second.client).await, Vec::new());
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

/// Passes the picker's final delete to the daemon at `socket`, then hangs up
/// instead of delivering the answer.
struct LostReply {
    socket: PathBuf,
}

impl Dial for LostReply {
    /// Returns the two ends of a forwarded connection that ends where the
    /// delete's answer would arrive.
    fn dial(&self) -> Dialing<'_> {
        Box::pin(async move {
            use ensemblr_protocol::frame::{read_message, write_message};
            use ensemblr_protocol::{ClientFrame, Request, ServerFrame};
            let stream =
                UnixStream::connect(&self.socket)
                    .await
                    .map_err(|source| DialError::Socket {
                        socket: self.socket.clone(),
                        source,
                    })?;
            let (mut remote_in, mut remote_out) = stream.into_split();
            let (near, far) = tokio::io::duplex(64 * 1024);
            let (mut far_in, mut far_out) = tokio::io::split(far);
            let (asked, mut delete) = tokio::sync::watch::channel(None);
            tokio::spawn(async move {
                let Some(hello) = read_message::<serde_json::Value, _>(&mut far_in)
                    .await
                    .unwrap()
                else {
                    return;
                };
                write_message(&mut remote_out, &hello).await.unwrap();
                while let Ok(Some(frame)) = read_message::<ClientFrame, _>(&mut far_in).await {
                    if matches!(frame.request, Request::DeleteUntouchedWorkspace { .. }) {
                        asked.send_replace(Some(frame.id));
                    }
                    if write_message(&mut remote_out, &frame).await.is_err() {
                        break;
                    }
                }
            });
            tokio::spawn(async move {
                while let Ok(Some(frame)) =
                    read_message::<serde_json::Value, _>(&mut remote_in).await
                {
                    let lost = *delete.borrow_and_update();
                    let answers_delete = matches!(
                        serde_json::from_value::<ServerFrame>(frame.clone()),
                        Ok(ServerFrame::Response { id, .. }) if Some(id) == lost
                    );
                    if answers_delete || write_message(&mut far_out, &frame).await.is_err() {
                        break;
                    }
                }
                drop(far_out.shutdown().await);
            });
            let (read, write) = tokio::io::split(near);
            Ok((
                Box::new(read) as ensemblr_client::Reader,
                Box::new(write) as ensemblr_client::Writer,
            ))
        })
    }
    /// Names the route in errors.
    fn describe(&self) -> String {
        "lost picker reply".to_owned()
    }
}

#[tokio::test]
async fn a_switch_whose_delete_reply_is_lost_keeps_the_new_workspace() {
    let (first, second) = pair().await;
    let made = first
        .client
        .create_workspace(new_workspace(first.project))
        .await
        .unwrap()
        .summary;
    let from = Client::dial(
        Arc::new(LostReply {
            socket: first.daemon.socket().to_owned(),
        }),
        "picker-lost-reply",
    )
    .await
    .unwrap();

    let lost = across::recreate_on(
        &from,
        made.id,
        &second.client,
        new_workspace(second.project),
    )
    .await;

    assert!(matches!(lost, Err(AcrossError::Client(_))), "{lost:?}");
    assert_eq!(live(&first.client).await, Vec::new());
    assert_eq!(live(&second.client).await.len(), 1);
    first.daemon.shutdown().await;
    second.daemon.shutdown().await;
}

/// Returns a destination daemon signed in to the fake Linear's organization
/// `org-a`, a client of it and that account.
async fn linear_destination() -> (FakeLinear, Fixture, Daemon, Client, LinearAccountId) {
    let fake = FakeLinear::start().await.unwrap();
    fake.seed(Organization {
        id: "org-a".to_owned(),
        name: "Acme".to_owned(),
        url_key: "acme".to_owned(),
        viewer: ("org-a-viewer".to_owned(), "Ada".to_owned()),
        teams: Vec::new(),
        issues: Vec::new(),
    });
    let fixture = Fixture::new();
    let daemon = Daemon::start(Config {
        integrations: IntegrationsConfig {
            kaneo: ensemblr_kaneo::Endpoints::cloud(),
            linear: Some(fake.endpoints()),
            secret_store: StoreChoice::Memory,
        },
        ..fixture.config()
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "issue source test")
        .await
        .unwrap();
    fake.sign_in_to("org-a");
    let started = client.linear_sign_in().await.unwrap();
    let (signed, _) = tokio::join!(
        client.await_linear_sign_in(started.attempt),
        fake.browse(&started.url)
    );
    let account = signed.unwrap().id;
    (fake, fixture, daemon, client, account)
}

/// Returns an issue of `key` as another Machine listed it, through an account
/// id that means nothing here.
fn listed_elsewhere(key: TrackerKey) -> TrackerIssue {
    let foreign: LinearAccountId = "00000000-0000-0000-0000-0000000000ff".parse().unwrap();
    TrackerIssue {
        key,
        identifier: "ENG-1".to_owned(),
        title: "Fix it".to_owned(),
        url: "https://linear.app/acme/issue/ENG-1".to_owned(),
        container: None,
        project_name: None,
        priority: 0,
        state: IssueState::Unstarted,
        state_name: String::new(),
        assignee: None,
        viewer: None,
        owner: None,
        account: Some(foreign.into()),
        takers: Vec::new(),
        updated_at: "2026-10-20T00:00:00Z".to_owned(),
    }
}

/// Returns a Linear issue's key in `organization`.
fn linear_key(organization: &str) -> TrackerKey {
    TrackerKey::Linear {
        organization: LinearOrganizationId::new(organization),
        issue: LinearIssueId::new("a-1"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_source_names_the_destinations_account() {
    let (_fake, _fixture, daemon, client, account) = linear_destination().await;

    let source = across::issue_source(&client, &listed_elsewhere(linear_key("org-a")))
        .await
        .unwrap();
    assert_eq!(
        source,
        Some(SourceRequest::LinearIssue {
            account,
            issue: LinearIssueId::new("a-1"),
        })
    );
    let github = across::issue_source(
        &client,
        &listed_elsewhere(TrackerKey::Github {
            repo: "octocat/demo".to_owned(),
            number: 7,
        }),
    )
    .await
    .unwrap();
    assert_eq!(
        github,
        Some(SourceRequest::Issue {
            repo: Some("octocat/demo".to_owned()),
            number: 7,
        })
    );
    daemon.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn issue_source_refuses_when_not_signed_in() {
    let (_fake, _fixture, daemon, client, _) = linear_destination().await;

    let source = across::issue_source(&client, &listed_elsewhere(linear_key("org-b")))
        .await
        .unwrap();
    assert_eq!(source, None);
    daemon.shutdown().await;
}
