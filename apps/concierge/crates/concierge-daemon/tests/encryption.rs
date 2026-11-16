//! What a Machine sends a Sync server is encrypted (ADR 0098): the server's
//! database holds no Task text, Project name or Skill text, and neither it
//! nor the blob directory holds a Scratch file, a transcript or a Project's
//! Instructions and Memory, which another Machine and a Collaborator still
//! decrypt; a second Machine reads the Account only with its Recovery key;
//! a new Recovery key replaces the old one; a removed Collaborator gets no
//! key to what follows; both sides of a shared Task see the same
//! fingerprints; and a starter's key the server swaps shows as changed.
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
use std::path::{Path, PathBuf};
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
}

/// What starts a turn of the `claude` that plays files: the init line.
const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";

/// What ends it.
const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\",\"session_id\":\"{{session_id}}\"}\n";

/// The shell that finds this `claude`'s transcript, in `$t`.
const FIND_TRANSCRIPT: &str = "t=\"$HOME/.claude/projects/$(pwd -P | sed 's/[^A-Za-z0-9]/-/g')/$(sed -n 's/^--session-id=//p;s/^--resume=//p' \"$FAKE_CLAUDE_ARGS\").jsonl\"";

/// A turn that answers at once, with nothing written.
fn plain() -> String {
    format!(
        "{HANDSHAKE}<\n{INIT}> {{\"type\":\"assistant\",\"message\":{{\"id\":\"m1\",\"content\":[{{\"type\":\"text\",\"text\":\"Hello\"}}]}},\"session_id\":\"{{{{session_id}}}}\",\"parent_tool_use_id\":null}}\n{RESULT}"
    )
}

/// A turn that copies the transcript it finds when it starts to `seen`,
/// writes `files` into `scratch` and appends `marker` to the transcript, as
/// Claude Code would.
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

/// The text of the file at `path`, once it is `text`.
async fn file_with(what: &str, path: PathBuf, text: &str) {
    until(what, || async {
        (fs::read_to_string(&path).ok()? == text).then_some(())
    })
    .await;
}

/// The bytes of every file under `directory`, as text.
fn every_file_in(directory: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(directory) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(every_file_in(&path));
        } else {
            found.push(String::from_utf8_lossy(&fs::read(&path).unwrap()).into_owned());
        }
    }
    found
}

const SCRATCH_TEXT: &str = "the receipts total 4711";
const TRANSCRIPT_MARKER: &str = "claude-was-told-the-pin";
const MEMORY_TEXT: &str = "Ada files her taxes in April";
const INSTRUCTIONS_TEXT: &str = "Always answer in haiku";

#[tokio::test(flavor = "multi_thread")]
async fn the_server_holds_no_scratch_transcript_or_project_file_and_another_machine_decrypts_them()
{
    let server = Server::start(open()).await;
    let (a, b) = (Harness::start(&plain()), Harness::start(&plain()));
    let (ac, bc) = (a.client().await, b.client().await);
    server.sign_in(&ac, ADA).await;
    let project = ac
        .create_project(PROJECT_NAME, Vec::new())
        .await
        .unwrap()
        .id;
    fs::write(
        a.project_directory(project).join("CLAUDE.md"),
        INSTRUCTIONS_TEXT,
    )
    .unwrap();
    let a_memory = a.data().join("memory").join(project.to_string());
    fs::create_dir_all(&a_memory).unwrap();
    fs::write(a_memory.join("facts.md"), MEMORY_TEXT).unwrap();
    let task = ac
        .create_task_with(ApprovalMode::Auto, Some(project), Vec::new())
        .await
        .unwrap()
        .id;
    a.play(&turn(
        &a.scratch(task),
        &[("totals.md", SCRATCH_TEXT)],
        TRANSCRIPT_MARKER,
        &a.home().join("seen"),
    ));
    say(&ac, task, TASK_TEXT).await;
    synced(&ac).await;

    // Ada's second Machine decrypts all of it: the Scratch and the Project's
    // files as they arrive, the transcript when it continues the Task.
    server.sign_in(&bc, ADA).await;
    file_with(
        "the Scratch file on B",
        b.scratch(task).join("totals.md"),
        SCRATCH_TEXT,
    )
    .await;
    file_with(
        "the Instructions on B",
        b.project_directory(project).join("CLAUDE.md"),
        INSTRUCTIONS_TEXT,
    )
    .await;
    file_with(
        "the Memory on B",
        b.data()
            .join("memory")
            .join(project.to_string())
            .join("facts.md"),
        MEMORY_TEXT,
    )
    .await;
    let b_seen = b.home().join("seen");
    b.play(&turn(&b.scratch(task), &[], "b1", &b_seen));
    say(&bc, task, "and from B").await;
    let seen = fs::read_to_string(&b_seen).unwrap();
    assert!(seen.contains(TRANSCRIPT_MARKER), "{seen:?}");

    let blobs = every_file_in(&server.blobs());
    assert!(blobs.len() >= 4, "{} blobs", blobs.len());
    let held = everything_in(&server.database());
    for secret in [
        SCRATCH_TEXT,
        TRANSCRIPT_MARKER,
        MEMORY_TEXT,
        INSTRUCTIONS_TEXT,
        PROJECT_NAME,
        TASK_TEXT,
        "totals.md",
        "facts.md",
    ] {
        assert!(!held.contains(secret), "the database holds \"{secret}\"");
        assert!(
            blobs.iter().all(|blob| !blob.contains(secret)),
            "a blob holds \"{secret}\""
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_collaborator_fetches_and_decrypts_a_shared_tasks_scratch() {
    let server = Server::start(open()).await;
    let (ada, bo) = (Harness::start(&plain()), daemon());
    let (ac, bc) = (ada.client().await, bo.client().await);
    server.sign_in(&ac, ADA).await;
    server.sign_in(&bc, BO).await;
    let task = ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    ada.play(&turn(
        &ada.scratch(task),
        &[("shared/plan.md", SCRATCH_TEXT)],
        "a1",
        &ada.home().join("seen"),
    ));
    say(&ac, task, "the plan is in the Scratch").await;
    ac.invite_collaborator(task, BO.to_owned()).await.unwrap();

    // Ada's Account encrypted the blob; Bo's Machine fetches it through the
    // Task and opens it with the key Ada's event carries.
    file_with(
        "Ada's Scratch file on Bo's Machine",
        bo.scratch(task).join("shared/plan.md"),
        SCRATCH_TEXT,
    )
    .await;
    assert!(
        every_file_in(&server.blobs())
            .iter()
            .all(|blob| !blob.contains(SCRATCH_TEXT))
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_starters_key_the_server_swaps_after_the_invitation_shows_as_changed() {
    let three = Three::start().await;
    let task = three
        .ada
        .create_task_with(ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    say(&three.ada, task, "before Bo came").await;
    three
        .ada
        .invite_collaborator(task, BO.to_owned())
        .await
        .unwrap();
    until("Ada's message at Bo's", || async {
        messages(&three.bo, task)
            .await
            .contains(&"before Bo came".to_owned())
            .then_some(())
    })
    .await;
    let ada = Three::account(&three.ada).await;
    let starter = |keys: &[concierge_client::CollaboratorKey]| {
        keys.iter().find(|key| key.account == ada).unwrap().clone()
    };
    let before = starter(&three.bo.collaborator_keys(task).await.unwrap());
    assert!(!before.changed, "{before:?}");

    // The server hands out another key for Ada from now on, as one that
    // wanted to pass off its own invitations as hers would.
    let other = ensemblr_crypto::CollaboratorKeyPair::of(&ensemblr_crypto::AccountKey::from_bytes(
        [0xEE; 32],
    ))
    .public()
    .to_base64();
    rusqlite::Connection::open(three.server.database())
        .unwrap()
        .execute(
            "UPDATE accounts SET public_key = ?1 WHERE email = ?2",
            [other.as_str(), ADA],
        )
        .unwrap();

    let after = starter(&three.bo.collaborator_keys(task).await.unwrap());
    assert!(after.changed, "{after:?}");
    assert_eq!(
        after.fingerprint, before.fingerprint,
        "the pinned key shows"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_invitation_to_an_account_whose_key_the_server_swapped_is_refused() {
    let three = Three::start().await;
    let first = three
        .ada
        .create_task_with(ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    say(&three.ada, first, "before Bo came").await;
    three
        .ada
        .invite_collaborator(first, BO.to_owned())
        .await
        .unwrap();
    // The server hands out another key for Bo from now on.
    let other = ensemblr_crypto::CollaboratorKeyPair::of(&ensemblr_crypto::AccountKey::from_bytes(
        [0xEE; 32],
    ))
    .public()
    .to_base64();
    rusqlite::Connection::open(three.server.database())
        .unwrap()
        .execute(
            "UPDATE accounts SET public_key = ?1 WHERE email = ?2",
            [other.as_str(), BO],
        )
        .unwrap();
    let second = three
        .ada
        .create_task_with(ApprovalMode::Auto, None, Vec::new())
        .await
        .unwrap()
        .id;
    say(&three.ada, second, "for Bo too").await;

    let (kind, message) = refusal(
        three
            .ada
            .invite_collaborator(second, BO.to_owned())
            .await
            .unwrap_err(),
    );

    assert_eq!(kind, FailureKind::InvalidRequest);
    assert!(message.contains("changed"), "{message}");
    let subscription = three.ada.subscribe_task(second).await.unwrap();
    assert_eq!(subscription.state().sharing.collaborators, []);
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
    assert!(message.contains("didn't match"), "{message}");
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
    assert!(message.contains("didn't match"), "{message}");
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

    // Both sides see the same key for each Account in the Task, once Cy's
    // invitation has reached Bo too: Ada's message can come first.
    let on_ada = three.ada.collaborator_keys(task).await.unwrap();
    assert_eq!(on_ada.len(), 3, "{on_ada:?}");
    let on_bo = until("every Account's key at Bo's", || async {
        let keys = three.bo.collaborator_keys(task).await.ok()?;
        (keys.len() == on_ada.len()).then_some(keys)
    })
    .await;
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
