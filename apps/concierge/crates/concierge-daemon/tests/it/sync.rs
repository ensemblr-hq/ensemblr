//! Two Machines of one Account, each a daemon with its own data directory,
//! sync through one Sync server on loopback (ADR 0073, 0077, 0078): what
//! one writes reaches the other, each continues the other's Tasks, a
//! message written while the other runs a turn waits, and "Run now" goes to
//! the Automation's Run machines (ADR 0092).
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

use std::fs;
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::support::server::{Network, OffsetClock, Server, open};
use crate::support::{
    Fake, Gate, HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until,
};
use base64::Engine as _;
use chrono::TimeDelta;
use concierge_client::{
    AccountEntry, AutomationInfo, AutomationSpec, Client, Entry, EntryKind, HeldMessage, RunCause,
    RunMachinesSpec, SendOutcome, TaskEvent, TaskListEvent, TaskStatus, TaskSubscription,
    TriggerSpec, TurnOutcome, Update,
};
use concierge_core::{
    AccessLevel, ApprovalMode, AutomationId, EmailAddress, MachineId, SignInCode, TaskId,
};
use ensemblr_crypto::{
    AccountKey, RecoveryKey, WrappedKey, account_events_key, project_key, task_key, unwrap,
};
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::{MachineToken, PullRequest, SignInRequest};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const ADA: &str = "ada@example.com";

/// What starts a turn: the init line.
const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// What `claude` says in a turn: "Hello".
const ANSWER: &str = "> {\"type\":\"assistant\",\"message\":{\"id\":\"m1\",\"content\":[{\"type\":\"text\",\"text\":\"Hello\"}]},\"session_id\":\"{{session_id}}\",\"parent_tool_use_id\":null}\n";

/// What ends a turn.
const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"Hello\",\"session_id\":\"{{session_id}}\"}\n";

/// A turn that answers at once.
fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}")
}

/// A turn that waits at `gate` before it answers, so the test decides how
/// long it lasts.
fn gated(gate: &Gate) -> String {
    format!("{HANDSHAKE}<\n{INIT}{}{ANSWER}{RESULT}", gate.wait())
}

/// Two turns, each waiting at a gate of its own before it answers: the
/// second reads its message once the first ends, so a message written during
/// the first waits for `claude` behind it.
fn two_gated(first: &Gate, second: &Gate) -> String {
    format!(
        "{HANDSHAKE}<\n{INIT}{}{ANSWER}{RESULT}<\n{INIT}{}{ANSWER}{RESULT}",
        first.wait(),
        second.wait()
    )
}

/// A turn that waits for the daemon to interrupt it, then answers the
/// interrupt and ends: a turn that stops when it is told to.
fn until_interrupted() -> String {
    format!(
        "{HANDSHAKE}<\n{INIT}<\n> {{\"type\":\"control_response\",\"response\":{{\"subtype\":\"success\",\"request_id\":\"{{{{request_id}}}}\",\"response\":{{}}}}}}\n{ANSWER}{RESULT}"
    )
}

/// A turn that writes `text` to `name` in `scratch`, then answers.
fn writes(scratch: &Path, name: &str, text: &str) -> String {
    format!(
        "{HANDSHAKE}<\n{INIT}run mkdir -p '{dir}' && printf '%s' '{text}' > '{file}'\n{ANSWER}{RESULT}",
        dir = scratch.display(),
        file = scratch.join(name).display()
    )
}

/// Two daemons signed in to one Account on one server.
struct Pair {
    server: Server,
    a: Harness,
    b: Harness,
    ac: Client,
    bc: Client,
    a_id: MachineId,
    b_id: MachineId,
}

impl Pair {
    /// `a` and `b` play the scenarios they are given.
    async fn start(a: &str, b: &str) -> Self {
        Self::on(Server::start(open()).await, a, b).await
    }

    async fn on(server: Server, a: &str, b: &str) -> Self {
        let a = Fake {
            scenario: a,
            ..Fake::default()
        };
        let b = Fake {
            scenario: b,
            ..Fake::default()
        };
        Self::with(server, &a, &b).await
    }

    async fn with(server: Server, a: &Fake<'_>, b: &Fake<'_>) -> Self {
        let a = Harness::with(a);
        let b = Harness::with(b);
        let ac = a.client().await;
        let bc = b.client().await;
        let a_id = this(&server.sign_in(&ac, ADA).await);
        let b_id = this(&server.sign_in(&bc, ADA).await);
        Self {
            server,
            a,
            b,
            ac,
            bc,
            a_id,
            b_id,
        }
    }
}

/// A third Machine of the Account that only looks at what the server holds,
/// so a test can see what the server knows at the moment a turn ends.
struct Probe {
    client: SyncClient,
    token: MachineToken,
    /// The Account key, opened with the Recovery key the Account was made
    /// with (ADR 0098).
    key: AccountKey,
}

impl Probe {
    async fn join(server: &Server) -> Self {
        let client = SyncClient::new(ServerAddress::parse(&server.address()).unwrap());
        let email = EmailAddress::parse(ADA).unwrap();
        client.request_code(&email).await.unwrap();
        let code = SignInCode::parse(&server.code(ADA)).unwrap();
        let signed = client
            .sign_in(&SignInRequest {
                email,
                code,
                machine: MachineId::from_uuid(Uuid::from_u128(0x0b5e)),
                machine_name: "probe".to_owned(),
                new_account_keys: None,
            })
            .await
            .unwrap();
        let wrapped = WrappedKey::from_base64(&signed.wrapped_key.unwrap()).unwrap();
        let recovery = RecoveryKey::parse(&server.recovery_key(ADA).unwrap()).unwrap();
        Self {
            client,
            token: signed.token,
            key: unwrap(&wrapped, &recovery).unwrap(),
        }
    }

    /// Whether the server says a Machine runs a turn in `task`.
    async fn runs(&self, task: TaskId) -> bool {
        let turns = self.client.turns(&self.token).await.unwrap().turns;
        turns.iter().any(|turn| turn.task == task.uuid())
    }

    /// Whether the events the server holds say `text`.
    async fn holds(&self, text: &str) -> bool {
        let pulled = self
            .client
            .pull(
                &self.token,
                &PullRequest {
                    holds: Vec::new(),
                    shared_applied: None,
                    removed_after: None,
                },
            )
            .await
            .unwrap();
        pulled.events.iter().any(|event| {
            // The payload is the event's JSON, encrypted (ADR 0098).
            let key = match event.key.split_once(':') {
                Some(("task", epoch)) => {
                    task_key(&self.key, event.task.unwrap(), epoch.parse().unwrap())
                }
                Some(("project", project)) => project_key(&self.key, project.parse().unwrap()),
                _ => account_events_key(&self.key),
            };
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(&event.payload)
                .unwrap();
            key.open(
                event.machine.uuid(),
                event.sequence,
                &event.associated_data(),
                &bytes,
            )
            .is_ok_and(|plain| String::from_utf8_lossy(&plain).contains(text))
        })
    }
}

/// The id of the Machine the account lists as this one.
fn this(account: &AccountEntry) -> MachineId {
    account
        .machines
        .iter()
        .find(|machine| machine.this)
        .unwrap()
        .id
}

/// The one Account `client`'s daemon is signed in to.
async fn signed_in(client: &Client) -> AccountEntry {
    let status = client.accounts().await.unwrap();
    assert_eq!(status.accounts.len(), 1, "{status:?}");
    status.accounts[0].clone()
}

/// Waits until `client`'s daemon has `project`.
async fn project_on(client: &Client, project: concierge_core::ProjectId) {
    until("the Project there", || async {
        let projects = client.list_projects().await.unwrap();
        projects.iter().any(|info| info.id == project).then_some(())
    })
    .await;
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

/// What `client` has of `task`'s history, oldest first, or `None` while it
/// has none of it.
async fn history(client: &Client, task: TaskId) -> Option<Vec<Entry>> {
    let (entries, _subscription) = client.attach(task).await.ok()?;
    Some(entries)
}

/// The texts of the messages and notices in `entries`, with who wrote the
/// messages.
fn said(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message { author, text, .. } => Some(format!("{author:?}: {text}")),
            EntryKind::Notice { text, .. } => Some(format!("notice: {text}")),
            _ => None,
        })
        .collect()
}

/// What the held messages say.
fn texts(held: &[HeldMessage]) -> Vec<&str> {
    held.iter().map(|message| message.text.as_str()).collect()
}

/// Sends `text` in `task` and waits for the turn to end.
async fn say(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// Waits until `client` says its Task list holds `task` and `check` likes it.
async fn listed_with(
    client: &Client,
    task: TaskId,
    check: impl Fn(&concierge_client::TaskInfo) -> bool,
) -> concierge_client::TaskInfo {
    until("the Task in the Task list", || async {
        client
            .list_tasks(false)
            .await
            .unwrap()
            .into_iter()
            .find(|info| info.id == task && check(info))
    })
    .await
}

/// The next of `subscription`'s updates that `pick` takes.
async fn update_where<T>(
    subscription: &mut TaskSubscription,
    pick: impl Fn(&Update) -> Option<T>,
) -> T {
    loop {
        match timeout(PATIENCE, subscription.next())
            .await
            .expect("an event in time")
            .expect("a working subscription")
        {
            TaskEvent::Update(update) => {
                if let Some(found) = pick(&update) {
                    return found;
                }
            }
            other => panic!("expected an update, got {other:?}"),
        }
    }
}

fn spec(name: &str) -> AutomationSpec {
    AutomationSpec {
        name: name.to_owned(),
        prompt: "Summarize the receipts".to_owned(),
        project: None,
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::LoginOrWake,
        machines: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_and_a_task_made_on_one_machine_appear_on_the_other_with_their_history() {
    let pair = Pair::start(&quick(), &quick()).await;
    let mut list = pair.bc.subscribe_task_list().await.unwrap();

    let project = pair.ac.create_project("Taxes", Vec::new()).await.unwrap();
    let task = pair
        .ac
        .create_task_with(ApprovalMode::Auto, Some(project.id), Vec::new())
        .await
        .unwrap();
    say(&pair.ac, task.id, "file my return").await;

    // The Task list of the other Machine hears of both as they arrive.
    let (mut saw_project, mut saw_task) = (false, false);
    while !(saw_project && saw_task) {
        match timeout(PATIENCE, list.next())
            .await
            .expect("a list update in time")
            .unwrap()
        {
            TaskListEvent::ProjectsChanged => saw_project = true,
            TaskListEvent::Changed(changed) if changed.id == task.id => {
                assert_eq!(changed.project, Some(project.id));
                saw_task = true;
            }
            _ => {}
        }
    }
    let projects = pair.bc.list_projects().await.unwrap();
    assert!(
        projects
            .iter()
            .any(|known| known.id == project.id && known.name == "Taxes")
    );

    let entries = until("A's history on B", || async {
        let entries = history(&pair.bc, task.id).await?;
        said(&entries)
            .contains(&"Claude: Hello".to_owned())
            .then_some(entries)
    })
    .await;
    assert_eq!(
        said(&entries),
        [
            "User: file my return".to_owned(),
            "Claude: Hello".to_owned()
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn each_machine_continues_a_task_the_other_started() {
    let pair = Pair::start(&quick(), &quick()).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&pair.ac, task, "first, from A").await;

    until("A's turn on B", || async {
        let entries = history(&pair.bc, task).await?;
        said(&entries)
            .contains(&"Claude: Hello".to_owned())
            .then_some(())
    })
    .await;
    say(&pair.bc, task, "second, from B").await;

    until("B's turn on A", || async {
        let entries = history(&pair.ac, task).await?;
        (said(&entries)
            .iter()
            .filter(|line| *line == "Claude: Hello")
            .count()
            == 2)
            .then_some(())
    })
    .await;
    say(&pair.ac, task, "third, from A").await;

    let expected = [
        "User: first, from A",
        "Claude: Hello",
        "User: second, from B",
        "Claude: Hello",
        "User: third, from A",
        "Claude: Hello",
    ];
    for client in [&pair.ac, &pair.bc] {
        let entries = until("all three turns", || async {
            let entries = history(client, task).await?;
            (said(&entries).len() == expected.len()).then_some(entries)
        })
        .await;
        assert_eq!(said(&entries), expected);
    }
    // Each ran the turns it was asked for, and no others.
    assert_eq!(pair.a.started().len(), 2);
    assert_eq!(pair.b.started().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_was_off_while_the_other_worked_catches_up_when_it_starts() {
    let mut pair = Pair::start(&quick(), &quick()).await;
    pair.b.stop().await;

    // Each message gets a Task of its own: the fake `claude` answers one.
    let project = pair.ac.create_project("Taxes", Vec::new()).await.unwrap();
    let mut tasks = Vec::new();
    for text in ["while you were away", "and again"] {
        let task = pair
            .ac
            .create_task_with(ApprovalMode::Auto, Some(project.id), Vec::new())
            .await
            .unwrap()
            .id;
        say(&pair.ac, task, text).await;
        tasks.push((task, text));
    }

    pair.b.restart();
    let bc = pair.b.client().await;
    for (task, text) in tasks {
        let entries = until("B catching up", || async {
            let entries = history(&bc, task).await?;
            (said(&entries).len() == 2).then_some(entries)
        })
        .await;
        assert_eq!(
            said(&entries),
            [format!("User: {text}"), "Claude: Hello".to_owned()]
        );
    }
    assert!(
        bc.list_projects()
            .await
            .unwrap()
            .iter()
            .any(|known| known.id == project.id)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_written_while_the_other_machine_runs_a_turn_waits_then_runs_here() {
    let gate = Gate::new();
    let pair = Pair::start(&gated(&gate), &quick()).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    let sent = pair
        .ac
        .send_message(task, "the slow one, from A", Vec::new())
        .await
        .unwrap();
    assert_eq!(sent, SendOutcome::Sent);

    // B shows the Task at work on A.
    let info = listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;
    assert!(
        matches!(info.status, TaskStatus::Elsewhere { .. }),
        "{info:?}"
    );
    let mut subscription = pair.bc.subscribe_task(task).await.unwrap();
    assert!(subscription.state().task.status.is_elsewhere());

    // Its message waits: answered as held, told to the subscriber, not
    // recorded, not sent.
    let outcome = pair
        .bc
        .send_message(task, "mine, from B", Vec::new())
        .await
        .unwrap();
    assert_eq!(outcome, SendOutcome::Held);
    let held = update_where(&mut subscription, |update| match update {
        Update::HeldChanged { held } => Some(held.clone()),
        _ => None,
    })
    .await;
    assert_eq!(texts(&held), ["mine, from B"]);
    let waiting = pair.bc.subscribe_task(task).await.unwrap();
    assert_eq!(texts(&waiting.state().held), ["mine, from B"]);
    assert_eq!(pair.b.started(), Vec::<u32>::new());
    let restart = pair.bc.restart_daemon(false).await.unwrap();
    assert_eq!(restart, 1);
    pair.bc.cancel_daemon_restart().await.unwrap();

    // Once A's turn ends it runs here, on B, and nowhere else.
    gate.open();
    update_where(&mut subscription, |update| match update {
        Update::HeldChanged { held } if held.is_empty() => Some(()),
        _ => None,
    })
    .await;
    updates_until(&mut subscription, turn_finished).await;
    let entries = until("the message in B's history", || async {
        let entries = history(&pair.bc, task).await?;
        said(&entries)
            .contains(&"User: mine, from B".to_owned())
            .then_some(entries)
    })
    .await;
    assert!(said(&entries).contains(&"User: the slow one, from A".to_owned()));
    assert_eq!(pair.b.started().len(), 1);
    listed_with(&pair.bc, task, |info| info.status == TaskStatus::Idle).await;
    assert_eq!(pair.bc.restart_daemon(false).await.unwrap(), 0);
    pair.bc.cancel_daemon_restart().await.unwrap();
    assert!(
        format!("{:?}", pair.b.stdin()).contains("mine, from B"),
        "B ran its own message"
    );
    assert!(
        !format!("{:?}", pair.a.stdin()).contains("mine, from B"),
        "A never saw it"
    );
}

/// Both accepted large rows remain visible while their complete text waits for exact delivery.
#[tokio::test(flavor = "multi_thread")]
async fn two_large_messages_stay_visible() {
    let gate = Gate::new();
    let both_messages = format!("{HANDSHAKE}<\n{INIT}<\n{ANSWER}{RESULT}");
    let pair = Pair::start(&gated(&gate), &both_messages).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.ac
        .send_message(task, "waiting on A", Vec::new())
        .await
        .unwrap();
    listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;
    let first = format!("first {}", "é".repeat(9 * 1024 * 1024 / 2));
    let second = format!("second {}", "x".repeat(9 * 1024 * 1024));
    let receipt = pair.b.folder("receipts").join("receipt.txt");
    fs::write(&receipt, "total: 12").unwrap();
    let mut waiting = pair.bc.subscribe_task(task).await.unwrap();
    assert_eq!(
        pair.bc
            .send_message(task, &first, vec![receipt])
            .await
            .unwrap(),
        SendOutcome::Held
    );
    let first_view = update_where(&mut waiting, |update| match update {
        Update::HeldChanged { held } if held.len() == 1 => Some(held.clone()),
        _ => None,
    })
    .await;
    let copies = first_view[0].attachments.clone();
    assert_eq!(copies.len(), 1);
    assert_eq!(fs::read_to_string(&copies[0]).unwrap(), "total: 12");
    assert_eq!(
        pair.bc
            .send_message(task, &second, Vec::new())
            .await
            .unwrap(),
        SendOutcome::Held
    );
    let held = update_where(&mut waiting, |update| match update {
        Update::HeldChanged { held } if held.len() == 2 => Some(held.clone()),
        _ => None,
    })
    .await;
    assert!(held[0].text.starts_with("first ") && held[0].text.ends_with('…'));
    assert!(held[1].text.starts_with("second ") && held[1].text.ends_with('…'));
    assert_eq!(held[0].attachments, copies);
    assert!(held.iter().map(|message| message.text.len()).sum::<usize>() <= 1 << 20);
    let fresh = pair.bc.subscribe_task(task).await.unwrap();
    assert_eq!(fresh.state().held, held);
    gate.open();
    update_where(&mut waiting, |update| match update {
        Update::HeldChanged { held } if held.is_empty() => Some(()),
        _ => None,
    })
    .await;
    updates_until(&mut waiting, turn_finished).await;
    let delivered = format!("{:?}", pair.b.stdin());
    assert!(delivered.contains(&first));
    assert!(delivered.contains(&second));
    listed_with(&pair.bc, task, |info| info.status == TaskStatus::Idle).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_that_waits_and_is_stopped_is_dropped_with_a_notice_and_its_copies() {
    let gate = Gate::new();
    let pair = Pair::start(&gated(&gate), &quick()).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.ac
        .send_message(task, "the slow one, from A", Vec::new())
        .await
        .unwrap();
    listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;
    let receipt = pair.b.folder("receipts").join("receipt.txt");
    fs::write(&receipt, "total: 12").unwrap();
    let mut subscription = pair.bc.subscribe_task(task).await.unwrap();

    let outcome = pair
        .bc
        .send_message(task, "mine, from B", vec![receipt])
        .await
        .unwrap();
    assert_eq!(outcome, SendOutcome::Held);
    let held = update_where(&mut subscription, |update| match update {
        Update::HeldChanged { held } => Some(held.clone()),
        _ => None,
    })
    .await;
    let copy = held[0].attachments[0].clone();
    assert!(copy.exists(), "the copy waits with the message");

    // Stopping the Task drops what it holds.
    pair.bc.interrupt(task).await.unwrap();

    let updates = updates_until(
        &mut subscription,
        |update| matches!(update, Update::HeldChanged { held } if held.is_empty()),
    )
    .await;
    let notice = updates
        .iter()
        .find_map(|update| match update {
            Update::Entry { entry } => match &entry.kind {
                EntryKind::Notice { text, .. } => Some(text.clone()),
                _ => None,
            },
            _ => None,
        })
        .expect("a notice before the list emptied");
    assert!(
        notice.starts_with("A message written while ")
            && notice.contains(" ran the turn was dropped"),
        "{notice}"
    );
    assert!(notice.contains("“mine, from B”"), "{notice}");
    assert!(
        !copy.exists(),
        "its copy was removed before the list emptied"
    );
    // Nothing was recorded for it, and nothing runs on B.
    let entries = history(&pair.bc, task).await.unwrap();
    assert!(
        !said(&entries).contains(&"User: mine, from B".to_owned()),
        "{:?}",
        said(&entries)
    );
    assert_eq!(pair.b.started(), Vec::<u32>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forced_restart_preserves_the_notice_for_an_acknowledged_held_message() {
    let gate = Gate::new();
    let mut pair = Pair::start(&gated(&gate), &quick()).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.ac
        .send_message(task, "the slow one, from A", Vec::new())
        .await
        .unwrap();
    listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;
    assert_eq!(
        pair.bc
            .send_message(task, "waiting on B", Vec::new())
            .await
            .unwrap(),
        SendOutcome::Held
    );
    assert_eq!(pair.bc.restart_daemon(true).await.unwrap(), 0);
    timeout(PATIENCE, pair.b.daemon().restart_due())
        .await
        .unwrap();
    pair.b.stop().await;
    pair.b.restart();
    let client = pair.b.client().await;
    let entries = history(&client, task).await.unwrap();
    assert!(entries.iter().any(|entry| matches!(
        &entry.kind, EntryKind::Notice { text, .. } if text.contains("“waiting on B”")
    )));
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_written_during_a_turn_keeps_the_task_leased_until_the_turn_it_waits_for_ends() {
    let (first, second) = (Gate::new(), Gate::new());
    let pair = Pair::start(&two_gated(&first, &second), &quick()).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.ac
        .send_message(task, "the first, from A", Vec::new())
        .await
        .unwrap();
    // Written while the first turn runs: `claude` takes it once that ends.
    pair.ac
        .send_message(task, "the second, from A", Vec::new())
        .await
        .unwrap();
    listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;

    // The first turn ends and its answer reaches B, but A has more to do.
    first.open();
    until("A's first answer on B", || async {
        let entries = history(&pair.bc, task).await?;
        said(&entries)
            .contains(&"Claude: Hello".to_owned())
            .then_some(())
    })
    .await;
    let info = listed_with(&pair.bc, task, |_| true).await;
    assert!(
        info.status.is_elsewhere(),
        "the lease went back with work still queued: {info:?}"
    );
    let outcome = pair
        .bc
        .send_message(task, "mine, from B", Vec::new())
        .await
        .unwrap();
    assert_eq!(outcome, SendOutcome::Held);
    assert_eq!(pair.b.started(), Vec::<u32>::new());

    // Only when the last turn ends does the Task go to B.
    second.open();
    until("B's turn", || async {
        (pair.b.started().len() == 1 && format!("{:?}", pair.b.stdin()).contains("mine, from B"))
            .then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_has_sent_its_events_to_the_server_before_anyone_hears_it_ended() {
    let gate = Gate::new();
    let pair = Pair::start(&gated(&gate), &quick()).await;
    let probe = Probe::join(&pair.server).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.ac.send_message(task, "go", Vec::new()).await.unwrap();
    until("the turn on the server", || async {
        probe.runs(task).await.then_some(())
    })
    .await;
    assert!(!probe.holds("Hello").await, "the answer isn't written yet");

    gate.open();

    // The moment the server lets the turn go, it holds what the turn said.
    until("the turn to end on the server", || async {
        (!probe.runs(task).await).then_some(())
    })
    .await;
    assert!(
        probe.holds("Hello").await,
        "the lease went back before the turn's events were sent"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_that_follows_one_at_once_keeps_the_lease_the_first_was_giving_back() {
    let gate = Gate::new();
    let scenario = format!(
        "{HANDSHAKE}<\n{INIT}{ANSWER}{RESULT}<\n{INIT}{}{ANSWER}{RESULT}",
        gate.wait()
    );
    let pair = Pair::start(&scenario, &quick()).await;
    let probe = Probe::join(&pair.server).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&pair.ac, task, "the first, from A").await;
    // The next turn starts while the first one's lease is still on its way
    // back: it takes it over, and the first one's release leaves it alone.
    pair.ac
        .send_message(task, "the second, from A", Vec::new())
        .await
        .unwrap();

    // The second turn holds at the gate. However the two turns' leases
    // were passed on, the server says A runs it all that time.
    for _ in 0..30 {
        assert!(probe.runs(task).await, "the second turn lost its lease");
        sleep(Duration::from_millis(50)).await;
    }
    let outcome = pair
        .bc
        .send_message(task, "mine, from B", Vec::new())
        .await
        .unwrap();
    assert_eq!(outcome, SendOutcome::Held);
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_lease_that_runs_out_cuts_the_turn_off_and_the_next_machine_says_so() {
    let clock = Arc::new(ensemblr_server::ManualClock::new());
    let server = Server::start_with_clock(open(), clock.clone()).await;
    // A renews its lease every few seconds: long enough for B to take the
    // Task over first, short enough to find it taken soon after.
    // B's turn is still at work when A's renewal comes: one that had ended
    // would leave the Task free, and A would carry on under a new lease.
    let b_gate = Gate::new();
    let (a_plays, b_plays) = (until_interrupted(), gated(&b_gate));
    let a = Fake {
        scenario: &a_plays,
        turn_renewal: Some(Duration::from_secs(4)),
        ..Fake::default()
    };
    let b = Fake {
        scenario: &b_plays,
        ..Fake::default()
    };
    let pair = Pair::with(server, &a, &b).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    let mut watching = pair.ac.subscribe_task(task).await.unwrap();
    pair.ac
        .send_message(task, "the turn that stops answering", Vec::new())
        .await
        .unwrap();
    listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;
    let a_claude = until("A's claude", || async { pair.a.started().first().copied() }).await;

    // A stops answering: its lease runs out, and B takes the turn over.
    clock.advance(Duration::from_secs(120));
    pair.server.sweep_turns().await;
    let outcome = pair
        .bc
        .send_message(task, "taking over", Vec::new())
        .await
        .unwrap();
    assert_eq!(outcome, SendOutcome::Sent);
    let entries = until("B's message", || async {
        let entries = history(&pair.bc, task).await?;
        said(&entries)
            .contains(&"User: taking over".to_owned())
            .then_some(entries)
    })
    .await;
    let said_on_b = said(&entries);
    let message = said_on_b
        .iter()
        .position(|line| line == "User: taking over")
        .unwrap();
    assert!(
        message > 0
            && said_on_b[message - 1].starts_with("notice: The turn on ")
            && said_on_b[message - 1].ends_with(" was cut off: it stopped answering."),
        "{said_on_b:?}"
    );
    until("B's claude", || async {
        (pair.b.started().len() == 1).then_some(())
    })
    .await;

    // A's next renewal finds the turn taken, and A's own turn stops.
    let outcome = update_where(&mut watching, |update| match update {
        Update::TurnFinished { outcome } => Some(outcome.clone()),
        _ => None,
    })
    .await;
    assert_eq!(outcome, TurnOutcome::Interrupted);
    let entries = history(&pair.ac, task).await.unwrap();
    assert!(
        said(&entries)
            .iter()
            .any(|line| line.starts_with("notice: ")
                && line.ends_with(" took the Task over, so the turn on this Machine was stopped.")),
        "{:?}",
        said(&entries)
    );
    until("A's claude to be gone", || async {
        (!process_runs(a_claude)).then_some(())
    })
    .await;
    b_gate.open();
}

/// Whether the process `pid` runs.
fn process_runs(pid: u32) -> bool {
    std::process::Command::new("kill")
        .args(["-0", &pid.to_string()])
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_runs_without_a_lease_while_the_server_cant_be_reached() {
    let mut pair = Pair::start(&quick(), &quick()).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.server.stop().await;

    // Signed in, but nobody answers: the message isn't refused.
    let started = std::time::Instant::now();
    say(&pair.ac, task, "written offline").await;

    assert!(
        started.elapsed() < Duration::from_secs(25),
        "the turn waited {:?} for a server that is gone",
        started.elapsed()
    );
    let entries = history(&pair.ac, task).await.unwrap();
    assert_eq!(
        said(&entries)
            .into_iter()
            .filter(|line| !line.starts_with("notice: "))
            .collect::<Vec<_>>(),
        ["User: written offline", "Claude: Hello"]
    );
    assert_eq!(pair.a.started().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_signs_out_while_its_turn_runs_stops_it_and_leaves_the_task_to_the_account()
{
    let gate = Gate::new();
    let pair = Pair::start(&gated(&gate), &quick()).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.ac
        .send_message(task, "going on while signed out", Vec::new())
        .await
        .unwrap();
    listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;

    let account = signed_in(&pair.ac).await.account;
    let status = pair.ac.sign_out_account(account).await.unwrap();
    assert_eq!(status.accounts, [], "{status:?}");

    // Signing out takes the Account's Tasks off this Machine: the turn stops
    // and the Task goes (ADR 0097).
    until("the Task gone from A", || async {
        let tasks = pair.ac.list_tasks(true).await.unwrap();
        tasks.iter().all(|info| info.id != task).then_some(())
    })
    .await;
    gate.open();
    // The other Machine keeps it, and may take the turn over.
    let entries = until("the Task on B", || async { history(&pair.bc, task).await }).await;
    assert!(
        said(&entries).contains(&"User: going on while signed out".to_owned()),
        "{entries:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_held_message_goes_without_a_lease_once_the_server_stops_answering() {
    let gate = Gate::new();
    let (a_plays, b_plays) = (gated(&gate), quick());
    let a = Fake {
        scenario: &a_plays,
        ..Fake::default()
    };
    // B asks again soon, since it will never hear A's turn ended.
    let b = Fake {
        scenario: &b_plays,
        held_retry: Some(Duration::from_millis(300)),
        ..Fake::default()
    };
    let mut pair = Pair::with(Server::start(open()).await, &a, &b).await;
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.ac
        .send_message(task, "the slow one, from A", Vec::new())
        .await
        .unwrap();
    listed_with(&pair.bc, task, |info| info.status.is_elsewhere()).await;
    let outcome = pair
        .bc
        .send_message(task, "mine, from B", Vec::new())
        .await
        .unwrap();
    assert_eq!(outcome, SendOutcome::Held);

    // The server is gone before it says so.
    pair.server.stop().await;

    until("B's turn without a lease", || async {
        (pair.b.started().len() == 1 && format!("{:?}", pair.b.stdin()).contains("mine, from B"))
            .then_some(())
    })
    .await;
    let entries = until("the message in B's history", || async {
        let entries = history(&pair.bc, task).await?;
        said(&entries)
            .contains(&"Claude: Hello".to_owned())
            .then_some(entries)
    })
    .await;
    assert!(said(&entries).contains(&"User: mine, from B".to_owned()));
    gate.open();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_started_before_the_machine_signed_in_stays_on_this_machine_only() {
    let (first, second) = (Gate::new(), Gate::new());
    let server = Server::start(open()).await;
    let a = Harness::start(&two_gated(&first, &second));
    let b = Harness::start(&quick());
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&bc, ADA).await;

    // A isn't signed in: the Task lives on This Machine only (ADR 0097).
    let task = ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    ac.send_message(task, "the first, from A", Vec::new())
        .await
        .unwrap();
    ac.send_message(task, "the second, from A", Vec::new())
        .await
        .unwrap();
    server.sign_in(&ac, ADA).await;
    first.open();
    second.open();
    listed_with(&ac, task, |info| !info.status.is_busy()).await;

    // What A makes now reaches B; the Task it started before doesn't.
    let project = ac.create_project("After", Vec::new()).await.unwrap().id;
    project_on(&bc, project).await;
    let on_b = bc.list_tasks(true).await.unwrap();
    assert!(on_b.iter().all(|info| info.id != task), "{on_b:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stop_while_a_turn_is_prepared_is_answered_at_once_and_drops_the_message() {
    let server = Server::start(open()).await;
    let network = Network::to(&server).await;
    let harness = Harness::start(&quick());
    let client = harness.client().await;
    server.sign_in_at(&client, network.address(), ADA).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    // A turn catches up only in a Task that reached the Account, which it
    // does with its first message (ADR 0097).
    say(&client, task, "the first message").await;
    let copies = harness.scratch(task).join("attachments");
    let receipt = harness.folder("receipts").join("receipt.txt");
    fs::write(&receipt, "total: 12").unwrap();
    // The server hangs: the turn waits for the round it catches up with.
    network.stall();

    let (sent, stopped) = tokio::join!(
        client.send_message(task, "written while the server hangs", vec![receipt]),
        async {
            // Asking for the Task and stopping it are answered meanwhile.
            sleep(Duration::from_millis(500)).await;
            let started = std::time::Instant::now();
            let watching = client.subscribe_task(task).await;
            let stopped = client.interrupt(task).await;
            (watching.map(drop), stopped, started.elapsed())
        }
    );

    let (watching, stopped, took) = stopped;
    watching.unwrap();
    stopped.unwrap();
    assert!(took < Duration::from_secs(5), "answered after {took:?}");
    let refused = sent.unwrap_err();
    assert!(
        refused.to_string().contains("before it started"),
        "{refused}"
    );
    assert!(
        fs::read_dir(&copies).map_or(true, |mut left| left.next().is_none()),
        "the message's copies stayed"
    );
    let entries = history(&client, task).await.unwrap();
    assert_eq!(
        said(&entries),
        ["User: the first message", "Claude: Hello"],
        "the message written while the server hangs stayed"
    );
    assert_eq!(harness.started().len(), 1, "only the first turn ran");
}

#[tokio::test(flavor = "multi_thread")]
async fn archiving_while_a_turn_is_prepared_refuses_the_message() {
    let server = Server::start(open()).await;
    let network = Network::to(&server).await;
    let harness = Harness::start(&quick());
    let client = harness.client().await;
    server.sign_in_at(&client, network.address(), ADA).await;
    let task = client.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&client, task, "the first message").await;
    network.stall();

    let (sent, archived) = tokio::join!(
        client.send_message(task, "written while the server hangs", Vec::new()),
        async {
            sleep(Duration::from_millis(500)).await;
            client.archive(task).await
        }
    );

    archived.unwrap();
    let refused = sent.unwrap_err();
    assert!(refused.to_string().contains("archived"), "{refused}");
    assert_eq!(harness.started().len(), 1, "only the first turn ran");
}

/// The Automation `id` as B lists it, once it has come down.
async fn on_b(pair: &Pair, id: AutomationId) -> AutomationInfo {
    until("the Automation on B", || async {
        pair.bc
            .list_automations()
            .await
            .unwrap()
            .into_iter()
            .find(|known| known.id == id)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn run_now_on_a_machine_that_isnt_a_run_machine_starts_the_run_on_the_run_machine() {
    let pair = Pair::start(&quick(), &quick()).await;
    let automation = pair.ac.create_automation(spec("Receipts")).await.unwrap();
    assert!(automation.runs_here);
    assert_eq!(
        automation.spec.machines,
        Some(RunMachinesSpec::Only {
            machines: vec![pair.a_id]
        })
    );

    let on_b = on_b(&pair, automation.id).await;
    assert!(!on_b.runs_here);
    assert_eq!(on_b.machine_names.len(), 1, "B names the Run machine");

    let answer = pair.bc.run_automation_now(automation.id).await.unwrap();
    let concierge_client::RunNow::Requested { machines } = answer else {
        panic!("B isn't a Run machine, so it only asks: {answer:?}");
    };
    assert_eq!(machines, on_b.machine_names);

    // A starts the Run, as it would for its own "Run now".
    let run = until("the Run on A", || async {
        pair.ac
            .automation_runs(automation.id, 10)
            .await
            .unwrap()
            .into_iter()
            .next()
    })
    .await;
    assert_eq!(run.cause, RunCause::RunNow);
    until("A's claude", || async {
        (pair.a.started().len() == 1).then_some(())
    })
    .await;
    assert_eq!(pair.b.started(), Vec::<u32>::new());
    // And its Task and Run reach B like anything else.
    until("the Run on B", || async {
        let runs = pair.bc.automation_runs(automation.id, 10).await.unwrap();
        runs.iter()
            .any(|known| known.task == run.task)
            .then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn editing_an_automation_on_another_machine_keeps_its_run_machines() {
    let pair = Pair::start(&quick(), &quick()).await;
    let automation = pair.ac.create_automation(spec("Receipts")).await.unwrap();
    on_b(&pair, automation.id).await;

    let edited = pair
        .bc
        .update_automation(automation.id, spec("Receipts and invoices"))
        .await
        .unwrap();
    assert_eq!(edited.spec.machines, automation.spec.machines);
    assert!(!edited.runs_here);

    let on_a = until("the edit on A", || async {
        pair.ac
            .list_automations()
            .await
            .unwrap()
            .into_iter()
            .find(|known| known.id == automation.id && known.spec.name == "Receipts and invoices")
    })
    .await;
    assert!(on_a.runs_here);
    assert_eq!(on_a.spec.machines, automation.spec.machines);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_automation_on_every_machine_runs_now_where_it_is_asked() {
    let pair = Pair::start(&quick(), &quick()).await;
    let every = AutomationSpec {
        machines: Some(RunMachinesSpec::Every),
        ..spec("Tidy up")
    };
    let automation = pair.ac.create_automation(every).await.unwrap();
    assert!(on_b(&pair, automation.id).await.runs_here);

    let answer = pair.bc.run_automation_now(automation.id).await.unwrap();

    assert!(
        matches!(answer, concierge_client::RunNow::Started(_)),
        "B is a Run machine, so the Run starts there: {answer:?}"
    );
    until("B's claude", || async {
        (pair.b.started().len() == 1).then_some(())
    })
    .await;
    assert_eq!(pair.a.started(), Vec::<u32>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn run_now_right_after_picking_another_machine_starts_the_run_there() {
    let pair = Pair::start(&quick(), &quick()).await;
    let automation = pair.ac.create_automation(spec("Receipts")).await.unwrap();
    on_b(&pair, automation.id).await;
    let on_b_only = AutomationSpec {
        machines: Some(RunMachinesSpec::Only {
            machines: vec![pair.b_id],
        }),
        ..spec("Receipts")
    };

    // Asked before B could have heard of the edit: B catches up first.
    let picked = pair
        .ac
        .update_automation(automation.id, on_b_only)
        .await
        .unwrap();
    assert!(!picked.runs_here);
    let answer = pair.ac.run_automation_now(automation.id).await.unwrap();

    assert!(
        matches!(answer, concierge_client::RunNow::Requested { .. }),
        "A isn't a Run machine any more: {answer:?}"
    );
    until("B's claude", || async {
        (pair.b.started().len() == 1).then_some(())
    })
    .await;
    assert_eq!(pair.a.started(), Vec::<u32>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn run_now_right_after_making_an_automation_for_another_machine_starts_it_there() {
    let pair = Pair::start(&quick(), &quick()).await;
    let on_b_only = AutomationSpec {
        machines: Some(RunMachinesSpec::Only {
            machines: vec![pair.b_id],
        }),
        ..spec("Receipts")
    };

    // Asked as soon as B signed in, before B could have heard of the
    // Automation: B takes the request in, catches up, then starts it.
    let automation = pair.ac.create_automation(on_b_only).await.unwrap();
    assert!(!automation.runs_here);
    let answer = pair.ac.run_automation_now(automation.id).await.unwrap();

    assert!(
        matches!(answer, concierge_client::RunNow::Requested { .. }),
        "A isn't a Run machine: {answer:?}"
    );
    until("B's claude", || async {
        (pair.b.started().len() == 1).then_some(())
    })
    .await;
    assert_eq!(pair.a.started(), Vec::<u32>::new());
}

/// The Automation `id` as B lists it, once `wanted` holds for it.
async fn on_b_once(
    pair: &Pair,
    id: AutomationId,
    wanted: impl Fn(&AutomationInfo) -> bool,
) -> AutomationInfo {
    until("the Automation on B", || async {
        pair.bc
            .list_automations()
            .await
            .unwrap()
            .into_iter()
            .find(|known| known.id == id && wanted(known))
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_schedule_turned_back_on_from_another_machine_catches_nothing_up() {
    let pair = Pair::start(&quick(), &quick()).await;
    let every_minute_on_b = AutomationSpec {
        trigger: TriggerSpec::Schedule {
            cron: "* * * * *".to_owned(),
        },
        machines: Some(RunMachinesSpec::Only {
            machines: vec![pair.b_id],
        }),
        ..spec("Tidy up")
    };
    let automation = pair.ac.create_automation(every_minute_on_b).await.unwrap();
    on_b_once(&pair, automation.id, |known| known.armed).await;

    pair.ac
        .set_automation_enabled(automation.id, false)
        .await
        .unwrap();
    on_b_once(&pair, automation.id, |known| !known.enabled).await;
    pair.b.clock.advance(TimeDelta::minutes(10));
    pair.ac
        .set_automation_enabled(automation.id, true)
        .await
        .unwrap();
    on_b_once(&pair, automation.id, |known| known.enabled && known.armed).await;
    // Long enough for B's engine to look at the clock many times over.
    sleep(Duration::from_secs(1)).await;

    assert_eq!(
        pair.bc.automation_runs(automation.id, 10).await.unwrap(),
        Vec::new()
    );
    assert_eq!(pair.b.started(), Vec::<u32>::new());
}

/// A Task A made a note in, which has come down to B's Scratch.
async fn task_with_a_note_on_both(pair: &Pair) -> TaskId {
    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    pair.a.play(&writes(
        &pair.a.scratch(task),
        "note.txt",
        "remember the milk",
    ));
    say(&pair.ac, task, "make a note").await;
    until("the note on B", || async {
        (fs::read_to_string(pair.b.scratch(task).join("note.txt")).ok()? == "remember the milk")
            .then_some(())
    })
    .await;
    task
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_deleted_on_one_machine_is_deleted_on_the_other_and_its_scratch_trashed() {
    let pair = Pair::start(&quick(), &quick()).await;
    let task = task_with_a_note_on_both(&pair).await;
    // B has the Task open, so its actor ends with the deletion.
    let mut watching = pair.bc.subscribe_task(task).await.unwrap();
    let mut list = pair.bc.subscribe_task_list().await.unwrap();

    pair.ac.delete_task(task).await.unwrap();

    update_where(&mut watching, |update| {
        matches!(update, Update::TaskDeleted { .. }).then_some(())
    })
    .await;
    loop {
        match timeout(PATIENCE, list.next()).await.unwrap().unwrap() {
            TaskListEvent::Deleted(deleted) if deleted == task => break,
            _ => {}
        }
    }
    assert!(
        pair.bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .all(|info| info.id != task)
    );
    until("B's Scratch in the trash", || async {
        (!pair.b.scratch(task).exists()).then_some(())
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_deleted_on_one_machine_that_the_other_never_opened_has_its_scratch_trashed_there() {
    let pair = Pair::start(&quick(), &quick()).await;
    let task = task_with_a_note_on_both(&pair).await;
    assert!(pair.b.scratch(task).join("note.txt").exists());

    pair.ac.delete_task(task).await.unwrap();

    until("B's Scratch in the trash", || async {
        (!pair.b.scratch(task).exists()).then_some(())
    })
    .await;
    assert!(
        pair.bc
            .list_tasks(false)
            .await
            .unwrap()
            .iter()
            .all(|info| info.id != task)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_sync_status_counts_unsent_events_and_says_when_the_clock_is_ahead() {
    let clock = Arc::new(OffsetClock::default());
    let server = Server::start_with_clock(open(), clock.clone()).await;
    let pair = Pair::on(server, &quick(), &quick()).await;
    // A server a couple of minutes behind: it refuses what the Machines
    // write, since that is stamped ahead of it.
    clock.set_offset(-120);

    let task = pair.ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&pair.ac, task, "written too far ahead").await;
    let stuck = until("the problem", || async {
        let account = signed_in(&pair.ac).await;
        account
            .sync
            .filter(|sync| sync.problem.is_some() && sync.unsent > 0)
    })
    .await;
    let problem = stuck.problem.unwrap();
    assert!(problem.contains("clock"), "{problem}");
    assert!(
        problem.contains("once the real time has passed it"),
        "{problem}"
    );

    // The server's time has passed what the events carry: they go up.
    clock.set_offset(0);
    let level = until("the events going up", || async {
        let account = signed_in(&pair.ac).await;
        account
            .sync
            .filter(|sync| sync.problem.is_none() && sync.unsent == 0 && sync.last_synced.is_some())
    })
    .await;
    assert_eq!(level.unsent, 0);
    // And the other Machine has them.
    until("the Task on B", || async { history(&pair.bc, task).await }).await;
}

/// Copies the history store in `from` over the one in `to`, files of its
/// write-ahead log too.
fn copy_store(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("concierge.db")
        {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
    for entry in fs::read_dir(to).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("concierge.db") && !from.join(&*name).exists() {
            fs::remove_file(entry.path()).unwrap();
        }
    }
}

/// What `client`'s sync status says, once it says `ready`.
async fn sync_status_with(
    client: &Client,
    ready: impl Fn(&concierge_client::SyncStatus) -> bool,
) -> concierge_client::SyncStatus {
    until("the sync status", || async {
        let account = signed_in(client).await;
        account.sync.filter(|sync| ready(sync))
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_restored_from_a_backup_keeps_sending_nothing_however_much_it_writes_until_it_signs_out_and_in()
 {
    let mut pair = Pair::start(&quick(), &quick()).await;
    let backup = pair.a.data().join("backup");
    fs::create_dir_all(&backup).unwrap();
    pair.a.stop().await;
    copy_store(&pair.a.data(), &backup);
    pair.a.restart();
    pair.ac = pair.a.client().await;

    // The Machine writes, and the server has it. A Project reaches the
    // Account the moment it is made; a Task only with its first message
    // (ADR 0097).
    let first = pair
        .ac
        .create_project("First", Vec::new())
        .await
        .unwrap()
        .id;
    project_on(&pair.bc, first).await;

    // It comes back from the backup, which has none of what it wrote: the
    // server holds more of its events than it has.
    pair.a.stop().await;
    copy_store(&backup, &pair.a.data());
    pair.a.restart();
    pair.ac = pair.a.client().await;
    let stopped = sync_status_with(&pair.ac, |sync| sync.problem.is_some()).await;
    assert!(
        stopped.problem.unwrap().contains("stops sending events"),
        "the Machine says it stopped"
    );

    // It writes past what the server holds, which a count can't tell from
    // a Machine that is ahead. Still nothing goes up.
    let mut written = Vec::new();
    for n in 0..12 {
        let made = pair.ac.create_project(format!("Written {n}"), Vec::new());
        written.push(made.await.unwrap().id);
    }
    let still = sync_status_with(&pair.ac, |sync| sync.problem.is_some() && sync.unsent > 0).await;
    assert!(still.unsent > 0, "{still:?}");
    let on_b = pair.bc.list_projects().await.unwrap();
    assert!(
        written
            .iter()
            .all(|project| on_b.iter().all(|info| info.id != *project)),
        "the other Machine got events it must not"
    );

    // Signed out and in, the Machine is a new one to the server and sends
    // again. What it wrote meanwhile went with the sign-out (ADR 0097).
    let account = signed_in(&pair.ac).await.account;
    pair.ac.sign_out_account(account).await.unwrap();
    pair.server.sign_in(&pair.ac, ADA).await;
    let fresh = pair
        .ac
        .create_project("Fresh", Vec::new())
        .await
        .unwrap()
        .id;
    project_on(&pair.bc, fresh).await;
}
