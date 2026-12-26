mod stand_in;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use concierge_core::{AccountChoice, AccountId, EmailAddress, MachineId};
use concierge_protocol::{AccountsStatus, FailureKind, SyncStatus};
use ensemblr_socket::tasks::Tasks;
use ensemblr_sync::client::{ServerAddress, SyncClient, SyncError};
use ensemblr_sync::wire::{ErrorBody, ErrorKind, MachineToken};
use tokio::time::{sleep, timeout};

use super::saved::{self, Saved, SecretText};
use super::sign_in::machine_name;
use super::{Accounts, LOCKED, Pending, explain, now};
use crate::store::StoreHandle;
use stand_in::{Answer, StandIn};

const THIS: &str = "67e55044-10b1-426f-9247-bb680e5fe0c8";
const OTHER: &str = "0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07";

fn server() -> ServerAddress {
    ServerAddress::parse("https://sync.example.com").unwrap()
}

fn refused(kind: ErrorKind, message: &str, retry: Option<u32>) -> SyncError {
    SyncError::Refused(ErrorBody {
        kind,
        message: message.to_owned(),
        retry_after_seconds: retry,
    })
}

/// Where nothing listens.
const NOWHERE: &str = "http://127.0.0.1:9";

/// The Account's state as the stand-in answers it.
const ACCOUNT_STATE: &str = r#"{"account":{"id":"0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07","email":"ada@example.com"},"machines":[{"id":"0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07","name":"laptop","signed_in":1,"last_seen":2},{"id":"67e55044-10b1-426f-9247-bb680e5fe0c8","name":"workstation","signed_in":1,"last_seen":2}]}"#;

/// The Account the files these tests write hold.
fn account() -> AccountId {
    OTHER.parse().unwrap()
}

/// A directory with a store and Accounts as `accounts.json` there has
/// them: signed in to the server at `server` when it is given.
struct Rig {
    directory: tempfile::TempDir,
    accounts: Accounts,
    _store: JoinHandle<()>,
}

impl Rig {
    async fn new(server: Option<&str>) -> Self {
        Self::with(server.map(signed_in)).await
    }

    /// The rig with `saved` in `accounts.json`, if it is given.
    async fn with(saved: Option<Saved>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("accounts.json");
        let (store, thread) = StoreHandle::open(&directory.path().join("concierge.db")).unwrap();
        if let Some(saved) = saved {
            let stream: MachineId = THIS.parse().unwrap();
            let id = account();
            store
                .with(move |store| store.add_stream_as(stream, id))
                .await
                .unwrap();
            saved::write(&file, &[saved]).unwrap();
        }
        Self {
            accounts: Accounts::load(file, store, Tasks::default()),
            directory,
            _store: thread,
        }
    }

    /// How many Accounts `accounts.json` holds now.
    fn saved(&self) -> usize {
        saved::read(&self.file()).unwrap().len()
    }

    fn file(&self) -> std::path::PathBuf {
        self.directory.path().join("accounts.json")
    }
}

fn signed_in(server: &str) -> Saved {
    Saved {
        server: server.to_owned(),
        email: "ada@example.com".to_owned(),
        account: OTHER.to_owned(),
        token: MachineToken::new("secret-token".to_owned()),
        stream: THIS.to_owned(),
        key: Some(SecretText(
            ensemblr_crypto::AccountKey::from_bytes([7; 32]).to_base64(),
        )),
        wrapped_key: None,
        public_key: None,
        signed_out_elsewhere: false,
        alias: None,
    }
}

/// What Accounts with none signed in and no code waiting say.
fn none(notice: Option<String>) -> AccountsStatus {
    AccountsStatus {
        accounts: Vec::new(),
        signing_in: None,
        notice,
    }
}

#[test]
fn a_rate_limit_says_when_to_try_again() {
    let error = refused(
        ErrorKind::RateLimited,
        "Too many codes for this address",
        Some(290),
    );
    assert_eq!(
        explain(&error, &server()),
        "Too many codes for this address. Try again in 5 minutes."
    );
    let soon = refused(ErrorKind::RateLimited, "Too many sign-ins.", Some(20));
    assert_eq!(
        explain(&soon, &server()),
        "Too many sign-ins. Try again in a minute."
    );
}

#[test]
fn a_refusal_is_the_servers_own_words() {
    let error = refused(
        ErrorKind::DomainNotAllowed,
        "This server takes addresses at example.com only.",
        None,
    );
    assert_eq!(
        explain(&error, &server()),
        "This server takes addresses at example.com only."
    );
}

#[test]
fn an_unreachable_server_is_named_with_the_reason() {
    let error = SyncError::Unreachable {
        reason: "Connection refused (os error 111)".to_owned(),
    };
    assert_eq!(
        explain(&error, &server()),
        "Couldn't reach https://sync.example.com. (Connection refused (os error 111))"
    );
}

fn not_sync_server(status: u16, by: Option<&str>) -> SyncError {
    SyncError::NotSyncServer {
        status,
        server: by.map(str::to_owned),
    }
}

#[test]
fn a_404_names_the_status_the_server_header_and_what_to_check() {
    assert_eq!(
        explain(&not_sync_server(404, Some("cloudflare")), &server()),
        "Check the address. https://sync.example.com doesn't answer like a Sync server (HTTP \
         404, server: cloudflare). If a proxy or tunnel sits in front of it, check that it \
         sends this hostname to the Sync server."
    );
}

#[test]
fn a_404_without_a_server_header_leaves_that_part_out() {
    assert_eq!(
        explain(&not_sync_server(404, None), &server()),
        "Check the address. https://sync.example.com doesn't answer like a Sync server (HTTP \
         404). If a proxy or tunnel sits in front of it, check that it sends this hostname to \
         the Sync server."
    );
}

#[test]
fn a_success_that_isnt_json_still_names_its_status() {
    assert_eq!(
        explain(&not_sync_server(200, Some("nginx")), &server()),
        "Check the address. https://sync.example.com doesn't answer like a Sync server (HTTP \
         200, server: nginx). If a proxy or tunnel sits in front of it, check that it passes \
         the answers through."
    );
}

#[test]
fn a_file_that_cant_be_used_blames_this_computer_not_the_server() {
    let error = SyncError::Local {
        reason: "couldn't write /tmp/a: No space left on device".to_owned(),
    };
    assert_eq!(
        explain(&error, &server()),
        "Couldn't use a file on this computer. (couldn't write /tmp/a: No space left on device)"
    );
}

#[tokio::test]
async fn the_list_marks_this_machine() {
    let stand_in = StandIn::start(|_| Answer::now("200 OK", ACCOUNT_STATE)).await;
    let rig = Rig::new(Some(&stand_in.address)).await;

    let status = rig.accounts.status().await;

    let marked: Vec<(&str, bool)> = status.accounts[0]
        .machines
        .iter()
        .map(|machine| (machine.name.as_str(), machine.this))
        .collect();
    assert_eq!(marked, [("laptop", false), ("workstation", true)]);
    assert_eq!(
        rig.accounts.machine_name(THIS.parse().unwrap()).as_deref(),
        Some("workstation")
    );
}

#[test]
fn a_machine_has_a_name() {
    let name = machine_name();
    assert_ne!(name.trim(), "");
    assert!(name.chars().count() <= ensemblr_sync::wire::MAX_MACHINE_NAME);
}

#[tokio::test]
async fn new_things_go_in_the_first_account_or_on_this_machine_only_without_one() {
    assert_eq!(
        Rig::new(None).await.accounts.default_choice(),
        AccountChoice::ThisMachineOnly
    );
    let rig = Rig::new(Some(NOWHERE)).await;
    assert_eq!(
        rig.accounts.default_choice(),
        AccountChoice::Account(account())
    );
    assert_eq!(rig.accounts.all().len(), 1);
}

#[tokio::test]
async fn signing_in_needs_a_code_waiting() {
    let rig = Rig::new(None).await;
    let failure = rig.accounts.sign_in("123456").await.unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert_eq!(rig.accounts.status().await, none(None));
}

#[tokio::test]
async fn a_server_or_address_that_cant_be_one_is_bad_input() {
    let rig = Rig::new(None).await;
    let failure = rig
        .accounts
        .send_code("http://sync.example.com", "ada@example.com")
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert!(
        failure
            .message
            .contains("only for a Sync server on this computer")
    );
    let failure = rig
        .accounts
        .send_code("https://sync.example.com", "ada")
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
}

#[tokio::test]
async fn a_second_account_on_a_server_this_machine_has_one_on_is_refused() {
    let rig = Rig::new(Some(NOWHERE)).await;
    let failure = rig
        .accounts
        .send_code(NOWHERE, "bo@example.com")
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert!(
        failure.message.contains("one Account per Sync server"),
        "{}",
        failure.message
    );
}

#[tokio::test]
async fn giving_up_the_code_forgets_it() {
    let rig = Rig::new(None).await;
    rig.accounts.inner.sign_in.lock().await.pending = Some(Pending {
        id: 0,
        client: SyncClient::new(server()),
        email: EmailAddress::parse("ada@example.com").unwrap(),
        new_account: false,
        expires_at: now() + 600_000,
    });
    assert!(rig.accounts.status().await.signing_in.is_some());

    assert_eq!(rig.accounts.cancel_sign_in().await, none(None));
}

#[tokio::test]
async fn an_unreachable_server_keeps_the_machine_signed_in() {
    let rig = Rig::new(Some(NOWHERE)).await;
    let failure = rig.accounts.sign_out(account(), false).await.unwrap_err();
    assert_eq!(failure.kind, FailureKind::SyncServer);
    assert!(
        failure
            .message
            .starts_with("Couldn't reach http://127.0.0.1:9")
    );
    assert_eq!(rig.saved(), 1);
    let status = rig.accounts.status().await;
    assert!(status.accounts[0].problem.is_some());
    assert_eq!(status.accounts[0].machines, []);
}

#[tokio::test]
async fn signing_another_machine_out_needs_the_account() {
    let rig = Rig::new(None).await;
    let failure = rig
        .accounts
        .sign_out_machine(account(), THIS.parse().unwrap())
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
}

#[tokio::test]
async fn an_alias_is_kept_trimmed_and_a_blank_one_takes_it_away() {
    let rig = Rig::new(Some(NOWHERE)).await;
    let status = rig
        .accounts
        .set_alias(account(), Some("  Work  "))
        .await
        .unwrap();
    assert_eq!(status.accounts[0].alias.as_deref(), Some("Work"));
    assert_eq!(
        saved::read(&rig.file()).unwrap()[0].alias.as_deref(),
        Some("Work")
    );

    let status = rig.accounts.set_alias(account(), Some(" ")).await.unwrap();
    assert_eq!(status.accounts[0].alias, None);
    assert_eq!(saved::read(&rig.file()).unwrap()[0].alias, None);
}

#[tokio::test]
async fn an_alias_needs_an_account_this_machine_is_signed_in_to() {
    let rig = Rig::new(None).await;
    let failure = rig
        .accounts
        .set_alias(account(), Some("Work"))
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
}

#[test]
fn a_machine_still_signed_in_under_a_lost_token_is_told_the_way_out() {
    let error = refused(ErrorKind::MachineSignedIn, "Already signed in.", None);
    let words = explain(&error, &server());
    assert!(words.contains("under a token it no longer has"), "{words}");
    assert!(words.contains("then sign in again"), "{words}");
}

#[tokio::test]
async fn a_forced_sign_out_forgets_the_account_when_the_server_is_gone() {
    let rig = Rig::new(Some(NOWHERE)).await;
    let status = rig.accounts.sign_out(account(), true).await.unwrap();
    let notice = status.notice.clone().unwrap();
    assert_eq!(status.accounts, []);
    assert!(
        notice.starts_with("Signed out on this Machine only."),
        "{notice}"
    );
    assert!(
        notice.contains("refuses this Machine's next sign-in"),
        "{notice}"
    );
    assert_eq!(rig.saved(), 0);
}

#[tokio::test]
async fn a_forced_sign_out_forgets_the_account_when_the_server_refuses() {
    let stand_in = StandIn::start(|_| {
        Answer::now(
            "429 Too Many Requests",
            r#"{"kind":"rate_limited","message":"Too many tries.","retry_after_seconds":60}"#,
        )
    })
    .await;
    let rig = Rig::new(Some(&stand_in.address)).await;
    let status = rig.accounts.sign_out(account(), true).await.unwrap();
    let notice = status.notice.clone().unwrap();
    assert!(notice.contains("Too many tries."), "{notice}");
    assert_eq!(rig.saved(), 0);
}

#[tokio::test]
async fn an_unforced_sign_out_takes_no_for_an_answer_from_the_server() {
    let stand_in = StandIn::start(|_| {
        Answer::now(
            "429 Too Many Requests",
            r#"{"kind":"rate_limited","message":"Too many tries.","retry_after_seconds":60}"#,
        )
    })
    .await;
    let rig = Rig::new(Some(&stand_in.address)).await;
    let failure = rig.accounts.sign_out(account(), false).await.unwrap_err();
    assert_eq!(failure.kind, FailureKind::SyncServer);
    assert_eq!(rig.saved(), 1);
}

#[tokio::test]
async fn a_forced_sign_out_forgets_the_account_when_the_server_is_broken() {
    for body in [
        r#"{"kind":"internal","message":"The database is locked."}"#,
        r#"{"kind":"account_frozen","message":"Frozen."}"#,
    ] {
        let stand_in =
            StandIn::start(move |_| Answer::now("500 Internal Server Error", body)).await;
        let rig = Rig::new(Some(&stand_in.address)).await;
        let status = rig.accounts.sign_out(account(), true).await.unwrap();
        assert!(status.notice.is_some(), "{body}: {status:?}");
        assert_eq!(rig.saved(), 0, "{body}");
    }
}

#[tokio::test]
async fn the_last_machine_signing_out_is_told_the_server_deleted_the_account() {
    let stand_in = StandIn::start(|_| Answer::now("200 OK", r#"{"account_deleted":true}"#)).await;
    let rig = Rig::new(Some(&stand_in.address)).await;
    let status = rig.accounts.sign_out(account(), false).await.unwrap();
    let notice = status.notice.unwrap();
    assert!(notice.contains("deleted the Account"), "{notice}");
    assert_eq!(rig.saved(), 0);
}

#[tokio::test]
async fn a_sign_out_that_became_the_last_machine_since_the_list_was_read_is_refused_once() {
    const ONLY_THIS: &str = r#"{"account":{"id":"0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07","email":"ada@example.com"},"machines":[{"id":"67e55044-10b1-426f-9247-bb680e5fe0c8","name":"workstation","signed_in":1,"last_seen":2}]}"#;
    let reads = Arc::new(AtomicUsize::new(0));
    let stand_in = StandIn::start({
        let reads = Arc::clone(&reads);
        move |line| {
            if !line.starts_with("GET /v1/account") {
                return Answer::now("200 OK", r#"{"account_deleted":true}"#);
            }
            // The laptop signs out after the first read.
            let state = if reads.fetch_add(1, Ordering::SeqCst) == 0 {
                ACCOUNT_STATE
            } else {
                ONLY_THIS
            };
            Answer::now("200 OK", state)
        }
    })
    .await;
    let rig = Rig::new(Some(&stand_in.address)).await;
    rig.accounts.status().await;

    let failure = rig.accounts.sign_out(account(), false).await.unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert!(failure.message.contains("last Machine"), "{failure:?}");
    assert_eq!(rig.saved(), 1, "still signed in");

    let status = rig.accounts.sign_out(account(), false).await.unwrap();
    assert!(status.notice.unwrap().contains("deleted the Account"));
    assert_eq!(rig.saved(), 0);
}

#[tokio::test]
async fn a_bare_401_from_a_gateway_is_a_problem_not_a_sign_out() {
    let stand_in =
        StandIn::start(|_| Answer::now("401 Unauthorized", "<html>Sign in</html>")).await;
    let rig = Rig::new(Some(&stand_in.address)).await;
    let status = rig.accounts.status().await;
    assert!(
        status.accounts[0]
            .problem
            .as_deref()
            .is_some_and(|problem| problem.contains("401"))
    );
    assert_eq!(rig.saved(), 1);
}

#[tokio::test]
async fn a_sign_out_whose_client_goes_away_is_still_forgotten() {
    let mut stand_in = StandIn::start(|line| {
        if line.starts_with("DELETE ") {
            Answer::held("200 OK", r#"{"account_deleted":false}"#)
        } else {
            Answer::now("200 OK", ACCOUNT_STATE)
        }
    })
    .await;
    let rig = Arc::new(Rig::new(Some(&stand_in.address)).await);
    let leaving = tokio::spawn({
        let rig = Arc::clone(&rig);
        async move { rig.accounts.sign_out(account(), false).await }
    });
    stand_in.arrives("DELETE ").await;
    leaving.abort();
    assert!(leaving.await.is_err(), "the request ran on to its answer");
    stand_in.release();

    timeout(crate::PATIENCE, async {
        while rig.saved() != 0 {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the Account stayed after the server signed this Machine out");
}

#[tokio::test]
async fn a_stopping_daemon_drops_a_sign_out_the_server_has_not_answered() {
    let mut stand_in = StandIn::start(|line| {
        if line.starts_with("DELETE ") {
            Answer::held("200 OK", r#"{"account_deleted":false}"#)
        } else {
            Answer::now("200 OK", ACCOUNT_STATE)
        }
    })
    .await;
    let rig = Arc::new(Rig::new(Some(&stand_in.address)).await);
    let leaving = tokio::spawn({
        let rig = Arc::clone(&rig);
        async move { rig.accounts.sign_out(account(), false).await }
    });
    stand_in.arrives("DELETE ").await;

    rig.accounts.inner.tasks.end();

    let ended = timeout(crate::PATIENCE, leaving)
        .await
        .expect("the sign-out outlived the daemon's tasks");
    assert!(ended.unwrap().is_err());
    assert_eq!(rig.saved(), 1);
}

#[tokio::test]
async fn a_sign_out_during_a_slow_status_read_goes_through_and_wins() {
    let mut stand_in = StandIn::start(|line| {
        if line.starts_with("GET /v1/account") {
            Answer::held("200 OK", ACCOUNT_STATE)
        } else {
            Answer::now("200 OK", r#"{"account_deleted":false}"#)
        }
    })
    .await;
    let rig = Arc::new(Rig::new(Some(&stand_in.address)).await);
    let reading = tokio::spawn({
        let rig = Arc::clone(&rig);
        async move { rig.accounts.status().await }
    });
    stand_in.arrives("GET /v1/account").await;

    let signed_out = timeout(crate::PATIENCE, rig.accounts.sign_out(account(), false))
        .await
        .expect("the sign-out waited for the status read")
        .unwrap();
    assert_eq!(signed_out, none(None));
    stand_in.release();
    assert_eq!(reading.await.unwrap(), none(None));
    assert_eq!(rig.saved(), 0);
}

/// The client goes away while the server is answering.
#[tokio::test]
async fn a_client_gone_mid_sign_in_keeps_the_token_the_server_issued() {
    let mut stand_in = StandIn::start(|line| {
        if line.starts_with("POST /v1/sign-in") {
            Answer::held(
                "200 OK",
                r#"{"account":{"id":"0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07","email":"ada@example.com"},"token":"fresh-token"}"#,
            )
        } else if line.starts_with("GET /v1/account") {
            Answer::now("200 OK", ACCOUNT_STATE)
        } else {
            Answer::now("404 Not Found", "")
        }
    })
    .await;
    let rig = Arc::new(Rig::new(None).await);
    rig.accounts.inner.sign_in.lock().await.pending = Some(Pending {
        id: 0,
        client: SyncClient::new(ServerAddress::parse(&stand_in.address).unwrap()),
        email: EmailAddress::parse("ada@example.com").unwrap(),
        new_account: true,
        expires_at: now() + 600_000,
    });
    let request = tokio::spawn({
        let rig = Arc::clone(&rig);
        async move { rig.accounts.sign_in("123456").await }
    });
    stand_in.arrives("POST /v1/sign-in").await;

    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());
    stand_in.release();

    let mut saved = saved::read(&rig.file()).unwrap();
    for _ in 0..500 {
        if !saved.is_empty() {
            break;
        }
        sleep(Duration::from_millis(20)).await;
        saved = saved::read(&rig.file()).unwrap();
    }
    let status = rig.accounts.status().await;
    assert_eq!(status.accounts.len(), 1, "not signed in: {status:?}");
    assert_eq!(status.signing_in, None);
    assert_eq!(saved.len(), 1, "the token was lost");
    assert_eq!(saved[0].token, MachineToken::new("fresh-token".to_owned()));
    rig.accounts.stop();
}

#[tokio::test]
async fn a_lost_reply_to_a_new_accounts_first_sign_in_keeps_its_recovery_key() {
    let bodies: Arc<Mutex<Vec<String>>> = Arc::default();
    let seen = Arc::clone(&bodies);
    let calls = AtomicUsize::new(0);
    let stand_in = StandIn::start_recording(bodies, move |line| {
        if line.starts_with("POST /v1/sign-in") {
            if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                // The server made the Account, and the reply never arrives.
                return Answer::now("500 Internal Server Error", "");
            }
            // The Account exists now: the server answers with the keys the
            // first request carried.
            let first: serde_json::Value = serde_json::from_str(&seen.lock().unwrap()[0]).unwrap();
            let keys = &first["new_account_keys"];
            let body = serde_json::json!({
                "account": {"id": OTHER, "email": "ada@example.com"},
                "token": "fresh-token",
                "wrapped_key": keys["wrapped_key"],
                "public_key": keys["public_key"],
            });
            Answer::now("200 OK", &body.to_string())
        } else if line.starts_with("GET /v1/account") {
            Answer::now("200 OK", ACCOUNT_STATE)
        } else {
            Answer::now("404 Not Found", "")
        }
    })
    .await;
    let rig = Rig::new(None).await;
    let pending = |id, new_account| Pending {
        id,
        client: SyncClient::new(ServerAddress::parse(&stand_in.address).unwrap()),
        email: EmailAddress::parse("ada@example.com").unwrap(),
        new_account,
        expires_at: now() + 600_000,
    };
    rig.accounts.inner.sign_in.lock().await.pending = Some(pending(0, true));
    assert!(rig.accounts.sign_in("123456").await.is_err());

    // The next code says the Account exists, as the server does now.
    rig.accounts.inner.sign_in.lock().await.pending = Some(pending(1, false));
    let status = rig.accounts.sign_in("654321").await.unwrap();
    assert_eq!(status.accounts.len(), 1);
    let keys = rig.accounts.keys_status();
    assert_eq!(keys.len(), 1);
    assert!(!keys[0].locked, "the Account opened locked");
    assert!(keys[0].recovery_key.is_some(), "the Recovery key was lost");
    rig.accounts.stop();
}

/// The key this Machine made for the new Account. `accounts.json` was set
/// aside, and the store still has the Account's stream from before.
#[tokio::test]
async fn signing_in_again_retires_a_stream_left_from_a_list_that_couldnt_be_read() {
    let stand_in = StandIn::start(|line| {
        if line.starts_with("POST /v1/sign-in") {
            Answer::now(
                "200 OK",
                r#"{"account":{"id":"0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07","email":"ada@example.com"},"token":"fresh-token"}"#,
            )
        } else if line.starts_with("GET /v1/account") {
            Answer::now("200 OK", ACCOUNT_STATE)
        } else if line.starts_with("PUT ") {
            Answer::now("200 OK", "{}")
        } else {
            Answer::now("404 Not Found", "")
        }
    })
    .await;
    let directory = tempfile::tempdir().unwrap();
    let (store, _thread) = StoreHandle::open(&directory.path().join("concierge.db")).unwrap();
    let left: MachineId = THIS.parse().unwrap();
    let id = account();
    store
        .with(move |store| store.add_stream_as(left, id))
        .await
        .unwrap();
    let file = directory.path().join("accounts.json");
    let accounts = Accounts::load(file, store.clone(), Tasks::default());
    accounts.inner.sign_in.lock().await.pending = Some(Pending {
        id: 0,
        client: SyncClient::new(ServerAddress::parse(&stand_in.address).unwrap()),
        email: EmailAddress::parse("ada@example.com").unwrap(),
        new_account: true,
        expires_at: now() + 600_000,
    });

    let status = accounts.sign_in("123456").await.unwrap();

    assert_eq!(status.accounts.len(), 1, "{status:?}");
    let notice = status.notice.unwrap_or_default();
    assert!(notice.contains("kept what it held"), "{notice}");
    assert!(!notice.contains("  "), "{notice}");
    let stream = store
        .read(move |reader| reader.stream_for(AccountChoice::Account(id)))
        .await
        .unwrap();
    assert!(stream.is_some_and(|stream| stream != left));
    accounts.stop();
}

#[tokio::test]
async fn an_unlocked_account_no_longer_says_the_last_round_found_it_locked() {
    let key = ensemblr_crypto::AccountKey::from_bytes([7; 32]);
    let recovery = ensemblr_crypto::RecoveryKey::generate().unwrap();
    let wrapped = ensemblr_crypto::wrap(&key, &recovery).unwrap().to_base64();
    let rig = Rig::with(Some(Saved {
        key: None,
        wrapped_key: Some(wrapped),
        ..signed_in(NOWHERE)
    }))
    .await;
    let locked = rig.accounts.get(account()).unwrap();
    // What the sync round that found the Account locked left.
    locked.set_sync(SyncStatus {
        last_synced: None,
        problem: Some(LOCKED.to_owned()),
        unsent: 0,
    });
    assert_eq!(
        locked.view().sync.and_then(|sync| sync.problem).as_deref(),
        Some(LOCKED)
    );

    rig.accounts
        .unlock(account(), &recovery.to_string())
        .await
        .unwrap();

    let entry = locked.view();
    assert_eq!(entry.problem, None);
    assert_eq!(entry.sync.and_then(|sync| sync.problem), None);
    rig.accounts.stop();
}
