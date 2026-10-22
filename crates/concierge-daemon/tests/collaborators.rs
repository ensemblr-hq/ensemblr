//! Two Accounts on one Sync server share a Task (ADR 0066): the Account
//! that started it invites the other, whose Machine gets the Task at
//! Sandboxed with Ask, sends a turn that runs on its own `claude`, and is
//! named as its sender on the inviter's Machine. A Task in a Project can't
//! be shared, and a removed Collaborator's Machine stops receiving the Task.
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

use concierge_client::{Author, Client, ClientError, Entry, EntryKind, TaskInfo, Update};
use concierge_core::{AccessLevel, AccountId, ApprovalMode, TaskId};
use support::server::{Server, open};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";
const BO: &str = "bo@example.com";

/// A turn that answers at once.
fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}")
}

/// Ada's daemon and Bo's, each signed in to an Account of its own on one
/// server. Bo's runs below Full access through the stand-in sandbox.
struct Two {
    server: Server,
    ada: Harness,
    bo: Harness,
    ac: Client,
    bc: Client,
}

impl Two {
    async fn start() -> Self {
        let server = Server::start(open()).await;
        let scenario = quick();
        let ada = Harness::with(&Fake {
            scenario: &scenario,
            sandbox: true,
            ..Fake::default()
        });
        let bo = Harness::with(&Fake {
            scenario: &scenario,
            sandbox: true,
            ..Fake::default()
        });
        let ac = ada.client().await;
        let bc = bo.client().await;
        server.sign_in(&ac, ADA).await;
        server.sign_in(&bc, BO).await;
        Self {
            server,
            ada,
            bo,
            ac,
            bc,
        }
    }
}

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

/// What `client` has of `task`'s history, or `None` while it has none.
async fn history(client: &Client, task: TaskId) -> Option<Vec<Entry>> {
    let (entries, _subscription) = client.attach(task).await.ok()?;
    Some(entries)
}

/// The user's messages in `entries`, each with who sent it.
fn sent(entries: &[Entry]) -> Vec<(String, Option<String>)> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message {
                author: Author::User,
                text,
                sender,
                ..
            } => Some((text.clone(), sender.clone())),
            _ => None,
        })
        .collect()
}

/// Sends `text` in `task`, past Folders this Machine hasn't mapped, and
/// waits for the turn to end.
async fn say(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client
        .send_message_past_unmapped(task, text, Vec::new(), true)
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// `task` as `client`'s Task list has it, once it does.
async fn listed(client: &Client, task: TaskId) -> TaskInfo {
    until("the Task in the Task list", || async {
        client
            .list_tasks(false)
            .await
            .unwrap()
            .into_iter()
            .find(|info| info.id == task)
    })
    .await
}

/// Bo's Account, as Ada's Task lists its Collaborators.
async fn collaborator(client: &Client, task: TaskId) -> AccountId {
    let subscription = client.subscribe_task(task).await.unwrap();
    let sharing = &subscription.state().sharing;
    assert_eq!(sharing.owner, None, "{sharing:?}");
    let found = sharing
        .collaborators
        .iter()
        .find(|collaborator| collaborator.email == BO)
        .unwrap_or_else(|| panic!("Bo isn't a Collaborator: {sharing:?}"));
    found.account
}

/// The message a refused request came with.
fn refusal(error: ClientError) -> String {
    match error {
        ClientError::Daemon(failure) => failure.message,
        other => panic!("not a refusal: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collaborator_gets_the_task_sandboxed_and_sends_a_turn_from_their_own_machine() {
    let two = Two::start().await;
    let folder = two.ada.folder("Taxes");
    let task = two
        .ac
        .create_task_with(ApprovalMode::Auto, None, vec![folder.clone()])
        .await
        .unwrap()
        .id;
    say(&two.ac, task, "from Ada").await;

    two.ac
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    let bo_account = collaborator(&two.ac, task).await;

    // Bo's Machine has the Task, with Bo's own settings: Sandboxed, Ask.
    let theirs = listed(&two.bc, task).await;
    assert_eq!(theirs.access, AccessLevel::Sandboxed);
    assert_eq!(theirs.approval_mode, ApprovalMode::Ask);
    let subscription = two.bc.subscribe_task(task).await.unwrap();
    assert_eq!(
        subscription.state().sharing.owner.as_deref(),
        Some(ADA),
        "{:?}",
        subscription.state().sharing
    );
    drop(subscription);
    until("Ada's message on Bo's Machine", || async {
        let entries = history(&two.bc, task).await?;
        sent(&entries)
            .contains(&("from Ada".to_owned(), Some(ADA.to_owned())))
            .then_some(())
    })
    .await;

    say(&two.bc, task, "from Bo").await;

    // The turn ran on Bo's `claude`, in a sandbox, without Ada's Folder.
    assert_eq!(two.ada.started().len(), 1);
    assert_eq!(two.bo.started().len(), 1);
    let sandbox = two.bo.sandbox_arguments().expect("Bo's turn ran sandboxed");
    let ada_folder = folder.display().to_string();
    assert!(
        sandbox
            .iter()
            .all(|argument| !argument.contains(&ada_folder)),
        "{sandbox:?}"
    );
    // Ada's Machine names Bo as the sender of Bo's message, and nobody as
    // the sender of hers.
    let entries = until("Bo's message on Ada's Machine", || async {
        let entries = history(&two.ac, task).await?;
        (sent(&entries).len() == 2).then_some(entries)
    })
    .await;
    assert_eq!(
        sent(&entries),
        [
            ("from Ada".to_owned(), None),
            ("from Bo".to_owned(), Some(BO.to_owned())),
        ]
    );

    // Ada removes Bo: Bo's Machine says so, refuses another message, and
    // gets nothing Ada writes after.
    two.ac.remove_collaborator(task, bo_account).await.unwrap();
    until("Bo's Machine hearing of the removal", || async {
        let subscription = two.bc.subscribe_task(task).await.ok()?;
        subscription.state().sharing.removed.then_some(())
    })
    .await;
    let refused = two
        .bc
        .send_message(task, "still here?", Vec::new())
        .await
        .unwrap_err();
    assert!(refusal(refused).contains("removed you"));
    say(&two.ac, task, "after Bo left").await;
    sleep(Duration::from_secs(2)).await;
    let entries = history(&two.bc, task).await.unwrap();
    assert!(
        !sent(&entries)
            .iter()
            .any(|(text, _)| text == "after Bo left"),
        "{:?}",
        sent(&entries)
    );
    drop(two.server);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_in_a_project_cant_be_shared() {
    let two = Two::start().await;
    let project = two.ac.create_project("Taxes", Vec::new()).await.unwrap();
    let task = two
        .ac
        .create_task_with(ApprovalMode::Auto, Some(project.id), Vec::new())
        .await
        .unwrap()
        .id;

    let refused = two
        .ac
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap_err();

    assert!(refusal(refused).contains("out of its Project"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_task_cant_move_into_a_project_and_an_unknown_address_is_named() {
    let two = Two::start().await;
    let task = two.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    // A Task reaches the Account, and can be shared, with its first
    // message (ADR 0097).
    say(&two.ac, task, "the first message").await;

    let unknown = two
        .ac
        .invite_collaborator(task, "carol@example.com".to_owned())
        .await
        .unwrap_err();
    assert!(refusal(unknown).contains("No Account on"));

    two.ac
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    let project = two.ac.create_project("Taxes", Vec::new()).await.unwrap();
    let refused = two.ac.move_task(task, Some(project.id)).await.unwrap_err();

    assert!(refusal(refused).contains("can't go into a Project"));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_inviter_sees_a_collaborator_typing_until_they_stop() {
    let two = Two::start().await;
    let task = two.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    // A Task reaches the Account, and can be shared, with its first
    // message (ADR 0097).
    say(&two.ac, task, "the first message").await;
    two.ac
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    listed(&two.bc, task).await;
    let mut watching = two.ac.subscribe_task(task).await.unwrap();
    // Bo's Machine knows the Task is shared once it has the invitation.
    until("Bo's Machine knowing the Task is shared", || async {
        let subscription = two.bc.subscribe_task(task).await.ok()?;
        subscription.state().sharing.is_shared().then_some(())
    })
    .await;

    two.bc.set_typing(task, true).await.unwrap();
    let typing =
        |update: &Update| matches!(update, Update::TypingChanged { typing } if typing == &[BO]);
    updates_until(&mut watching, typing).await;

    two.bc.set_typing(task, false).await.unwrap();
    let stopped =
        |update: &Update| matches!(update, Update::TypingChanged { typing } if typing.is_empty());
    updates_until(&mut watching, stopped).await;
}

/// Waits until `client`'s Machine knows Ada started `task`.
async fn invited_by_ada(client: &Client, task: TaskId) {
    until("the inviter on the Collaborator's Machine", || async {
        let subscription = client.subscribe_task(task).await.ok()?;
        (subscription.state().sharing.owner.as_deref() == Some(ADA)).then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_account_that_started_a_shared_task_changes_its_folders() {
    let two = Two::start().await;
    let folder = two.ada.folder("Taxes");
    let task = two
        .ac
        .create_task_with(ApprovalMode::Auto, None, vec![folder.clone()])
        .await
        .unwrap()
        .id;
    // A Task reaches the Account, and can be shared, with its first
    // message (ADR 0097).
    say(&two.ac, task, "the first message").await;
    two.ac
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    invited_by_ada(&two.bc, task).await;

    let attach = two
        .bc
        .attach_folder(task, two.bo.folder("Notes"))
        .await
        .unwrap_err();
    let detach = two.bc.detach_folder(task, folder).await.unwrap_err();

    assert!(
        refusal(attach)
            .contains("Only ada@example.com, who started this Task, can change its Folders")
    );
    assert!(refusal(detach).contains("can change its Folders"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_collaborators_machine_drops_the_task_when_it_signs_out() {
    let two = Two::start().await;
    let task = two.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    // A Task reaches the Account, and can be shared, with its first
    // message (ADR 0097).
    say(&two.ac, task, "the first message").await;
    two.ac
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    let bo_account = collaborator(&two.ac, task).await;
    invited_by_ada(&two.bc, task).await;
    two.ac.remove_collaborator(task, bo_account).await.unwrap();
    until("Bo's Machine hearing of the removal", || async {
        let subscription = two.bc.subscribe_task(task).await.ok()?;
        subscription.state().sharing.removed.then_some(())
    })
    .await;

    let account = two.bc.accounts().await.unwrap().accounts[0].account;
    two.bc.sign_out_account(account).await.unwrap();

    // Signing out takes the Account's Tasks off the Machine, one shared with
    // it included (ADR 0097); signing in again brings back what the server
    // still gives it, which the removal left out.
    until("the Task gone from Bo's Machine", || async {
        let tasks = two.bc.list_tasks(true).await.unwrap();
        tasks.iter().all(|info| info.id != task).then_some(())
    })
    .await;
    assert!(two.bc.subscribe_task(task).await.is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_account_that_started_a_task_may_remove_it_from_the_server() {
    let two = Two::start().await;
    let task = two.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    // A Task reaches the Account, and can be shared, with its first
    // message (ADR 0097).
    say(&two.ac, task, "the first message").await;
    two.ac
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    listed(&two.bc, task).await;
    two.bc.delete_task(task).await.unwrap();

    let refused = refusal(two.bc.remove_from_server(task).await.unwrap_err());

    assert_eq!(
        refused,
        "Only the Account that started this Task can remove it from the server."
    );
    // Ada's own copy is hers to remove.
    two.ac.delete_task(task).await.unwrap();
    two.ac.remove_from_server(task).await.unwrap();
}
