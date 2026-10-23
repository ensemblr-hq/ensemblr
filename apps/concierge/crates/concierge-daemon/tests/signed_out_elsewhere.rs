//! A Machine another of the Account's Machines signs out keeps everything
//! (ADR 0097): its Tasks and the changes the server never got stay, signing
//! in again takes its stream up and sends them, and removing the Account
//! from this Machine drops them.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::future::Future;
use std::time::Duration;

use concierge_client::{AccountEntry, AccountThing, Client, ClientError, EntryKind, FailureKind};
use concierge_core::{AccountChoice, AccountId, ApprovalMode, MachineId, TaskId};
use support::server::{Server, open};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";
const RENAMED: &str = "Renamed while signed out";

/// The Alias the second Machine gives the Account.
const ALIAS: &str = "Home";

fn daemon() -> Harness {
    Harness::with(&Fake {
        scenario: &format!("{HANDSHAKE}{REPLY}"),
        sandbox: true,
        ..Fake::default()
    })
}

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

async fn only(client: &Client) -> AccountEntry {
    client.accounts().await.unwrap().accounts[0].clone()
}

fn this(entry: &AccountEntry) -> MachineId {
    entry
        .machines
        .iter()
        .find(|machine| machine.this)
        .unwrap()
        .id
}

/// The user's messages in `client`'s history of `task`.
async fn messages(client: &Client, task: TaskId) -> Vec<String> {
    let Ok((entries, _subscription)) = client.attach(task).await else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// How many times `client`'s history of `task` holds the first message.
async fn said_before(client: &Client, task: TaskId) -> usize {
    messages(client, task)
        .await
        .iter()
        .filter(|text| *text == "before")
        .count()
}

async fn title(client: &Client, task: TaskId) -> Option<String> {
    client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|info| info.id == task)
        .map(|info| info.title.unwrap_or_default())
}

/// Ada's two Machines. The second starts a Task with a message, which
/// reaches the server; the first then signs the second out while it is
/// stopped, and the second renames the Task once it sees it was signed
/// out: a change its server never gets.
struct SignedOut {
    server: Server,
    _first_daemon: Harness,
    first: Client,
    second: Harness,
    client: Client,
    account: AccountId,
    machine: MachineId,
    task: TaskId,
}

impl SignedOut {
    async fn start() -> Self {
        let server = Server::start(open()).await;
        let (first_daemon, mut second) = (daemon(), daemon());
        let first = first_daemon.client().await;
        let client = second.client().await;
        let account = server.sign_in(&first, ADA).await.account;
        let machine = this(&server.sign_in(&client, ADA).await);
        client
            .set_account_alias(account, Some(ALIAS.to_owned()))
            .await
            .unwrap();
        let task = client
            .create_task_with(ApprovalMode::Auto, None, Vec::new())
            .await
            .unwrap()
            .id;
        let mut subscription = client.subscribe_task(task).await.unwrap();
        client
            .send_message_past_unmapped(task, "before", Vec::new(), true)
            .await
            .unwrap();
        updates_until(&mut subscription, turn_finished).await;
        drop(subscription);
        until("the Task on the first Machine", || async {
            messages(&first, task)
                .await
                .contains(&"before".to_owned())
                .then_some(())
        })
        .await;

        second.stop().await;
        first.sign_out_machine(account, machine).await.unwrap();
        second.restart();
        let client = second.client().await;
        until("the second Machine hearing it was signed out", || async {
            only(&client).await.signed_out_elsewhere.then_some(())
        })
        .await;
        client.rename_task(task, RENAMED.to_owned()).await.unwrap();
        Self {
            server,
            _first_daemon: first_daemon,
            first,
            second,
            client,
            account,
            machine,
            task,
        }
    }
}

fn refusal(error: ClientError) -> (FailureKind, String) {
    match error {
        ClientError::Daemon(failure) => (failure.kind, failure.message),
        other => panic!("not a refusal: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_signed_out_elsewhere_keeps_its_tasks_and_signing_in_again_sends_what_it_wrote() {
    let out = SignedOut::start().await;

    // Nothing was deleted: the Task, its history, the rename and the
    // Alias stay.
    assert_eq!(title(&out.client, out.task).await.as_deref(), Some(RENAMED));
    assert_eq!(only(&out.client).await.alias.as_deref(), Some(ALIAS));
    assert_eq!(said_before(&out.client, out.task).await, 1);
    sleep(Duration::from_millis(500)).await;
    assert_ne!(title(&out.first, out.task).await.as_deref(), Some(RENAMED));

    // Signing in again is the same Machine, and the rename goes up.
    let back = out.server.sign_in(&out.client, ADA).await;
    assert_eq!(back.account, out.account);
    assert_eq!(this(&back), out.machine);
    assert!(!back.signed_out_elsewhere);
    assert_eq!(back.alias.as_deref(), Some(ALIAS));
    until("the rename on the first Machine", || async {
        (title(&out.first, out.task).await.as_deref() == Some(RENAMED)).then_some(())
    })
    .await;
    // No event arrives twice on either Machine.
    sleep(Duration::from_millis(500)).await;
    assert_eq!(said_before(&out.client, out.task).await, 1);
    assert_eq!(said_before(&out.first, out.task).await, 1);
    let tasks = out.client.list_tasks(false).await.unwrap();
    assert_eq!(tasks.iter().filter(|info| info.id == out.task).count(), 1);
    drop(out.second);
}

#[tokio::test(flavor = "multi_thread")]
async fn removing_an_account_signed_out_elsewhere_says_what_it_loses_and_drops_it() {
    let out = SignedOut::start().await;

    let (kind, message) = refusal(out.client.sign_out_account(out.account).await.unwrap_err());
    assert_eq!(kind, FailureKind::SyncServer);
    assert!(
        message.contains("made on this Machine never reached"),
        "{message}"
    );
    assert_eq!(title(&out.client, out.task).await.as_deref(), Some(RENAMED));

    let status = out.client.forget_account(out.account).await.unwrap();
    assert!(status.accounts.is_empty(), "{status:?}");
    assert_eq!(title(&out.client, out.task).await, None);
    let saved = std::fs::read_to_string(out.second.data().join("accounts.json")).unwrap();
    let saved: serde_json::Value = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved["accounts"].as_array().map(Vec::len), Some(0));
    // The server never had the rename; its copy of the Task stays.
    assert!(
        title(&out.first, out.task)
            .await
            .is_some_and(|title| title != RENAMED)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_out_of_an_account_signed_out_here_is_refused_not_dropped() {
    let out = SignedOut::start().await;

    let refused = out
        .client
        .move_to_account(
            AccountThing::Task { id: out.task },
            AccountChoice::ThisMachineOnly,
        )
        .await
        .unwrap_err();

    let (kind, message) = refusal(refused);
    assert_eq!(kind, FailureKind::InvalidRequest);
    assert!(
        message.contains(&format!("Sign in to {ADA} again first")),
        "{message}"
    );
    let tasks = out.client.list_tasks(false).await.unwrap();
    let task = tasks.iter().find(|info| info.id == out.task).unwrap();
    assert_eq!(task.account, AccountChoice::Account(out.account));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_left_over_stream_the_server_still_lists_hands_its_unsent_changes_to_a_new_one() {
    let server = Server::start(open()).await;
    let (first_daemon, mut second) = (daemon(), daemon());
    let first = first_daemon.client().await;
    let client = second.client().await;
    server.sign_in(&first, ADA).await;
    let old = this(&server.sign_in(&client, ADA).await);
    let task = client
        .create_task_with(ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message_past_unmapped(task, "before", Vec::new(), true)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    drop(subscription);
    until("the Task on the first Machine", || async {
        messages(&first, task)
            .await
            .contains(&"before".to_owned())
            .then_some(())
    })
    .await;
    // Everything went up, and the second Machine noted how far.
    until("the second Machine synced", || async {
        only(&client)
            .await
            .sync
            .is_some_and(|sync| sync.unsent == 0 && sync.last_synced.is_some())
            .then_some(())
    })
    .await;

    // Its list of Accounts can't be read; the server still lists it.
    second.stop().await;
    std::fs::write(
        second.data().join("accounts.json"),
        "{ not what Concierge writes",
    )
    .unwrap();
    second.restart();
    let client = second.client().await;
    let left = until(
        "the left-over Account listed as signed out here",
        || async {
            client
                .accounts()
                .await
                .unwrap()
                .accounts
                .into_iter()
                .find(|entry| entry.signed_out_elsewhere)
        },
    )
    .await;
    assert_eq!(left.email, ADA);
    client.rename_task(task, RENAMED.to_owned()).await.unwrap();

    // Signing in again works, as a new Machine, and the rename goes up.
    let back = server.sign_in(&client, ADA).await;
    assert!(!back.signed_out_elsewhere);
    assert_ne!(this(&back), old);
    until("the rename on the first Machine", || async {
        (title(&first, task).await.as_deref() == Some(RENAMED)).then_some(())
    })
    .await;
    sleep(Duration::from_millis(500)).await;
    assert_eq!(said_before(&client, task).await, 1);
    assert_eq!(said_before(&first, task).await, 1);
    let status = client.accounts().await.unwrap();
    assert_eq!(status.accounts.len(), 1, "{status:?}");
    drop(first_daemon);
}
