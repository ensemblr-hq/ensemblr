//! Where new things go, and picking a new Task's Account before its first
//! message (ADR 0097): the Default Account, `SetAccount`, and the warning a
//! message gets for taking a file from another Account's things.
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

use concierge_client::{Client, ClientError, NewTask, NewTaskDefaults, ReachPlace};
use concierge_core::{AccountChoice, AccountId, ApprovalMode, TaskId};
use support::server::{Server, open};
use support::{HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::time::{sleep, timeout};

const ADA: &str = "ada@example.com";

/// Long enough for a few sync rounds, so a server that was going to get
/// something has got it.
const ROUNDS: Duration = Duration::from_secs(3);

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

fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}")
}

/// Whether `client`'s daemon lists `task`, archived or not.
async fn has(client: &Client, task: TaskId) -> bool {
    let tasks = client.list_tasks(true).await.unwrap();
    tasks.iter().any(|info| info.id == task)
}

/// Sends `text` in `task` and waits for the turn to end.
async fn say(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

fn refusal(error: ClientError) -> String {
    match error {
        ClientError::Daemon(failure) => failure.message,
        other => panic!("not a refusal: {other:?}"),
    }
}

/// The Default Account `client`'s daemon answers with.
async fn default_account(client: &Client) -> AccountChoice {
    client
        .new_task_defaults()
        .await
        .unwrap()
        .defaults
        .account
        .unwrap()
}

/// Makes `account` the Default Account.
async fn set_default(
    client: &Client,
    account: AccountChoice,
) -> Result<NewTaskDefaults, ClientError> {
    let current = client.new_task_defaults().await?.defaults;
    let set = client
        .set_new_task_defaults(NewTaskDefaults {
            account: Some(account),
            ..current
        })
        .await?;
    Ok(set.defaults)
}

/// A daemon signed in to two Accounts, A first, and a Machine of each.
struct Three {
    _servers: (Server, Server),
    both: Harness,
    bc: Client,
    at_a: Client,
    at_b: Client,
    a: AccountId,
    b: AccountId,
    _harnesses: (Harness, Harness),
}

impl Three {
    async fn start() -> Self {
        let (a_server, b_server) = (Server::start(open()).await, Server::start(open()).await);
        let (both, on_a, on_b) = (
            Harness::start(&quick()),
            Harness::start(&quick()),
            Harness::start(&quick()),
        );
        let (bc, at_a, at_b) = (
            both.client().await,
            on_a.client().await,
            on_b.client().await,
        );
        let a = a_server.sign_in(&bc, ADA).await.account;
        let b = b_server.sign_in(&bc, ADA).await.account;
        a_server.sign_in(&at_a, ADA).await;
        b_server.sign_in(&at_b, ADA).await;
        Self {
            _servers: (a_server, b_server),
            both,
            bc,
            at_a,
            at_b,
            a,
            b,
            _harnesses: (on_a, on_b),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_default_account_is_the_first_one_until_picked_and_this_machine_after_leaving_it() {
    let harness = Harness::start("");
    let client = harness.client().await;
    assert_eq!(
        default_account(&client).await,
        AccountChoice::ThisMachineOnly
    );

    let (one, two) = (Server::start(open()).await, Server::start(open()).await);
    let first = one.sign_in(&client, ADA).await.account;
    let second = two.sign_in(&client, ADA).await.account;
    assert_eq!(
        default_account(&client).await,
        AccountChoice::Account(first),
        "the first Account signed in to"
    );
    // Sending back what Settings showed fixes nothing in place.
    set_default(&client, AccountChoice::Account(first))
        .await
        .unwrap();
    client.sign_out_account(first).await.unwrap();
    assert_eq!(
        default_account(&client).await,
        AccountChoice::Account(second),
        "still the first Account left, as nothing was picked"
    );

    let picked = set_default(&client, AccountChoice::Account(second))
        .await
        .unwrap();
    assert_eq!(picked.account, Some(AccountChoice::Account(second)));
    let unknown = set_default(&client, AccountChoice::Account(first))
        .await
        .unwrap_err();
    assert!(refusal(unknown).contains("isn't signed in to that Account"));
    client.sign_out_account(second).await.unwrap();
    assert_eq!(
        default_account(&client).await,
        AccountChoice::ThisMachineOnly
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_chat_goes_to_the_default_account() {
    let three = Three::start().await;
    let first = three.bc.create_task(ApprovalMode::Auto).await.unwrap();
    assert_eq!(first.account, AccountChoice::Account(three.a));
    assert!(first.can_change_account);

    set_default(&three.bc, AccountChoice::Account(three.b))
        .await
        .unwrap();
    let task = three.bc.create_task(ApprovalMode::Auto).await.unwrap();
    assert_eq!(task.account, AccountChoice::Account(three.b));
    say(&three.bc, task.id, "for work").await;

    until("the Task on B's Machine", || async {
        has(&three.at_b, task.id).await.then_some(())
    })
    .await;
    sleep(ROUNDS).await;
    assert!(!has(&three.at_a, task.id).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_tasks_account_switches_before_its_first_message_and_no_server_sees_it_before() {
    let three = Three::start().await;
    let task = three.bc.create_task(ApprovalMode::Auto).await.unwrap().id;

    three
        .bc
        .set_account(task, AccountChoice::Account(three.b))
        .await
        .unwrap();
    let listed = three.bc.list_tasks(false).await.unwrap();
    let info = listed.iter().find(|info| info.id == task).unwrap();
    assert_eq!(info.account, AccountChoice::Account(three.b));
    sleep(ROUNDS).await;
    assert!(!has(&three.at_a, task).await, "A never sees it");
    assert!(
        !has(&three.at_b, task).await,
        "B sees it only with its first message"
    );

    say(&three.bc, task, "now it goes").await;
    until("the Task on B's Machine", || async {
        has(&three.at_b, task).await.then_some(())
    })
    .await;
    sleep(ROUNDS).await;
    assert!(!has(&three.at_a, task).await);

    let fixed = three
        .bc
        .set_account(task, AccountChoice::Account(three.a))
        .await
        .unwrap_err();
    assert!(refusal(fixed).contains("has started"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_in_a_project_lives_where_the_project_does() {
    let server = Server::start(open()).await;
    let harness = Harness::start(&quick());
    let client = harness.client().await;
    server.sign_in(&client, ADA).await;
    let project = client.create_project("Taxes", Vec::new()).await.unwrap().id;
    let task = client
        .create_task_with(ApprovalMode::Auto, Some(project), Vec::new())
        .await
        .unwrap();
    assert!(!task.can_change_account);

    let switched = client
        .set_account(task.id, AccountChoice::ThisMachineOnly)
        .await
        .unwrap_err();
    let created = client
        .create_task_from(NewTask {
            project: Some(project),
            account: Some(AccountChoice::ThisMachineOnly),
            ..NewTask::default()
        })
        .await
        .unwrap_err();

    for refused in [switched, created] {
        assert!(refusal(refused).contains("lives where its Project does"));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_from_another_accounts_scratch_or_project_gets_a_warning_naming_the_server() {
    let three = Three::start().await;
    let (both, client) = (&three.both, &three.bc);
    let mine = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    let theirs = client
        .create_task_from(NewTask {
            account: Some(AccountChoice::Account(three.b)),
            ..NewTask::default()
        })
        .await
        .unwrap()
        .id;
    let local = client
        .create_task_from(NewTask {
            account: Some(AccountChoice::ThisMachineOnly),
            ..NewTask::default()
        })
        .await
        .unwrap()
        .id;
    let project = client
        .create_project_in(
            "Work",
            Vec::new(),
            Vec::new(),
            Some(AccountChoice::Account(three.b)),
        )
        .await
        .unwrap()
        .id;
    let write = |path: std::path::PathBuf| {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "text").unwrap();
        path
    };
    let paths = vec![
        write(both.scratch(theirs).join("plan.md")),
        write(both.project_directory(project).join("brief.md")),
        write(
            both.data()
                .join("memory")
                .join(project.to_string())
                .join("note.md"),
        ),
        write(both.scratch(mine).join("own.md")),
        write(both.home().join("loose.md")),
    ];

    let warnings = client.account_reach(mine, paths.clone()).await.unwrap();
    let from_local = client.account_reach(local, paths).await.unwrap();

    let a_server = three
        .bc
        .accounts()
        .await
        .unwrap()
        .accounts
        .into_iter()
        .find(|entry| entry.account == three.a)
        .unwrap()
        .server;
    let places: Vec<Option<ReachPlace>> = warnings
        .iter()
        .map(|warning| warning.as_ref().map(|warning| warning.place))
        .collect();
    assert_eq!(
        places,
        [
            Some(ReachPlace::Scratch),
            Some(ReachPlace::ProjectFiles),
            Some(ReachPlace::Memory),
            None,
            None,
        ]
    );
    for warning in warnings.iter().flatten() {
        assert_eq!(warning.from, AccountChoice::Account(three.b));
        assert_eq!(warning.server, a_server, "the server the file goes to");
    }
    assert!(from_local.iter().all(Option::is_none), "{from_local:?}");
}
