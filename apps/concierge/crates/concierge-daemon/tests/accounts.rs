//! Several Accounts on one Machine (ADR 0097): a daemon signed in to two
//! Sync servers keeps each Account's things on that Account's server, goes
//! on with one Account while the other's server is down, drops an
//! Account's things when it signs out of it, and moves the one Account a
//! daemon from before several Accounts kept.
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
use std::future::Future;
use std::time::Duration;

use concierge_client::{AccountEntry, Client, ClientError, FailureKind};
use concierge_core::{ApprovalMode, EmailAddress, MachineId, ProjectId, SignInCode};
use concierge_store::Store;
use concierge_sync::client::{ServerAddress, SyncClient};
use concierge_sync::wire::SignInRequest;
use support::server::{Server, open};
use support::{HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";

/// Calls `check` until it answers, failing the test if it doesn't in time.
async fn until<T, F, Fut>(what: &str, mut check: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Option<T>>,
{
    timeout(PATIENCE, async {
        loop {
            if let Some(found) = check().await {
                return found;
            }
            sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// The name `client`'s daemon has `project` under, if it has it.
async fn project_name(client: &Client, project: ProjectId) -> Option<String> {
    let projects = client.list_projects().await.unwrap();
    projects
        .into_iter()
        .find(|info| info.id == project)
        .map(|info| info.name)
}

/// Waits until `client`'s daemon has `project` named `name`.
async fn project_named(client: &Client, project: ProjectId, name: &str) {
    until(name, || async {
        (project_name(client, project).await.as_deref() == Some(name)).then_some(())
    })
    .await;
}

/// The Account `client`'s daemon has on `server`.
async fn on(client: &Client, server: &Server) -> AccountEntry {
    let status = client.accounts().await.unwrap();
    status
        .accounts
        .into_iter()
        .find(|account| account.server == server.address())
        .unwrap()
}

/// The id of the Machine `account` lists as this one.
fn this(account: &AccountEntry) -> MachineId {
    account
        .machines
        .iter()
        .find(|machine| machine.this)
        .unwrap()
        .id
}

/// A turn that answers at once.
fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}")
}

#[tokio::test(flavor = "multi_thread")]
async fn each_accounts_things_reach_only_its_own_server() {
    let (personal_server, work_server) = (Server::start(open()).await, Server::start(open()).await);
    let (both, at_home, at_work) = (Harness::start(""), Harness::start(""), Harness::start(""));
    let (both, at_home, at_work) = (
        both.client().await,
        at_home.client().await,
        at_work.client().await,
    );
    // The first Account signed in to is where new things go, for now.
    personal_server.sign_in(&both, ADA).await;
    work_server.sign_in(&both, ADA).await;
    personal_server.sign_in(&at_home, ADA).await;
    work_server.sign_in(&at_work, ADA).await;

    let personal = both
        .create_project("Personal", Vec::new())
        .await
        .unwrap()
        .id;
    let work = at_work.create_project("Work", Vec::new()).await.unwrap().id;
    // What comes down from the work server lives in the work Account, so a
    // change to it here goes back there.
    project_named(&both, work, "Work").await;
    both.rename_project(work, "Work, renamed").await.unwrap();

    project_named(&at_home, personal, "Personal").await;
    project_named(&at_work, work, "Work, renamed").await;
    assert_eq!(project_name(&at_home, work).await, None);
    assert_eq!(project_name(&at_work, personal).await, None);

    let accounts = both.accounts().await.unwrap().accounts;
    let servers: Vec<&str> = accounts
        .iter()
        .map(|account| account.server.as_str())
        .collect();
    assert_eq!(
        servers,
        [personal_server.address(), work_server.address()],
        "the earliest signed in first"
    );
    for account in &accounts {
        assert_eq!(account.machines.len(), 2, "{account:?}");
        assert_eq!(account.problem, None);
    }
    // Each server knows this Machine by its own id.
    assert_ne!(this(&accounts[0]), this(&accounts[1]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_is_down_holds_up_only_its_own_account() {
    let (personal_server, mut work_server) =
        (Server::start(open()).await, Server::start(open()).await);
    let (both, at_home) = (Harness::start(""), Harness::start(""));
    let (both, at_home) = (both.client().await, at_home.client().await);
    personal_server.sign_in(&both, ADA).await;
    work_server.sign_in(&both, ADA).await;
    personal_server.sign_in(&at_home, ADA).await;

    work_server.stop().await;
    let made = both
        .create_project("While work is down", Vec::new())
        .await
        .unwrap()
        .id;

    project_named(&at_home, made, "While work is down").await;
    let status = both.accounts().await.unwrap();
    let [personal, work] = status.accounts.as_slice() else {
        panic!("{status:?}");
    };
    assert_eq!(personal.problem, None);
    let problem = work.problem.clone().unwrap();
    assert!(problem.starts_with("Couldn't reach"), "{problem}");
}

#[tokio::test(flavor = "multi_thread")]
async fn signing_out_of_one_account_drops_its_things_here_and_keeps_the_others() {
    let (personal_server, work_server) = (Server::start(open()).await, Server::start(open()).await);
    let (both, at_work) = (Harness::start(""), Harness::start(&quick()));
    let (both_client, at_work) = (both.client().await, at_work.client().await);
    personal_server.sign_in(&both_client, ADA).await;
    let work = work_server.sign_in(&both_client, ADA).await.account;
    work_server.sign_in(&at_work, ADA).await;
    let personal = both_client
        .create_project("Personal", Vec::new())
        .await
        .unwrap()
        .id;

    // A Task of the work Account, which reaches its server with its first
    // message, comes down here with a file in its Scratch.
    let task = at_work.create_task(ApprovalMode::Auto).await.unwrap().id;
    let mut watching = at_work.subscribe_task(task).await.unwrap();
    at_work
        .send_message(task, "the quarterly figures", Vec::new())
        .await
        .unwrap();
    updates_until(&mut watching, turn_finished).await;
    until("the work Task here", || async {
        let tasks = both_client.list_tasks(false).await.unwrap();
        tasks.iter().any(|info| info.id == task).then_some(())
    })
    .await;
    let scratch = both.scratch(task);
    fs::create_dir_all(&scratch).unwrap();
    fs::write(scratch.join("notes.md"), "figures").unwrap();

    let status = both_client.sign_out_account(work).await.unwrap();
    assert_eq!(status.accounts.len(), 1);
    assert_eq!(status.accounts[0].server, personal_server.address());

    until("the work Task gone from here", || async {
        let tasks = both_client.list_tasks(true).await.unwrap();
        tasks.iter().all(|info| info.id != task).then_some(())
    })
    .await;
    until("its Scratch in the trash", || async {
        (!scratch.exists()).then_some(())
    })
    .await;
    assert_eq!(
        project_name(&both_client, personal).await.as_deref(),
        Some("Personal")
    );
    // The work server keeps its copy.
    let tasks = at_work.list_tasks(false).await.unwrap();
    assert!(tasks.iter().any(|info| info.id == task));
}

#[tokio::test(flavor = "multi_thread")]
async fn only_one_code_waits_at_a_time_and_a_server_gets_one_account() {
    let (one, two) = (Server::start(open()).await, Server::start(open()).await);
    let harness = Harness::start("");
    let client = harness.client().await;

    client
        .send_account_code(one.address(), ADA.to_owned())
        .await
        .unwrap();
    let sent = client
        .send_account_code(two.address(), ADA.to_owned())
        .await
        .unwrap();
    // The second code replaced the first.
    assert_eq!(sent.signing_in.unwrap().server, two.address());
    let first_code = one.code(ADA);
    if first_code != two.code(ADA) {
        assert!(client.sign_in_account(first_code).await.is_err());
    }
    let status = client.sign_in_account(two.code(ADA)).await.unwrap();
    assert_eq!(status.accounts.len(), 1);
    assert_eq!(status.accounts[0].server, two.address());

    let refused = client
        .send_account_code(two.address(), "bo@example.com".to_owned())
        .await
        .unwrap_err();
    let ClientError::Daemon(failure) = refused else {
        panic!("{refused:?}");
    };
    assert_eq!(failure.kind, FailureKind::InvalidRequest);
    assert!(failure.message.contains("one Account per Sync server"));
    // Another server is fine.
    one.sign_in(&client, ADA).await;
    assert_eq!(client.accounts().await.unwrap().accounts.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_account_a_daemon_from_before_kept_moves_in_with_its_machine_id() {
    let server = Server::start(open()).await;
    let mut harness = Harness::start("");
    let other = Harness::start("");
    let other = other.client().await;
    server.sign_in(&other, ADA).await;
    harness.client().await;
    harness.stop().await;

    // What a daemon from before several Accounts left: its store's Machine
    // id signed in to the server, and the token in `account.json`.
    let machine = Store::open(harness.data().join("concierge.db"))
        .unwrap()
        .machine();
    let address = ServerAddress::parse(&server.address()).unwrap();
    let sync = SyncClient::new(address);
    let email = EmailAddress::parse(ADA).unwrap();
    sync.request_code(&email).await.unwrap();
    let signed = sync
        .sign_in(&SignInRequest {
            email,
            code: SignInCode::parse(&server.code(ADA)).unwrap(),
            machine,
            machine_name: "old".to_owned(),
            new_account_keys: None,
        })
        .await
        .unwrap();
    let legacy = serde_json::json!({
        "server": server.address(),
        "email": ADA,
        "account": signed.account.id.to_string(),
        "token": signed.token,
    });
    fs::write(
        harness.data().join("account.json"),
        serde_json::to_vec(&legacy).unwrap(),
    )
    .unwrap();

    harness.restart();
    let client = harness.client().await;
    let account = on(&client, &server).await;
    assert_eq!(this(&account), machine);
    assert!(!harness.data().join("account.json").exists());
    // `account.json` held no Account key, so the Machine is locked: it
    // syncs nothing until it signs in again with the Recovery key
    // (ADR 0098).
    let keys = client.account_keys().await.unwrap();
    assert!(keys[0].locked, "{keys:?}");
    assert!(
        account
            .problem
            .as_deref()
            .is_some_and(|problem| problem.contains("Recovery key")),
        "{account:?}"
    );
    drop(other);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_accounts_file_that_cant_be_read_is_set_aside_and_deletes_nothing() {
    let server = Server::start(open()).await;
    let mut harness = Harness::start("");
    let client = harness.client().await;
    server.sign_in(&client, ADA).await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap().id;
    harness.stop().await;
    let file = harness.data().join("accounts.json");
    fs::write(&file, "{ not what Concierge writes").unwrap();

    harness.restart();
    let client = harness.client().await;
    // Long enough for the daemon to settle its streams with the file.
    sleep(Duration::from_secs(2)).await;

    assert_eq!(
        project_name(&client, project).await.as_deref(),
        Some("Taxes"),
        "the Account's things stay on this Machine"
    );
    let status = client.accounts().await.unwrap();
    // The Account is listed as signed out here, to sign in again or remove.
    assert_eq!(status.accounts.len(), 1, "{status:?}");
    assert!(status.accounts[0].signed_out_elsewhere, "{status:?}");
    assert!(
        status
            .notice
            .as_deref()
            .is_some_and(|notice| notice.contains("couldn't read")),
        "{status:?}"
    );
    let aside: Vec<_> = fs::read_dir(harness.data())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("accounts.json.unreadable-"))
        })
        .collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert_eq!(
        fs::read_to_string(&aside[0]).unwrap(),
        "{ not what Concierge writes"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_locked_account_that_holds_things_here_isnt_signed_out() {
    let server = Server::start(open()).await;
    let (maker, locked) = (Harness::start(""), Harness::start(""));
    let (mc, lc) = (maker.client().await, locked.client().await);
    server.sign_in(&mc, ADA).await;
    let account = server.sign_in_locked(&lc, ADA).await.account;
    // The Default Account: the first one this Machine signed in to.
    let project = lc.create_project("Taxes", Vec::new()).await.unwrap().id;

    let refused = lc.sign_out_account(account).await.unwrap_err();

    let ClientError::Daemon(failure) = refused else {
        panic!("not a refusal: {refused:?}");
    };
    // Refused as locked, or for the changes that never reached the server,
    // whichever check comes first.
    assert!(
        failure.message.contains("locked on this Machine")
            || failure.message.contains("signing out would lose them"),
        "{failure:?}"
    );
    assert_eq!(project_name(&lc, project).await.as_deref(), Some("Taxes"));
    assert_eq!(lc.accounts().await.unwrap().accounts.len(), 1);
}
