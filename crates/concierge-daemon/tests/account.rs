//! Accounts on a Sync server (ADR 0065): two daemons with their own data
//! directories sign in to one `concierge-server` on loopback, through
//! `concierge-client`, with the codes its recording mailer keeps.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use concierge_client::{AccountStatus, Client, ClientError, FailureKind, SignedInAccount};
use concierge_core::{EmailAddress, MachineId};
use concierge_server::{AccountsConfig, Config, Mailer, RecordingMailer, RunningServer};
use support::{Harness, PATIENCE};
use tempfile::TempDir;
use tokio::time::{Instant, sleep};

const ADA: &str = "ada@example.com";

/// What signing a Machine out from elsewhere leaves.
const SIGNED_OUT_ELSEWHERE: &str = "This Machine was signed out by another of the Account's \
    Machines or by the Sync server's operator.";

/// A Sync server on loopback, with its database in a directory of its own.
struct Server {
    running: RunningServer,
    mailer: Arc<RecordingMailer>,
    _directory: TempDir,
}

impl Server {
    async fn start(accounts: AccountsConfig) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let config = Config {
            listen: "127.0.0.1:0".parse().unwrap(),
            database: directory.path().join("server.db"),
            accounts,
            push_interval: Duration::from_millis(200),
            ..Config::default()
        };
        let mailer = Arc::new(RecordingMailer::new());
        let running = concierge_server::start(config, Arc::clone(&mailer) as Arc<dyn Mailer>)
            .await
            .unwrap();
        Self {
            running,
            mailer,
            _directory: directory,
        }
    }

    fn address(&self) -> String {
        format!("http://{}", self.running.local_addr())
    }

    /// The last code mailed to `email`.
    fn code(&self, email: &str) -> String {
        self.mailer
            .last_code(&EmailAddress::parse(email).unwrap())
            .unwrap()
            .as_str()
            .to_owned()
    }

    /// Signs the daemon behind `client` in as `email`.
    async fn sign_in(&self, client: &Client, email: &str) -> SignedInAccount {
        let sent = client
            .send_account_code(self.address(), email.to_owned())
            .await
            .unwrap();
        assert!(matches!(sent, AccountStatus::CodeSent(_)), "{sent:?}");
        match client.sign_in_account(self.code(email)).await.unwrap() {
            AccountStatus::SignedIn(account) => account,
            other => panic!("not signed in: {other:?}"),
        }
    }
}

fn open() -> AccountsConfig {
    AccountsConfig::default()
}

/// The message of a refusal from the daemon of `kind`.
fn refused(error: ClientError, kind: FailureKind) -> String {
    match error {
        ClientError::Daemon(failure) if failure.kind == kind => failure.message,
        other => panic!("not a {kind:?} refusal: {other:?}"),
    }
}

/// The id of the Machine the account lists as this one.
fn this(account: &SignedInAccount) -> MachineId {
    account
        .machines
        .iter()
        .find(|machine| machine.this)
        .unwrap()
        .id
}

/// Everything the test process logs, from the first call on.
fn log() -> Arc<Mutex<Vec<u8>>> {
    static LOG: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();
    Arc::clone(LOG.get_or_init(|| {
        let log = Arc::new(Mutex::new(Vec::new()));
        let writer = Arc::clone(&log);
        let subscriber = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || Shared(Arc::clone(&writer)))
            .finish();
        tracing::subscriber::set_global_default(subscriber).unwrap();
        log
    }))
}

/// A writer into the shared log.
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Whether `needle` is anywhere in the files under `directory`, other
/// than `account.json`.
fn found_in_files(directory: &std::path::Path, needle: &[u8]) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(directory).unwrap().filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            found.extend(found_in_files(&path, needle));
        } else if path.file_name().is_some_and(|name| name != "account.json")
            && fs::read(&path)
                .unwrap_or_default()
                .windows(needle.len())
                .any(|window| window == needle)
        {
            found.push(path.display().to_string());
        }
    }
    found
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_up_makes_the_account_and_keeps_the_token_to_this_machine() {
    let log = log();
    let server = Server::start(open()).await;
    let mut harness = Harness::start("");
    let client = harness.client().await;

    let sent = client
        .send_account_code(server.address(), "Ada@Example.com".to_owned())
        .await
        .unwrap();
    let AccountStatus::CodeSent(pending) = &sent else {
        panic!("{sent:?}");
    };
    assert!(pending.new_account);
    assert_eq!(pending.email, ADA);
    assert_eq!(pending.server, server.address());
    assert_eq!(client.account().await.unwrap(), sent);

    let account = match client.sign_in_account(server.code(ADA)).await.unwrap() {
        AccountStatus::SignedIn(account) => account,
        other => panic!("{other:?}"),
    };
    assert_eq!(account.email, ADA);
    assert_eq!(account.machines.len(), 1);
    assert!(account.machines[0].this);
    assert_eq!(account.problem, None);

    let file = harness.data().join("account.json");
    let mode = fs::metadata(&file).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let token = saved["token"].as_str().unwrap().to_owned();
    assert_ne!(token, "");

    // Still signed in after a restart, from the file.
    harness.stop().await;
    harness.restart();
    let client = harness.client().await;
    let AccountStatus::SignedIn(again) = client.account().await.unwrap() else {
        panic!("signed out after a restart");
    };
    assert_eq!(this(&again), this(&account));
    harness.stop().await;

    let logged = String::from_utf8_lossy(&log.lock().unwrap()).into_owned();
    assert!(logged.contains("signed in to an Account"), "{logged}");
    assert!(!logged.contains(&token), "the token reached the log");
    assert_eq!(
        found_in_files(&harness.data(), token.as_bytes()),
        Vec::<String>::new()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_outside_the_allowed_domains_is_refused() {
    let server = Server::start(AccountsConfig {
        allowed_domains: vec!["example.com".to_owned()],
        ..open()
    })
    .await;
    let harness = Harness::start("");
    let client = harness.client().await;

    let error = client
        .send_account_code(server.address(), "ada@elsewhere.org".to_owned())
        .await
        .unwrap_err();
    refused(error, FailureKind::SyncServer);
    assert_eq!(
        client.account().await.unwrap(),
        AccountStatus::SignedOut { notice: None }
    );
    server.sign_in(&client, ADA).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn closed_sign_ups_refuse_a_new_address() {
    let server = Server::start(AccountsConfig {
        sign_ups: false,
        ..open()
    })
    .await;
    let harness = Harness::start("");
    let client = harness.client().await;

    // The server may refuse the code, or the sign-in it would make an
    // Account with.
    let refusal = match client
        .send_account_code(server.address(), ADA.to_owned())
        .await
    {
        Err(error) => error,
        Ok(_) => client.sign_in_account(server.code(ADA)).await.unwrap_err(),
    };
    refused(refusal, FailureKind::SyncServer);
    assert!(!harness.data().join("account.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_code_waits_for_the_right_one_and_bad_input_is_refused() {
    let server = Server::start(open()).await;
    let harness = Harness::start("");
    let client = harness.client().await;

    let error = client
        .send_account_code("http://sync.example.com".to_owned(), ADA.to_owned())
        .await
        .unwrap_err();
    refused(error, FailureKind::InvalidRequest);
    let error = client
        .send_account_code(format!("{}/v1", server.address()), ADA.to_owned())
        .await
        .unwrap_err();
    refused(error, FailureKind::InvalidRequest);

    client
        .send_account_code(server.address(), ADA.to_owned())
        .await
        .unwrap();
    let error = client
        .sign_in_account("12345".to_owned())
        .await
        .unwrap_err();
    refused(error, FailureKind::InvalidRequest);
    let code = server.code(ADA);
    let wrong = if code == "000000" { "000001" } else { "000000" };
    let error = client.sign_in_account(wrong.to_owned()).await.unwrap_err();
    refused(error, FailureKind::WrongCode);
    assert!(matches!(
        client.account().await.unwrap(),
        AccountStatus::CodeSent(_)
    ));
    let signed_in = client.sign_in_account(code).await.unwrap();
    assert!(matches!(signed_in, AccountStatus::SignedIn(_)));

    let error = client
        .send_account_code(server.address(), ADA.to_owned())
        .await
        .unwrap_err();
    assert!(refused(error, FailureKind::InvalidRequest).ends_with("Sign out first."));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_machine_signs_in_and_each_lists_the_other() {
    let server = Server::start(open()).await;
    let first = Harness::start("");
    let second = Harness::start("");
    let first_client = first.client().await;
    let second_client = second.client().await;

    let first_account = server.sign_in(&first_client, ADA).await;
    let sent = second_client
        .send_account_code(server.address(), ADA.to_owned())
        .await
        .unwrap();
    let AccountStatus::CodeSent(pending) = sent else {
        panic!("{sent:?}");
    };
    assert!(!pending.new_account);
    let AccountStatus::SignedIn(second_account) = second_client
        .sign_in_account(server.code(ADA))
        .await
        .unwrap()
    else {
        panic!("the second Machine isn't signed in");
    };

    let first_id = this(&first_account);
    let second_id = this(&second_account);
    assert_ne!(first_id, second_id);
    for (client, me, other) in [
        (&first_client, first_id, second_id),
        (&second_client, second_id, first_id),
    ] {
        let AccountStatus::SignedIn(account) = client.account().await.unwrap() else {
            panic!("signed out");
        };
        let listed: Vec<(MachineId, bool)> = account
            .machines
            .iter()
            .map(|machine| (machine.id, machine.this))
            .collect();
        assert_eq!(listed.len(), 2, "{listed:?}");
        assert!(listed.contains(&(me, true)));
        assert!(listed.contains(&(other, false)));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn one_machine_signs_the_other_out_and_it_hears_so() {
    let server = Server::start(open()).await;
    let first = Harness::start("");
    let second = Harness::start("");
    let first_client = first.client().await;
    let second_client = second.client().await;
    server.sign_in(&first_client, ADA).await;
    let second_id = this(&server.sign_in(&second_client, ADA).await);

    let AccountStatus::SignedIn(after) = first_client.sign_out_machine(second_id).await.unwrap()
    else {
        panic!("the first Machine was signed out");
    };
    assert!(after.machines.iter().all(|machine| machine.id != second_id));

    // The push socket hears it, and forgets the token, before anything
    // asks.
    let file = second.data().join("account.json");
    let deadline = Instant::now() + PATIENCE;
    while file.exists() {
        assert!(Instant::now() < deadline, "the push socket never heard");
        sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        second_client.account().await.unwrap(),
        AccountStatus::SignedOut {
            notice: Some(SIGNED_OUT_ELSEWHERE.to_owned())
        }
    );

    // Signing in again, and out of its own accord, works as before.
    let back = server.sign_in(&second_client, ADA).await;
    assert_eq!(this(&back), second_id);
    let status = second_client.sign_out_account().await.unwrap();
    assert_eq!(status, AccountStatus::SignedOut { notice: None });
    assert!(!file.exists());
    let AccountStatus::SignedIn(left) = first_client.account().await.unwrap() else {
        panic!("the first Machine was signed out");
    };
    assert_eq!(left.machines.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_stopped_leaves_the_machine_signed_in_with_a_problem() {
    let server = Server::start(open()).await;
    let harness = Harness::start("");
    let client = harness.client().await;
    let account = server.sign_in(&client, ADA).await;
    server.running.shutdown().await.unwrap();

    let AccountStatus::SignedIn(status) = client.account().await.unwrap() else {
        panic!("signed out");
    };
    assert!(
        status
            .problem
            .as_deref()
            .is_some_and(|problem| problem.starts_with("Couldn't reach")),
        "{status:?}"
    );
    assert_eq!(status.machines, account.machines);
    let error = client.sign_out_account().await.unwrap_err();
    refused(error, FailureKind::SyncServer);
    assert!(harness.data().join("account.json").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_starting_with_a_revoked_token_signs_out_by_itself() {
    let server = Server::start(open()).await;
    let first = Harness::start("");
    let mut second = Harness::start("");
    let first_client = first.client().await;
    server.sign_in(&first_client, ADA).await;
    let second_id = this(&server.sign_in(&second.client().await, ADA).await);

    // Revoked while the second daemon is stopped, so its push socket can't
    // hear of it.
    second.stop().await;
    first_client.sign_out_machine(second_id).await.unwrap();
    second.restart();

    // Nobody asks: the push socket finds out when it opens.
    let file = second.data().join("account.json");
    let deadline = Instant::now() + PATIENCE;
    while file.exists() {
        assert!(Instant::now() < deadline, "the revoked token was kept");
        sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        second.client().await.account().await.unwrap(),
        AccountStatus::SignedOut {
            notice: Some(SIGNED_OUT_ELSEWHERE.to_owned())
        }
    );
}
