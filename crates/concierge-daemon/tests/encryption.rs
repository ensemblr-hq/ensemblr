//! What a Machine sends a Sync server is encrypted (ADR 0098): the server's
//! database holds no Task text, Project name or Skill text; a second
//! Machine reads the Account only with its Recovery key; a new Recovery key
//! replaces the old one; a removed Collaborator gets no key to what follows;
//! and both sides of a shared Task see the same fingerprints.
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
use std::path::Path;
use std::time::Duration;

use concierge_client::{AccountEntry, Client, ClientError, Entry, EntryKind, FailureKind};
use concierge_core::{AccountId, ApprovalMode, TaskId};
use support::server::{Server, open};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";
const BO: &str = "bo@example.com";
const CY: &str = "cy@example.com";

const TASK_TEXT: &str = "the plan nobody else may read";
const PROJECT_NAME: &str = "Quarterly taxes of Ada";
const SKILL_TEXT: &str = "Fold the receipts into thirds";

/// Two turns, each answered at once.
fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}{REPLY}")
}

fn daemon() -> Harness {
    Harness::with(&Fake {
        scenario: &quick(),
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

async fn say(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message_past_unmapped(task, text, Vec::new(), true)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// The one Account `client`'s daemon is signed in to.
async fn account_of(client: &Client) -> AccountEntry {
    client.accounts().await.unwrap().accounts[0].clone()
}

/// Waits until the server holds everything `client`'s daemon wrote.
async fn synced(client: &Client) {
    until("every event on the server", || async {
        let account = account_of(client).await;
        account
            .sync
            .filter(|sync| sync.unsent == 0 && sync.last_synced.is_some())
            .map(drop)
    })
    .await;
}

/// The user's messages in `client`'s history of `task`.
async fn messages(client: &Client, task: TaskId) -> Vec<String> {
    let Ok((entries, _subscription)) = client.attach(task).await else {
        return Vec::new();
    };
    texts(&entries)
}

fn texts(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Every text and blob value in every table of the server's database.
fn everything_in(database: &Path) -> String {
    let connection = rusqlite::Connection::open(database).unwrap();
    let tables: Vec<String> = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let mut all = String::new();
    for table in tables {
        let mut select = connection
            .prepare(&format!("SELECT * FROM \"{table}\""))
            .unwrap();
        let columns = select.column_count();
        let mut rows = select.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            for column in 0..columns {
                match row.get_ref(column).unwrap() {
                    rusqlite::types::ValueRef::Text(text)
                    | rusqlite::types::ValueRef::Blob(text) => {
                        all.push_str(&String::from_utf8_lossy(text));
                        all.push('\n');
                    }
                    _ => {}
                }
            }
        }
    }
    all
}

fn refusal(error: ClientError) -> (FailureKind, String) {
    match error {
        ClientError::Daemon(failure) => (failure.kind, failure.message),
        other => panic!("not a refusal: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_server_holds_no_task_text_project_name_or_skill_text() {
    let server = Server::start(open()).await;
    let ada = daemon();
    let client = ada.client().await;
    server.sign_in(&client, ADA).await;

    client
        .create_project(PROJECT_NAME, Vec::new())
        .await
        .unwrap();
    client
        .save_skill(
            None,
            format!("---\nname: fold\ndescription: Folds receipts\n---\n{SKILL_TEXT}\n"),
        )
        .await
        .unwrap();
    let task = client
        .create_task_with(ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    say(&client, task, TASK_TEXT).await;
    synced(&client).await;

    let held = everything_in(&server.database());
    assert!(held.contains(ADA), "the database read nothing");
    for secret in [TASK_TEXT, PROJECT_NAME, SKILL_TEXT, "Folds receipts"] {
        assert!(!held.contains(secret), "the server holds \"{secret}\"");
    }
    // Blobs are still sent as they are; encrypting them is the next step
    // (ADR 0098), and its test checks the blob directory too.
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_machine_reads_the_account_only_with_its_recovery_key() {
    let server = Server::start(open()).await;
    let (first, second, third) = (daemon(), daemon(), daemon());
    let (fc, sc, tc) = (
        first.client().await,
        second.client().await,
        third.client().await,
    );
    server.sign_in(&fc, ADA).await;
    let task = fc
        .create_task_with(ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    say(&fc, task, TASK_TEXT).await;
    synced(&fc).await;

    // With the code and the Recovery key: everything.
    server.sign_in(&sc, ADA).await;
    until("the Task on the second Machine", || async {
        messages(&sc, task)
            .await
            .contains(&TASK_TEXT.to_owned())
            .then_some(())
    })
    .await;
    let keys = sc.account_keys().await.unwrap();
    assert!(!keys[0].locked);
    assert_eq!(keys[0].recovery_key, None, "only a new Account shows one");

    // With the code alone: signed in, locked, and nothing comes down.
    let locked = server.sign_in_locked(&tc, ADA).await;
    assert!(
        locked
            .problem
            .as_deref()
            .is_some_and(|problem| problem.contains("Recovery key")),
        "{locked:?}"
    );
    assert!(tc.account_keys().await.unwrap()[0].locked);
    sleep(Duration::from_secs(1)).await;
    assert_eq!(tc.list_tasks(false).await.unwrap().len(), 0);

    // A wrong key is refused, and the right one unlocks it.
    let wrong = tc
        .unlock_account(
            locked.account,
            "0000-0000-0000-0000-0000-0000-0000-0000".to_owned(),
        )
        .await
        .unwrap_err();
    let (kind, message) = refusal(wrong);
    assert_eq!(kind, FailureKind::InvalidRequest);
    assert!(message.contains("doesn't open"), "{message}");
    let recovery_key = server.recovery_key(ADA).unwrap();
    let unlocked = tc
        .unlock_account(locked.account, recovery_key)
        .await
        .unwrap();
    assert!(!unlocked[0].locked);
    until("the Task on the unlocked Machine", || async {
        messages(&tc, task)
            .await
            .contains(&TASK_TEXT.to_owned())
            .then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_recovery_key_replaces_the_old_one() {
    let server = Server::start(open()).await;
    let (first, second) = (daemon(), daemon());
    let (fc, sc) = (first.client().await, second.client().await);
    let account = server.sign_in(&fc, ADA).await.account;
    let old = server.recovery_key(ADA).unwrap();

    let keys = fc.new_recovery_key(account).await.unwrap();
    let new = keys[0].recovery_key.clone().unwrap();
    assert_ne!(new, old);
    // Shown until the user says they kept it.
    assert_eq!(
        fc.account_keys().await.unwrap()[0].recovery_key,
        Some(new.clone())
    );
    fc.recovery_key_seen(account).await.unwrap();
    assert_eq!(fc.account_keys().await.unwrap()[0].recovery_key, None);

    let locked = server.sign_in_locked(&sc, ADA).await;
    let (_, message) = refusal(sc.unlock_account(locked.account, old).await.unwrap_err());
    assert!(message.contains("doesn't open"), "{message}");
    let unlocked = sc.unlock_account(locked.account, new).await.unwrap();
    assert!(!unlocked[0].locked);
}

/// Ada's, Bo's and Cy's daemons, each signed in to an Account of its own.
struct Three {
    server: Server,
    _daemons: [Harness; 3],
    ada: Client,
    bo: Client,
    cy: Client,
}

impl Three {
    async fn start() -> Self {
        let server = Server::start(open()).await;
        let daemons = [daemon(), daemon(), daemon()];
        let (ada, bo, cy) = (
            daemons[0].client().await,
            daemons[1].client().await,
            daemons[2].client().await,
        );
        server.sign_in(&ada, ADA).await;
        server.sign_in(&bo, BO).await;
        server.sign_in(&cy, CY).await;
        Self {
            server,
            _daemons: daemons,
            ada,
            bo,
            cy,
        }
    }

    async fn account(client: &Client) -> AccountId {
        account_of(client).await.account
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_removal_the_collaborators_who_stay_read_the_next_epoch_and_both_sides_see_one_fingerprint()
 {
    let three = Three::start().await;
    let task = three
        .ada
        .create_task_with(ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    say(&three.ada, task, "before anyone came").await;
    three
        .ada
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    three
        .ada
        .invite_collaborator(task, CY.to_owned())
        .await
        .unwrap();
    for client in [&three.bo, &three.cy] {
        until("Ada's message at a Collaborator's", || async {
            messages(client, task)
                .await
                .contains(&"before anyone came".to_owned())
                .then_some(())
        })
        .await;
    }

    // Both sides see the same key for each Account in the Task.
    let on_ada = three.ada.collaborator_keys(task).await.unwrap();
    let on_bo = three.bo.collaborator_keys(task).await.unwrap();
    assert_eq!(on_ada.len(), 3, "{on_ada:?}");
    for key in &on_ada {
        let theirs = on_bo
            .iter()
            .find(|theirs| theirs.account == key.account)
            .unwrap();
        assert_eq!(theirs.fingerprint, key.fingerprint, "{key:?}");
        assert!(!key.fingerprint.is_empty() && !key.changed, "{key:?}");
    }
    let own = three.bo.account_keys().await.unwrap();
    let bo = Three::account(&three.bo).await;
    assert_eq!(
        on_ada
            .iter()
            .find(|key| key.account == bo)
            .unwrap()
            .fingerprint,
        own[0].fingerprint
    );

    // Bo leaves; what Ada writes next is under the next epoch's key, which
    // Cy got sealed in the removal and Bo never did.
    three.ada.remove_collaborator(task, bo).await.unwrap();
    say(&three.ada, task, "after Bo left").await;
    until("the message after the removal at Cy's", || async {
        messages(&three.cy, task)
            .await
            .contains(&"after Bo left".to_owned())
            .then_some(())
    })
    .await;
    sleep(Duration::from_secs(1)).await;
    assert!(
        !messages(&three.bo, task)
            .await
            .contains(&"after Bo left".to_owned())
    );
    let (ada, cy) = (
        Three::account(&three.ada).await,
        Three::account(&three.cy).await,
    );
    let connection = rusqlite::Connection::open(three.server.database()).unwrap();
    let sealed: String = connection
        .query_row(
            "SELECT sealed FROM events WHERE removes = ?1",
            [bo.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert!(sealed.contains(&cy.to_string()), "{sealed}");
    assert!(!sealed.contains(&bo.to_string()), "{sealed}");
    let last: String = connection
        .query_row(
            "SELECT key FROM events WHERE task = ?1 AND account = ?2
             ORDER BY position DESC LIMIT 1",
            [task.to_string(), ada.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(last, "task:1");
}
