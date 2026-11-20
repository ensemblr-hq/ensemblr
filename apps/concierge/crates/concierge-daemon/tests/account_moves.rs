//! Moving a thing to another Account (ADR 0097): what moves reaches the
//! new Account's other Machines with its files, the first server keeps only
//! tombstones of a moved Task, what lived on This Machine only goes up from
//! disk, and a shared Task stays where it is. A Task moving into a Project
//! goes where the Project lives, and a thing moves back into an Account
//! that removed it (ADR 0133).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fmt::Write as _;
use std::fs;
use std::future::Future;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_client::{
    AccountThing, AutomationSpec, Client, ClientError, EntryKind, NewTask, TriggerSpec,
};
use concierge_core::{
    AccessLevel, AccountChoice, ApprovalMode, EmailAddress, MachineId, ProjectId, SignInCode,
    TaskId,
};
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::{MachineToken, PullRequest, SignInRequest, WireEvent};
use support::server::{Server, open};
use support::{HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const ADA: &str = "ada@example.com";
const BO: &str = "bo@example.com";

/// Long enough for a few sync rounds, so a server that was going to get
/// something has got it.
const ROUNDS: Duration = Duration::from_secs(3);

/// What starts a turn: the init line.
const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// What ends it.
const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\",\"session_id\":\"{{session_id}}\"}\n";

/// The shell that finds this `claude`'s transcript, in `$t`.
const FIND_TRANSCRIPT: &str = "t=\"$HOME/.claude/projects/$(pwd -P | sed 's/[^A-Za-z0-9]/-/g')/$(sed -n 's/^--session-id=//p;s/^--resume=//p' \"$FAKE_CLAUDE_ARGS\").jsonl\"";

fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}")
}

/// A turn that copies the transcript it finds when it starts to `seen`,
/// writes `files` into `scratch` and appends a line saying `marker` to the
/// transcript, as Claude Code would.
fn turn(scratch: &Path, files: &[(&str, &str)], marker: &str, seen: &Path) -> String {
    let mut steps = format!("{HANDSHAKE}<\n{INIT}");
    writeln!(
        steps,
        "run {FIND_TRANSCRIPT}; cat \"$t\" > '{}' 2>/dev/null; mkdir -p \"$(dirname \"$t\")\"; echo '{{\"turn\":\"{marker}\"}}' >> \"$t\"",
        seen.display()
    )
    .unwrap();
    for (name, text) in files {
        let path = scratch.join(name);
        writeln!(
            steps,
            "run mkdir -p '{}' && printf '%s' '{text}' > '{}'",
            path.parent().unwrap().display(),
            path.display()
        )
        .unwrap();
    }
    steps.push_str(RESULT);
    steps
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

/// Waits until the file at `path` holds `text`.
async fn file_with(what: &str, path: PathBuf, text: &str) {
    until(what, || async {
        (fs::read_to_string(&path).ok()? == text).then_some(())
    })
    .await;
}

/// A Machine of Ada's, signed in once, that reads what a server holds. One
/// sign-in serves every read: the server mails an address 5 codes in 15
/// minutes, which polling with a sign-in per read would use up.
struct Probe {
    client: SyncClient,
    token: MachineToken,
}

impl Probe {
    async fn sign_in(server: &Server) -> Self {
        let client = SyncClient::new(ServerAddress::parse(&server.address()).unwrap());
        let email = EmailAddress::parse(ADA).unwrap();
        client.request_code(&email).await.unwrap();
        let code = SignInCode::parse(&server.code(ADA)).unwrap();
        let token = client
            .sign_in(&SignInRequest {
                email,
                code,
                machine: MachineId::from_uuid(Uuid::new_v4()),
                machine_name: "probe".to_owned(),
                new_account_keys: None,
            })
            .await
            .unwrap()
            .token;
        Self { client, token }
    }

    /// Every event the server holds with the scope `scope`, as a Machine of
    /// Ada's that joins now is given them.
    async fn held_under(&self, scope: Uuid) -> Vec<WireEvent> {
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
        pulled
            .events
            .into_iter()
            .filter(|event| event.scope == Some(scope))
            .collect()
    }
}

/// Waits until `server` holds events under each of `scopes`, and all of
/// them are tombstones.
async fn only_tombstones(server: &Server, scopes: [Uuid; 2]) {
    let probe = Probe::sign_in(server).await;
    for scope in scopes {
        until("only tombstones of the thing on the server", || async {
            let held = probe.held_under(scope).await;
            (!held.is_empty() && held.iter().all(|event| event.tombstone)).then_some(())
        })
        .await;
    }
}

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

/// The Memory folder of `project` on `harness`.
fn memory(harness: &Harness, project: ProjectId) -> PathBuf {
    harness.data().join("memory").join(project.to_string())
}

fn spec(project: ProjectId) -> AutomationSpec {
    AutomationSpec {
        name: "Receipts".to_owned(),
        prompt: "Sort the receipts".to_owned(),
        project: Some(project),
        folders: Vec::new(),
        read_only: Vec::new(),
        access: AccessLevel::FullAccess,
        grants: Vec::new(),
        approval_mode: ApprovalMode::Auto,
        trigger: TriggerSpec::TerminalCommand,
        machines: None,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_moved_project_reaches_the_new_accounts_machines_with_its_files_and_leaves_the_first_server()
 {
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
    a_server.sign_in(&bc, ADA).await;
    let b = b_server.sign_in(&bc, ADA).await.account;
    a_server.sign_in(&at_a, ADA).await;
    b_server.sign_in(&at_b, ADA).await;

    let project = bc.create_project("Taxes", Vec::new()).await.unwrap().id;
    fs::create_dir_all(memory(&both, project)).unwrap();
    fs::write(memory(&both, project).join("note.md"), "keep receipts").unwrap();
    let task = bc
        .create_task_with(ApprovalMode::Auto, Some(project), Vec::new())
        .await
        .unwrap()
        .id;
    both.play(&turn(
        &both.scratch(task),
        &[("report.md", "# Report")],
        "a1",
        &both.home().join("seen"),
    ));
    say(&bc, task, "first").await;
    let automation = bc.create_automation(spec(project)).await.unwrap().id;
    // A's other Machine has it all, so the first server holds the files.
    file_with(
        "the Scratch on A",
        on_a.scratch(task).join("report.md"),
        "# Report",
    )
    .await;
    file_with(
        "the Memory on A",
        memory(&on_a, project).join("note.md"),
        "keep receipts",
    )
    .await;

    bc.move_to_account(
        AccountThing::Project { id: project },
        AccountChoice::Account(b),
    )
    .await
    .unwrap();

    let projects = bc.list_projects().await.unwrap();
    assert_eq!(projects[0].account, AccountChoice::Account(b));
    until("the Task on B's Machine", || async {
        has(&at_b, task).await.then_some(())
    })
    .await;
    file_with(
        "the Scratch on B",
        on_b.scratch(task).join("report.md"),
        "# Report",
    )
    .await;
    file_with(
        "the Memory on B",
        memory(&on_b, project).join("note.md"),
        "keep receipts",
    )
    .await;
    until("the Automation on B's Machine", || async {
        let automations = at_b.list_automations().await.unwrap();
        automations
            .iter()
            .any(|info| info.id == automation)
            .then_some(())
    })
    .await;
    let here = bc.list_automations().await.unwrap();
    assert!(
        here[0].runs_here,
        "a moved Automation runs on the Machine that moved it"
    );
    assert_eq!(here[0].account, AccountChoice::Account(b));

    // B's other Machine continues the Task, and its `claude` finds the
    // transcript from before the move.
    let seen = on_b.home().join("seen");
    on_b.play(&turn(&on_b.scratch(task), &[], "b1", &seen));
    say(&at_b, task, "second, from B").await;
    assert_eq!(fs::read_to_string(&seen).unwrap(), "{\"turn\":\"a1\"}\n");

    // The first server removed the Task for good: its other Machine drops
    // it, and one that signs in now never gets it.
    until("the Task gone from A's Machine", || async {
        (!has(&at_a, task).await).then_some(())
    })
    .await;
    let late = Harness::start("");
    let late_client = late.client().await;
    a_server.sign_in(&late_client, ADA).await;
    sleep(ROUNDS).await;
    assert!(!has(&late_client, task).await);
    assert!(has(&bc, task).await, "the Machine that moved it keeps it");

    // The Project's own events and its Automation's are tombstones on the
    // first server too, not only the Task's.
    only_tombstones(&a_server, [project.uuid(), automation.uuid()]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_from_this_machine_only_sends_its_scratch_up_when_it_moves_into_an_account() {
    let server = Server::start(open()).await;
    let (solo, other) = (Harness::start(&quick()), Harness::start(&quick()));
    let (sc, oc) = (solo.client().await, other.client().await);
    let account = server.sign_in(&sc, ADA).await.account;
    server.sign_in(&oc, ADA).await;
    let task = sc
        .create_task_from(NewTask {
            approval_mode: Some(ApprovalMode::Auto),
            account: Some(AccountChoice::ThisMachineOnly),
            ..NewTask::default()
        })
        .await
        .unwrap()
        .id;
    solo.play(&turn(
        &solo.scratch(task),
        &[("notes.md", "kept here")],
        "l1",
        &solo.home().join("seen"),
    ));
    say(&sc, task, "only here").await;
    sleep(ROUNDS).await;
    assert!(!has(&oc, task).await, "This Machine only reaches no server");

    sc.move_to_account(
        AccountThing::Task { id: task },
        AccountChoice::Account(account),
    )
    .await
    .unwrap();

    until("the Task on the other Machine", || async {
        has(&oc, task).await.then_some(())
    })
    .await;
    file_with(
        "its Scratch there",
        other.scratch(task).join("notes.md"),
        "kept here",
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_task_stays_in_its_account_until_its_collaborators_are_removed() {
    let server = Server::start(open()).await;
    let (ada, bo) = (Harness::start(&quick()), Harness::start(&quick()));
    let (ac, bc) = (ada.client().await, bo.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, BO).await;
    let task = ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&ac, task, "the first message").await;
    ac.invite_collaborator(task, BO.to_owned()).await.unwrap();

    let refused = ac
        .move_to_account(
            AccountThing::Task { id: task },
            AccountChoice::ThisMachineOnly,
        )
        .await
        .unwrap_err();

    let message = refusal(refused);
    assert!(message.contains("is shared"), "{message}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_server_keeps_what_moved_until_the_new_server_holds_it() {
    let (a_server, mut b_server) = (Server::start(open()).await, Server::start(open()).await);
    let (both, on_a) = (Harness::start(&quick()), Harness::start(&quick()));
    let (bc, at_a) = (both.client().await, on_a.client().await);
    a_server.sign_in(&bc, ADA).await;
    let b = b_server.sign_in(&bc, ADA).await.account;
    a_server.sign_in(&at_a, ADA).await;
    // A Project with no files, so nothing about the move needs B's server
    // but its events.
    let project = bc.create_project("Taxes", Vec::new()).await.unwrap().id;
    let listed = |client: Client| async move {
        client
            .list_projects()
            .await
            .unwrap()
            .iter()
            .any(|known| known.id == project)
    };
    until("the Project on A's other Machine", || async {
        listed(at_a.clone()).await.then_some(())
    })
    .await;

    b_server.stop().await;
    bc.move_to_account(
        AccountThing::Project { id: project },
        AccountChoice::Account(b),
    )
    .await
    .unwrap();
    sleep(ROUNDS * 2).await;

    assert!(
        listed(at_a.clone()).await,
        "the first server removes nothing while the new one holds none of it"
    );
    assert!(
        listed(bc.clone()).await,
        "the Machine that moved it keeps it"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_moves_into_an_account_that_is_locked_here() {
    let (a_server, b_server) = (Server::start(open()).await, Server::start(open()).await);
    let (both, on_b) = (Harness::start(&quick()), Harness::start(&quick()));
    let (bc, at_b) = (both.client().await, on_b.client().await);
    a_server.sign_in(&bc, ADA).await;
    b_server.sign_in(&at_b, ADA).await;
    let b = b_server.sign_in_locked(&bc, ADA).await.account;
    let project = bc.create_project("Taxes", Vec::new()).await.unwrap().id;

    let refused = bc
        .move_to_account(
            AccountThing::Project { id: project },
            AccountChoice::Account(b),
        )
        .await
        .unwrap_err();

    let message = refusal(refused);
    assert!(message.contains("locked on this Machine"), "{message}");
    let projects = bc.list_projects().await.unwrap();
    assert_ne!(projects[0].account, AccountChoice::Account(b));
}

/// Where `client`'s daemon says `task` lives and which Project it is in,
/// or `None` when it doesn't list the Task.
async fn filed(client: &Client, task: TaskId) -> Option<(AccountChoice, Option<ProjectId>)> {
    let tasks = client.list_tasks(true).await.unwrap();
    tasks
        .iter()
        .find(|info| info.id == task)
        .map(|info| (info.account, info.project))
}

/// The messages the user sent in `task`, as `client`'s daemon has them,
/// the first first.
async fn sent(client: &Client, task: TaskId) -> Vec<String> {
    let entries = client.history(task, None, 100).await.unwrap().entries;
    entries
        .iter()
        .rev()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message {
                author: concierge_client::Author::User,
                text,
                ..
            } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// Waits until `client` files `task` in `project`, living in `account`.
async fn filed_in(client: &Client, task: TaskId, account: AccountChoice, project: ProjectId) {
    until("the Task filed in its new Project", || async {
        (filed(client, task).await == Some((account, Some(project)))).then_some(())
    })
    .await;
}

/// Waits until `client` doesn't list `task`.
async fn gone(what: &str, client: &Client, task: TaskId) {
    until(what, || async { (!has(client, task).await).then_some(()) }).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_moves_into_a_project_wherever_the_project_lives_and_other_machines_follow() {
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
    let a = AccountChoice::Account(a_server.sign_in(&bc, ADA).await.account);
    let b = AccountChoice::Account(b_server.sign_in(&bc, ADA).await.account);
    a_server.sign_in(&at_a, ADA).await;
    b_server.sign_in(&at_b, ADA).await;
    let project_in = |name: &'static str, account: AccountChoice| {
        let bc = bc.clone();
        async move {
            bc.create_project_in(name, Vec::new(), Vec::new(), Some(account))
                .await
                .unwrap()
                .id
        }
    };
    let (in_a, in_b) = (project_in("Home", a).await, project_in("Work", b).await);
    let here = project_in("Notes", AccountChoice::ThisMachineOnly).await;
    let task = bc
        .create_task_from(NewTask {
            approval_mode: Some(ApprovalMode::Auto),
            account: Some(a),
            ..NewTask::default()
        })
        .await
        .unwrap()
        .id;
    say(&bc, task, "first").await;
    until("the Task on A's other Machine", || async {
        has(&at_a, task).await.then_some(())
    })
    .await;

    // From Account A into a Project of Account B.
    bc.move_task(task, Some(in_b)).await.unwrap();
    assert_eq!(filed(&bc, task).await, Some((b, Some(in_b))));
    filed_in(&at_b, task, b, in_b).await;
    assert_eq!(sent(&at_b, task).await, ["first"]);
    gone("the Task gone from A's other Machine", &at_a, task).await;

    // From Account B into a Project on This Machine only.
    bc.move_task(task, Some(here)).await.unwrap();
    assert_eq!(
        filed(&bc, task).await,
        Some((AccountChoice::ThisMachineOnly, Some(here)))
    );
    gone("the Task gone from B's other Machine", &at_b, task).await;

    // From This Machine only into a Project of Account A, which removed it
    // when it left.
    bc.move_task(task, Some(in_a)).await.unwrap();
    filed_in(&at_a, task, a, in_a).await;
    assert_eq!(sent(&at_a, task).await, ["first"], "once, as it was");
    assert_eq!(sent(&bc, task).await, ["first"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_moves_back_into_the_account_it_left_and_its_other_machines_get_it_once() {
    let mut server = Server::start(open()).await;
    let (mover, other) = (Harness::start(&quick()), Harness::start(&quick()));
    let (mc, oc) = (mover.client().await, other.client().await);
    let a = AccountChoice::Account(server.sign_in(&mc, ADA).await.account);
    server.sign_in(&oc, ADA).await;
    let project = mc.create_project("Nix", Vec::new()).await.unwrap().id;
    fs::create_dir_all(memory(&mover, project)).unwrap();
    fs::write(memory(&mover, project).join("note.md"), "flakes").unwrap();
    fs::create_dir_all(mover.project_directory(project)).unwrap();
    fs::write(
        mover.project_directory(project).join("CLAUDE.md"),
        "Use flakes.",
    )
    .unwrap();
    let task = mc
        .create_task_with(ApprovalMode::Auto, Some(project), Vec::new())
        .await
        .unwrap()
        .id;
    say(&mc, task, "first").await;
    let automation = mc.create_automation(spec(project)).await.unwrap().id;
    let automations = |client: Client| async move {
        client
            .list_automations()
            .await
            .unwrap()
            .iter()
            .filter(|info| info.id == automation)
            .count()
    };
    file_with(
        "the Memory on the other Machine",
        memory(&other, project).join("note.md"),
        "flakes",
    )
    .await;
    until("the Automation on the other Machine", || async {
        (automations(oc.clone()).await == 1).then_some(())
    })
    .await;

    mc.move_to_account(
        AccountThing::Project { id: project },
        AccountChoice::ThisMachineOnly,
    )
    .await
    .unwrap();
    gone("the Task gone from the other Machine", &oc, task).await;

    // Back to the Account it left, which removed it for good. The server
    // is down at first: the move waits for it, and nothing moves.
    server.stop().await;
    let refused = mc
        .move_to_account(AccountThing::Project { id: project }, a)
        .await
        .unwrap_err();
    let message = refusal(refused);
    assert!(message.contains("Couldn't reach"), "{message}");
    assert!(message.contains("try again"), "{message}");
    assert!(
        !message.contains(&a.to_string()),
        "names the Account: {message}"
    );
    assert_eq!(
        filed(&mc, task).await,
        Some((AccountChoice::ThisMachineOnly, Some(project)))
    );
    server.restart().await;
    mc.move_to_account(AccountThing::Project { id: project }, a)
        .await
        .unwrap();

    filed_in(&oc, task, a, project).await;
    assert_eq!(sent(&oc, task).await, ["first"], "once, as it was");
    until("the Automation back on the other Machine", || async {
        (automations(oc.clone()).await == 1).then_some(())
    })
    .await;
    file_with(
        "the Instructions back on the other Machine",
        other.project_directory(project).join("CLAUDE.md"),
        "Use flakes.",
    )
    .await;
    file_with(
        "the Memory back on the other Machine",
        memory(&other, project).join("note.md"),
        "flakes",
    )
    .await;
    // A Machine that signs in now gets it once too, and the mover still
    // has it after a few rounds.
    let late = Harness::start("");
    let lc = late.client().await;
    server.sign_in(&lc, ADA).await;
    filed_in(&lc, task, a, project).await;
    assert_eq!(sent(&lc, task).await, ["first"]);
    sleep(ROUNDS).await;
    assert_eq!(filed(&mc, task).await, Some((a, Some(project))));
    assert_eq!(filed(&oc, task).await, Some((a, Some(project))));
    let listed = oc.list_projects().await.unwrap();
    assert_eq!(listed.iter().filter(|known| known.id == project).count(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_moves_back_into_the_account_it_left_and_keeps_going_there() {
    let server = Server::start(open()).await;
    let (mover, other) = (Harness::start(&quick()), Harness::start(&quick()));
    let (mc, oc) = (mover.client().await, other.client().await);
    let a = AccountChoice::Account(server.sign_in(&mc, ADA).await.account);
    server.sign_in(&oc, ADA).await;
    let task = mc.create_task(ApprovalMode::Auto).await.unwrap().id;
    say(&mc, task, "first").await;
    until("the Task on the other Machine", || async {
        has(&oc, task).await.then_some(())
    })
    .await;

    mc.move_to_account(
        AccountThing::Task { id: task },
        AccountChoice::ThisMachineOnly,
    )
    .await
    .unwrap();
    gone("the Task gone from the other Machine", &oc, task).await;
    mc.move_to_account(AccountThing::Task { id: task }, a)
        .await
        .unwrap();

    until("the Task back on the other Machine", || async {
        (filed(&oc, task).await == Some((a, None))).then_some(())
    })
    .await;
    assert_eq!(sent(&oc, task).await, ["first"], "once, as it was");
    // What is written there after the move reaches the other Machine too:
    // the server takes the Task's events again.
    mc.rename_task(task, "Back home".to_owned()).await.unwrap();
    until("the new title on the other Machine", || async {
        let tasks = oc.list_tasks(true).await.unwrap();
        let info = tasks.iter().find(|info| info.id == task)?;
        (info.title.as_deref() == Some("Back home")).then_some(())
    })
    .await;
    // Moving it to where it lives says so, by the Account's name.
    let already = mc
        .move_to_account(AccountThing::Task { id: task }, a)
        .await
        .unwrap_err();
    let message = refusal(already);
    assert!(
        message.contains(&format!("lives in {ADA} already")),
        "{message}"
    );

    // Out and straight back, before the first server has removed it or
    // this Machine has heard it did: it stays, once, on both Machines.
    mc.move_to_account(
        AccountThing::Task { id: task },
        AccountChoice::ThisMachineOnly,
    )
    .await
    .unwrap();
    mc.move_to_account(AccountThing::Task { id: task }, a)
        .await
        .unwrap();
    sleep(ROUNDS).await;
    for client in [&mc, &oc] {
        assert_eq!(filed(client, task).await, Some((a, None)));
        assert_eq!(sent(client, task).await, ["first"]);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_moved_to_this_machine_only_brings_its_transcript_down_before_the_server_drops_it() {
    let server = Server::start(open()).await;
    let (author, mover) = (Harness::start(&quick()), Harness::start(&quick()));
    let (ac, mc) = (author.client().await, mover.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&mc, ADA).await;
    let task = ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    author.play(&turn(
        &author.scratch(task),
        &[("report.md", "# Report")],
        "a1",
        &author.home().join("seen"),
    ));
    say(&ac, task, "first").await;
    // The mover only has the Task's history: it never ran a turn, so it
    // never fetched the transcript.
    until("the Task on the mover", || async {
        has(&mc, task).await.then_some(())
    })
    .await;

    mc.move_to_account(
        AccountThing::Task { id: task },
        AccountChoice::ThisMachineOnly,
    )
    .await
    .unwrap();

    // Once the server holds only tombstones of the Task, the move worker
    // has removed it: its files must have come down first.
    let probe = Probe::sign_in(&server).await;
    until("only tombstones of the Task on the server", || async {
        let held = probe.held_under(task.uuid()).await;
        (!held.is_empty() && held.iter().all(|event| event.tombstone)).then_some(())
    })
    .await;
    file_with(
        "the Scratch on the mover",
        mover.scratch(task).join("report.md"),
        "# Report",
    )
    .await;
    let seen = mover.home().join("seen");
    mover.play(&turn(&mover.scratch(task), &[], "b1", &seen));
    say(&mc, task, "second, from the mover").await;
    assert_eq!(fs::read_to_string(&seen).unwrap(), "{\"turn\":\"a1\"}\n");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_to_this_machine_only_keeps_the_servers_copy_while_a_scratch_file_cant_land_here() {
    let server = Server::start(open()).await;
    let (author, mover) = (Harness::start(&quick()), Harness::start(&quick()));
    let (ac, mc) = (author.client().await, mover.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&mc, ADA).await;
    let task = ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    // The mover can't write into its copy of the Scratch: a full disk would
    // do the same.
    let blocked = mover.scratch(task);
    fs::create_dir_all(&blocked).unwrap();
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o555)).unwrap();
    author.play(&turn(
        &author.scratch(task),
        &[("report.md", "# Report")],
        "a1",
        &author.home().join("seen"),
    ));
    say(&ac, task, "first").await;
    until("the Task on the mover", || async {
        has(&mc, task).await.then_some(())
    })
    .await;
    // The Scratch file's event follows the Task's history, sent when the
    // turn has ended; the move must find it in the mover's log.
    sleep(ROUNDS * 2).await;

    mc.move_to_account(
        AccountThing::Task { id: task },
        AccountChoice::ThisMachineOnly,
    )
    .await
    .unwrap();
    sleep(ROUNDS * 2).await;

    let probe = Probe::sign_in(&server).await;
    let held = probe.held_under(task.uuid()).await;
    assert!(
        held.iter().any(|event| !event.tombstone),
        "the server keeps the Task while its Scratch file can't land here"
    );
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o700)).unwrap();
    // The move worker tries again every 30 seconds.
    timeout(Duration::from_secs(45), async {
        loop {
            let held = probe.held_under(task.uuid()).await;
            if !held.is_empty() && held.iter().all(|event| event.tombstone) {
                break;
            }
            sleep(Duration::from_millis(500)).await;
        }
    })
    .await
    .expect("the move finishes once the Scratch file lands");
    file_with(
        "the Scratch on the mover",
        blocked.join("report.md"),
        "# Report",
    )
    .await;
}
