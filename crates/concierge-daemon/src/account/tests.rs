mod stand_in;

use std::sync::Arc;
use std::time::Duration;

use concierge_core::{EmailAddress, MachineId};
use concierge_protocol::{AccountStatus, FailureKind};
use concierge_sync::client::{ServerAddress, SyncClient, SyncError};
use concierge_sync::wire::{ErrorBody, ErrorKind, MachineInfo, MachineToken};
use tokio::time::{sleep, timeout};

use super::saved::{self, Saved};
use super::sign_in::machine_name;
use super::{Account, Pending, Session, State, explain, now, view};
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
const ACCOUNT_STATE: &str = r#"{"account":{"id":"0198c3a5-6e0b-7c2a-9d41-5a3f8e2b1c07","email":"ada@example.com"},"machines":[{"id":"67e55044-10b1-426f-9247-bb680e5fe0c8","name":"workstation","signed_in":1,"last_seen":2}]}"#;

fn signed_in_file(directory: &std::path::Path, server: &str) -> std::path::PathBuf {
    let file = directory.join("account.json");
    let text = serde_json::to_vec(&Saved {
        server: server.to_owned(),
        email: "ada@example.com".to_owned(),
        account: OTHER.to_owned(),
        token: MachineToken::new("secret-token".to_owned()),
    })
    .unwrap();
    std::fs::write(&file, text).unwrap();
    file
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
        "Couldn't reach https://sync.example.com: Connection refused (os error 111)."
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
        "https://sync.example.com answered HTTP 404 (server: cloudflare), which isn't an \
         answer from a Concierge Sync server. Check that the proxy or tunnel in front of it \
         sends this hostname to the Sync server."
    );
}

#[test]
fn a_404_without_a_server_header_leaves_that_part_out() {
    assert_eq!(
        explain(&not_sync_server(404, None), &server()),
        "https://sync.example.com answered HTTP 404, which isn't an answer from a Concierge \
         Sync server. Check that the proxy or tunnel in front of it sends this hostname to the \
         Sync server."
    );
}

#[test]
fn a_success_that_isnt_json_still_names_its_status() {
    assert_eq!(
        explain(&not_sync_server(200, Some("nginx")), &server()),
        "https://sync.example.com answered HTTP 200 (server: nginx), but not with what a \
         Concierge Sync server sends. Check that the address is the Sync server's and that the \
         proxy or tunnel in front of it passes its answers through."
    );
}

#[test]
fn a_file_that_cant_be_used_blames_this_computer_not_the_server() {
    let error = SyncError::Local {
        reason: "couldn't write /tmp/a: No space left on device".to_owned(),
    };
    assert_eq!(
        explain(&error, &server()),
        "Couldn't use a file on this computer: couldn't write /tmp/a: No space left on device."
    );
}

#[test]
fn the_list_marks_this_machine() {
    let this: MachineId = THIS.parse().unwrap();
    let machine = |id: &str, name: &str| MachineInfo {
        id: id.parse().unwrap(),
        name: name.to_owned(),
        signed_in: 1,
        last_seen: 2,
    };
    let state = State::SignedIn(Session {
        id: 1,
        client: SyncClient::new(server()),
        saved: Saved {
            server: server().to_string(),
            email: "ada@example.com".to_owned(),
            account: OTHER.to_owned(),
            token: MachineToken::new("secret-token".to_owned()),
        },
        machines: vec![machine(OTHER, "laptop"), machine(THIS, "workstation")],
        problem: None,
        sync: None,
    });
    let AccountStatus::SignedIn(account) = view(&state, this) else {
        panic!("not signed in");
    };
    let marked: Vec<(&str, bool)> = account
        .machines
        .iter()
        .map(|machine| (machine.name.as_str(), machine.this))
        .collect();
    assert_eq!(marked, [("laptop", false), ("workstation", true)]);
}

#[test]
fn a_machine_has_a_name() {
    let name = machine_name();
    assert_ne!(name.trim(), "");
    assert!(name.chars().count() <= concierge_sync::wire::MAX_MACHINE_NAME);
}

#[tokio::test]
async fn signing_in_needs_a_code_waiting() {
    let directory = tempfile::tempdir().unwrap();
    let account = Account::load(directory.path().join("account.json"), THIS.parse().unwrap());
    let failure = account.sign_in("123456").await.unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert_eq!(
        account.status().await,
        AccountStatus::SignedOut { notice: None }
    );
}

#[tokio::test]
async fn a_server_or_address_that_cant_be_one_is_bad_input() {
    let directory = tempfile::tempdir().unwrap();
    let account = Account::load(directory.path().join("account.json"), THIS.parse().unwrap());
    let failure = account
        .send_code("http://sync.example.com", "ada@example.com")
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert!(
        failure
            .message
            .contains("only for a Sync server on this computer")
    );
    let failure = account
        .send_code("https://sync.example.com", "ada")
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
}

#[tokio::test]
async fn a_signed_in_machine_signs_out_before_it_signs_in_again() {
    let directory = tempfile::tempdir().unwrap();
    let file = signed_in_file(directory.path(), NOWHERE);
    let account = Account::load(file, THIS.parse().unwrap());
    let failure = account
        .send_code("https://sync.example.com", "ada@example.com")
        .await
        .unwrap_err();
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert!(
        failure.message.ends_with("Sign out first."),
        "{}",
        failure.message
    );
}

#[tokio::test]
async fn an_unreachable_server_keeps_the_machine_signed_in() {
    let directory = tempfile::tempdir().unwrap();
    let file = signed_in_file(directory.path(), NOWHERE);
    let account = Account::load(file.clone(), THIS.parse().unwrap());
    let failure = account.sign_out(false).await.unwrap_err();
    assert_eq!(failure.kind, FailureKind::SyncServer);
    assert!(
        failure
            .message
            .starts_with("Couldn't reach http://127.0.0.1:9")
    );
    assert!(saved::read(&file).unwrap().is_some());
    let AccountStatus::SignedIn(status) = account.status().await else {
        panic!("signed out");
    };
    assert!(status.problem.is_some());
    assert_eq!(status.machines, []);
}

#[tokio::test]
async fn signing_another_machine_out_needs_an_account() {
    let directory = tempfile::tempdir().unwrap();
    let account = Account::load(directory.path().join("account.json"), THIS.parse().unwrap());
    let failure = account
        .sign_out_machine(OTHER.parse().unwrap())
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
    let directory = tempfile::tempdir().unwrap();
    let file = signed_in_file(directory.path(), NOWHERE);
    let account = Account::load(file.clone(), THIS.parse().unwrap());
    let AccountStatus::SignedOut {
        notice: Some(notice),
    } = account.sign_out(true).await.unwrap()
    else {
        panic!("not signed out with a notice");
    };
    assert!(
        notice.starts_with("Signed out on this Machine only."),
        "{notice}"
    );
    assert!(
        notice.contains("refuses this Machine's next sign-in"),
        "{notice}"
    );
    assert!(!file.exists());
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
    let directory = tempfile::tempdir().unwrap();
    let file = signed_in_file(directory.path(), &stand_in.address);
    let account = Account::load(file.clone(), THIS.parse().unwrap());
    let status = account.sign_out(true).await.unwrap();
    let AccountStatus::SignedOut {
        notice: Some(notice),
    } = status
    else {
        panic!("not signed out with a notice: {status:?}");
    };
    assert!(notice.contains("Too many tries."), "{notice}");
    assert!(!file.exists());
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
    let directory = tempfile::tempdir().unwrap();
    let file = signed_in_file(directory.path(), &stand_in.address);
    let account = Account::load(file.clone(), THIS.parse().unwrap());
    let failure = account.sign_out(false).await.unwrap_err();
    assert_eq!(failure.kind, FailureKind::SyncServer);
    assert!(file.exists());
}

#[tokio::test]
async fn a_forced_sign_out_forgets_the_account_when_the_server_is_broken() {
    for body in [
        r#"{"kind":"internal","message":"The database is locked."}"#,
        r#"{"kind":"account_frozen","message":"Frozen."}"#,
    ] {
        let stand_in =
            StandIn::start(move |_| Answer::now("500 Internal Server Error", body)).await;
        let directory = tempfile::tempdir().unwrap();
        let file = signed_in_file(directory.path(), &stand_in.address);
        let account = Account::load(file.clone(), THIS.parse().unwrap());
        let status = account.sign_out(true).await.unwrap();
        assert!(
            matches!(status, AccountStatus::SignedOut { notice: Some(_) }),
            "{body}: {status:?}"
        );
        assert!(!file.exists(), "{body}");
    }
}

#[tokio::test]
async fn a_bare_401_from_a_gateway_is_a_problem_not_a_sign_out() {
    let stand_in =
        StandIn::start(|_| Answer::now("401 Unauthorized", "<html>Sign in</html>")).await;
    let directory = tempfile::tempdir().unwrap();
    let file = signed_in_file(directory.path(), &stand_in.address);
    let account = Account::load(file.clone(), THIS.parse().unwrap());
    let AccountStatus::SignedIn(status) = account.status().await else {
        panic!("signed out by a gateway");
    };
    assert!(
        status
            .problem
            .is_some_and(|problem| problem.contains("401"))
    );
    assert!(file.exists());
}

#[tokio::test]
async fn a_sign_out_during_a_slow_status_read_goes_through_and_wins() {
    let mut stand_in = StandIn::start(|line| {
        if line.starts_with("GET /v1/account") {
            Answer::held("200 OK", ACCOUNT_STATE)
        } else {
            Answer::now("204 No Content", "")
        }
    })
    .await;
    let directory = tempfile::tempdir().unwrap();
    let file = signed_in_file(directory.path(), &stand_in.address);
    let account = Arc::new(Account::load(file.clone(), THIS.parse().unwrap()));
    let reading = tokio::spawn({
        let account = Arc::clone(&account);
        async move { account.status().await }
    });
    stand_in.arrives("GET /v1/account").await;

    let signed_out = timeout(Duration::from_secs(5), account.sign_out(false))
        .await
        .expect("the sign-out waited for the status read")
        .unwrap();
    assert_eq!(signed_out, AccountStatus::SignedOut { notice: None });
    stand_in.release();
    assert_eq!(
        reading.await.unwrap(),
        AccountStatus::SignedOut { notice: None }
    );
    assert!(!file.exists());
}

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
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("account.json");
    let account = Arc::new(Account::load(file.clone(), THIS.parse().unwrap()));
    *account.inner.state.lock().await = State::CodeSent(Pending {
        id: 0,
        client: SyncClient::new(ServerAddress::parse(&stand_in.address).unwrap()),
        email: EmailAddress::parse("ada@example.com").unwrap(),
        new_account: true,
        expires_at: now() + 600_000,
    });
    let request = tokio::spawn({
        let account = Arc::clone(&account);
        async move { account.sign_in("123456").await }
    });
    stand_in.arrives("POST /v1/sign-in").await;

    // The client goes away while the server is answering.
    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());
    stand_in.release();

    // The completion saves the token, then signs the Machine in here.
    // Up to 10 s, for a loaded machine running every suite at once.
    let mut status = account.status().await;
    for _ in 0..500 {
        if matches!(status, AccountStatus::SignedIn(_)) {
            break;
        }
        sleep(Duration::from_millis(20)).await;
        status = account.status().await;
    }
    let AccountStatus::SignedIn(status) = status else {
        panic!("not signed in: {status:?}");
    };
    assert_eq!(status.machines.len(), 1);
    let saved = saved::read(&file).unwrap().expect("the token was lost");
    assert_eq!(saved.token, MachineToken::new("fresh-token".to_owned()));
    account.stop();
}
