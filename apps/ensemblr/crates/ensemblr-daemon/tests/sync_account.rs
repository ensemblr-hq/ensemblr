//! Phase 16, Builder A: Ensemblr's daemons on a Sync server from
//! `ensemblr-server`, started in this process on loopback, each daemon in
//! a temporary directory of its own. Signing in to a new Account and to one
//! that exists (its Recovery key), the Account file, a second Ensemblr
//! Machine pulling the first's Workspace while a Concierge Machine of the
//! same Account pulls nothing, a server too old to keep the apps apart, and
//! a clock ahead of the server's.

#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_core::{EmailAddress, MachineId};
use ensemblr_crypto::RecoveryKey;
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{
    Failure, MachineApp, Request, Response, SourceRequest, SyncFailure, SyncOverview, SyncRequest,
    SyncResponse, SyncStatus, WorkspaceSummary,
};
use ensemblr_server::testing::OffsetClock;
use ensemblr_server::{Clock, Config, Mailer, RecordingMailer, RunningServer, SystemClock};
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::{App, AppSignIn, PullRequest, SignInRequest};
use support::{Fixture, add_project, create, new_workspace};
use tempfile::TempDir;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const ADA: &str = "ada@example.com";

/// A Sync server on loopback with its database in a directory of its own.
struct Server {
    running: RunningServer,
    mailer: Arc<RecordingMailer>,
    _dir: TempDir,
}

impl Server {
    async fn start(clock: Arc<dyn Clock>) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            database: dir.path().join("server.db"),
            push_interval: Duration::from_millis(200),
            ..Config::default()
        };
        let mailer = Arc::new(RecordingMailer::new());
        let running = ensemblr_server::start_with_clock(
            config,
            Arc::clone(&mailer) as Arc<dyn Mailer>,
            clock,
        )
        .await
        .unwrap();
        Self {
            running,
            mailer,
            _dir: dir,
        }
    }

    fn address(&self) -> String {
        format!("http://{}", self.running.local_addr())
    }

    fn code(&self, email: &str) -> String {
        self.mailer
            .last_code(&EmailAddress::parse(email).unwrap())
            .unwrap()
            .as_str()
            .to_owned()
    }
}

fn ada() -> EmailAddress {
    EmailAddress::parse(ADA).unwrap()
}

async fn sync(daemon: &InProcess, request: SyncRequest) -> Result<SyncResponse, Failure> {
    match daemon.request(Request::Sync(request)).await? {
        Response::Sync(answer) => Ok(answer),
        other => panic!("a sync request answered {other:?}"),
    }
}

async fn ask_code(daemon: &InProcess, server: &Server) {
    let sent = sync(
        daemon,
        SyncRequest::RequestSignInCode {
            server: server.address(),
            email: ada(),
        },
    )
    .await;
    assert_eq!(sent, Ok(SyncResponse::CodeSent));
}

async fn try_sign_in(
    daemon: &InProcess,
    server: &Server,
    recovery_key: Option<String>,
) -> Result<SyncResponse, Failure> {
    sync(
        daemon,
        SyncRequest::SignIn {
            server: server.address(),
            email: ada(),
            code: server.code(ADA),
            recovery_key,
        },
    )
    .await
}

/// Signs `daemon` in to Ada's Account: a new one when `recovery_key` is
/// `None`. The Recovery key it showed, if it showed one.
async fn sign_in(
    daemon: &InProcess,
    server: &Server,
    recovery_key: Option<String>,
) -> Option<String> {
    ask_code(daemon, server).await;
    match try_sign_in(daemon, server, recovery_key).await {
        Ok(SyncResponse::SignedIn { recovery_key, .. }) => recovery_key,
        other => panic!("SignIn answered {other:?}"),
    }
}

/// Where sync stands after a round.
async fn sync_now(daemon: &InProcess) -> SyncOverview {
    match sync(daemon, SyncRequest::SyncNow).await {
        Ok(SyncResponse::Overview { overview }) => overview,
        other => panic!("SyncNow answered {other:?}"),
    }
}

async fn overview_now(daemon: &InProcess) -> SyncOverview {
    match sync(daemon, SyncRequest::Overview).await {
        Ok(SyncResponse::Overview { overview }) => overview,
        other => panic!("Overview answered {other:?}"),
    }
}

async fn wait_for_status(daemon: &InProcess, expected: SyncStatus) {
    timeout(Duration::from_secs(3), async {
        loop {
            if overview_now(daemon).await.status == expected {
                return;
            }
            sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {expected:?}"));
}

/// A Workspace of `fixture`'s Project, made on `daemon`.
async fn workspace(daemon: &InProcess, fixture: &Fixture) -> WorkspaceSummary {
    let project = add_project(daemon, &fixture.root).await;
    create(
        daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap()
    .0
}

/// The names of the Workspaces `overview` lists with no worktree here.
fn remote_names(overview: &SyncOverview) -> Vec<String> {
    overview
        .workspaces
        .iter()
        .filter_map(|view| view.remote.as_ref())
        .map(|remote| remote.name.to_string())
        .collect()
}

fn account_file(fixture: &Fixture) -> PathBuf {
    fixture.places.data_dir.join("account.json")
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_account_shows_its_recovery_key_once_and_signs_back_in_as_the_daemon_starts() {
    let server = Server::start(Arc::new(SystemClock)).await;
    let fixture = Fixture::new();
    let daemon = fixture.open();

    ask_code(&daemon, &server).await;
    let signed_in = try_sign_in(&daemon, &server, None).await;

    let Ok(SyncResponse::SignedIn {
        account,
        recovery_key: Some(recovery_key),
    }) = signed_in
    else {
        panic!("SignIn answered {signed_in:?}");
    };
    RecoveryKey::parse(&recovery_key).unwrap();
    assert_eq!(account.email, ada());
    assert_eq!(account.machines.len(), 1);
    assert_eq!(account.machines[0].id, account.this_machine);
    assert_eq!(account.machines[0].app, MachineApp::Ensemblr);
    assert!(account.machines[0].name.ends_with("(Ensemblr)"));
    let mode = std::fs::metadata(account_file(&fixture))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(
        sync(
            &daemon,
            SyncRequest::RequestSignInCode {
                server: server.address(),
                email: ada(),
            }
        )
        .await,
        Err(Failure::Sync(SyncFailure::AlreadySignedIn))
    );
    assert!(matches!(
        sync_now(&daemon).await.status,
        SyncStatus::Synced { .. }
    ));

    // The daemon starts again signed in, the Recovery key not shown again.
    daemon.close();
    let daemon = fixture.open();
    let overview = sync_now(&daemon).await;
    assert!(
        matches!(overview.status, SyncStatus::Synced { .. }),
        "{overview:?}"
    );
    assert_eq!(overview.account.unwrap().fingerprint, account.fingerprint);

    // The Account's last Machine signing out deletes it.
    let signed_out = sync(
        &daemon,
        SyncRequest::SignOut {
            this_machine_only: false,
        },
    )
    .await;
    assert_eq!(
        signed_out,
        Ok(SyncResponse::SignedOut {
            account_deleted: true
        })
    );
    assert!(!account_file(&fixture).exists());
    assert_eq!(sync_now(&daemon).await.status, SyncStatus::SignedOut);
    daemon.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_that_exists_takes_its_recovery_key_and_refuses_a_wrong_one() {
    let server = Server::start(Arc::new(SystemClock)).await;
    let (first, second) = (Fixture::new(), Fixture::new());
    let (mac, desk) = (first.open(), second.open());
    let recovery_key = sign_in(&mac, &server, None).await.unwrap();

    ask_code(&desk, &server).await;
    let without = try_sign_in(&desk, &server, None).await;
    let wrong = RecoveryKey::generate().unwrap().to_string();
    let with_wrong = try_sign_in(&desk, &server, Some(wrong)).await;

    assert_eq!(without, Err(Failure::Sync(SyncFailure::RecoveryKeyNeeded)));
    assert_eq!(
        with_wrong,
        Err(Failure::Sync(SyncFailure::RecoveryKeyWrong))
    );
    assert_eq!(sync_now(&desk).await.status, SyncStatus::SignedOut);
    assert!(!account_file(&second).exists());
    let shown = sign_in(&desk, &server, Some(recovery_key)).await;
    assert_eq!(shown, None);
    let (mac_view, desk_view) = (sync_now(&mac).await, sync_now(&desk).await);
    let (mac_account, desk_account) = (mac_view.account.unwrap(), desk_view.account.unwrap());
    assert_eq!(mac_account.fingerprint, desk_account.fingerprint);
    assert_eq!(desk_account.machines.len(), 2);
    mac.close();
    desk.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn another_machine_signing_out_this_one_is_reported_as_elsewhere() {
    let server = Server::start(Arc::new(SystemClock)).await;
    let fixture = Fixture::new();
    let daemon = fixture.open();
    sign_in(&daemon, &server, None).await;
    let this_machine = sync_now(&daemon).await.account.unwrap().this_machine;

    let client = SyncClient::new(ServerAddress::parse(&server.address()).unwrap());
    client.request_code(&ada()).await.unwrap();
    let other = client
        .sign_in_as(&AppSignIn {
            request: SignInRequest {
                email: ada(),
                code: ensemblr_base::SignInCode::parse(&server.code(ADA)).unwrap(),
                machine: MachineId::from_uuid(Uuid::from_u128(0x000f_f1ce)),
                machine_name: "Other Ensemblr Machine".to_owned(),
                new_account_keys: None,
            },
            app: App::Ensemblr,
        })
        .await
        .unwrap();

    assert!(
        !client
            .sign_out_machine(&other.token, this_machine)
            .await
            .unwrap()
    );
    wait_for_status(&daemon, SyncStatus::SignedOutElsewhere).await;
    assert!(!account_file(&fixture).exists());
    daemon.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_ensemblr_machine_pulls_the_firsts_workspace_and_a_concierge_machine_none() {
    let server = Server::start(Arc::new(SystemClock)).await;
    let (first, second) = (Fixture::new(), Fixture::new());
    let (mac, desk) = (first.open(), second.open());
    let recovery_key = sign_in(&mac, &server, None).await.unwrap();
    sign_in(&desk, &server, Some(recovery_key)).await;

    let made = workspace(&mac, &first).await;
    sync_now(&mac).await;
    let overview = sync_now(&desk).await;

    assert_eq!(remote_names(&overview), [made.name.to_string()]);
    let remote = overview.workspaces[0].remote.as_ref().unwrap();
    assert_eq!(
        (remote.project, &remote.branch),
        (made.project, &made.branch)
    );
    // A Concierge Machine of the same Account is sent none of it.
    let client = SyncClient::new(ServerAddress::parse(&server.address()).unwrap());
    client.request_code(&ada()).await.unwrap();
    let concierge = client
        .sign_in(&SignInRequest {
            email: ada(),
            code: ensemblr_base::SignInCode::parse(&server.code(ADA)).unwrap(),
            machine: MachineId::from_uuid(Uuid::from_u128(0xc0c1)),
            machine_name: "laptop".to_owned(),
            new_account_keys: None,
        })
        .await
        .unwrap();
    let pulled = client
        .pull(
            &concierge.token,
            &PullRequest {
                holds: Vec::new(),
                shared_applied: None,
                removed_after: None,
            },
        )
        .await
        .unwrap();
    assert!(pulled.events.is_empty(), "{pulled:?}");
    // And Ensemblr's Machines list it with its app.
    let listed = sync_now(&desk).await.account.unwrap().machines;
    assert_eq!(listed.len(), 3);
    assert_eq!(
        listed
            .iter()
            .filter(|machine| machine.app == MachineApp::Concierge)
            .count(),
        1
    );
    mac.close();
    desk.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_doesnt_keep_the_apps_apart_is_too_old() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    // A 0.1 server says what it is and nothing of apps.
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut request = [0_u8; 4096];
            let _ = stream.read(&mut request).await;
            let body = r#"{"api":1,"version":"0.1.0","max_file":104857600}"#;
            let answer = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    let fixture = Fixture::new();
    let daemon = fixture.open();

    let refused = sync(
        &daemon,
        SyncRequest::RequestSignInCode {
            server: address,
            email: ada(),
        },
    )
    .await;

    assert_eq!(refused, Err(Failure::Sync(SyncFailure::ServerTooOld)));
    daemon.close();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_whose_clock_is_ahead_of_the_servers_sends_nothing_and_still_receives() {
    let clock = Arc::new(OffsetClock::default());
    let server = Server::start(Arc::clone(&clock) as Arc<dyn Clock>).await;
    let (first, second) = (Fixture::new(), Fixture::new());
    let (mac, desk) = (first.open(), second.open());
    let recovery_key = sign_in(&mac, &server, None).await.unwrap();
    sign_in(&desk, &server, Some(recovery_key)).await;
    sync_now(&mac).await;
    sync_now(&desk).await;

    // The server falls an hour behind: the Mac's new Workspace can't go
    // up.
    clock.set_offset(-3600);
    let kept = workspace(&mac, &first).await;
    assert_eq!(sync_now(&mac).await.status, SyncStatus::ClockAhead);
    // The desk's goes up while the server's clock is right again, with the
    // Mac asleep: awake, the desk's push would start a round of the Mac's
    // that sends its Workspace while the clock is right...
    mac.close();
    clock.set_offset(0);
    let sent = workspace(&desk, &second).await;
    assert!(matches!(
        sync_now(&desk).await.status,
        SyncStatus::Synced { .. }
    ));
    // ...and reaches the Mac once it is behind again.
    clock.set_offset(-3600);
    let mac = first.open();
    let overview = sync_now(&mac).await;

    assert_eq!(overview.status, SyncStatus::ClockAhead);
    assert_eq!(remote_names(&overview), [sent.name.to_string()]);
    assert!(!remote_names(&sync_now(&desk).await).contains(&kept.name.to_string()));
    mac.close();
    desk.close();
}
