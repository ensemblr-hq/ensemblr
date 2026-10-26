//! Published copies of a Task, and removing a deleted Task from the Sync
//! server for good (ADR 0079, 0095, 0098), through daemons signed in to a
//! Sync server on loopback. A copy is opened the way the reader page opens
//! it: its ciphertext fetched and decrypted with the key after the `#`.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::future::Future;
use std::path::Path;
use std::time::Duration;

use concierge_client::{Client, Entry, EntryKind};
use concierge_core::{ApprovalMode, EmailAddress, MachineId, SignInCode, TaskId};
use concierge_event::tombstone;
use ensemblr_crypto::PublishedKey;
use ensemblr_sync::client::{ServerAddress, SyncClient};
use ensemblr_sync::wire::{MachineToken, PullRequest, SignInRequest, WireEvent};
use rusqlite::{Connection, OpenFlags};
use support::server::{Server, open};
use support::{Fake, HANDSHAKE, Harness, PATIENCE, REPLY, turn_finished, updates_until};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::{sleep, timeout};
use uuid::Uuid;

const ADA: &str = "ada@example.com";

const INIT: &str =
    "> {\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"{{session_id}}\"}\n";
const ANSWER: &str = "> {\"type\":\"assistant\",\"message\":{\"id\":\"m1\",\"content\":[{\"type\":\"text\",\"text\":\"Hello\"}]},\"session_id\":\"{{session_id}}\",\"parent_tool_use_id\":null}\n";
const RESULT: &str = "> {\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"Hello\",\"session_id\":\"{{session_id}}\"}\n";

/// A turn that answers at once.
fn quick() -> String {
    format!("{HANDSHAKE}{REPLY}")
}

/// A turn that writes `text` to `name` in `scratch`, then answers; and a
/// second turn that only answers.
fn writes_then_answers(scratch: &Path, name: &str, text: &str) -> String {
    format!(
        "{HANDSHAKE}<\n{INIT}run mkdir -p '{dir}' && printf '%s' '{text}' > '{file}'\n{ANSWER}{RESULT}<\n{INIT}{ANSWER}{RESULT}",
        dir = scratch.display(),
        file = scratch.join(name).display()
    )
}

/// A daemon signed in to `server`, if `server` is given.
async fn machine(scenario: &str, server: Option<&Server>) -> (Harness, Client) {
    let harness = Harness::with(&Fake {
        scenario,
        ..Fake::default()
    });
    let client = harness.client().await;
    if let Some(server) = server {
        server.sign_in(&client, ADA).await;
    }
    (harness, client)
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

/// Sends `text` in `task` and waits for the turn to end.
async fn say(client: &Client, task: TaskId, text: &str) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    updates_until(&mut subscription, turn_finished).await;
}

/// What `client` has of `task`'s history, or `None` while it has none.
async fn history(client: &Client, task: TaskId) -> Option<Vec<Entry>> {
    let (entries, _subscription) = client.attach(task).await.ok()?;
    Some(entries)
}

/// The answer to `GET url` with no cookies: its status and its body. What
/// follows a `#` stays here, as a browser keeps it.
async fn get(url: &str) -> (u16, Vec<u8>) {
    let url = url.split('#').next().unwrap_or(url);
    let rest = url.strip_prefix("http://").expect("an http address");
    let (host, path) = rest.split_once('/').expect("a path");
    let mut stream = TcpStream::connect(host).await.unwrap();
    // HTTP/1.0 keeps the answer from being chunked.
    stream
        .write_all(format!("GET /{path} HTTP/1.0\r\nHost: {host}\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).await.unwrap();
    let split = answer
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("a header");
    let head = String::from_utf8_lossy(&answer[..split]).into_owned();
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .expect("a status");
    (status, answer[split + 4..].to_vec())
}

/// A fresh Machine of the Account that only looks at what the server holds.
struct Probe {
    client: SyncClient,
    token: MachineToken,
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
        Self {
            client,
            token: signed.token,
        }
    }

    /// Every event the server holds of `task`.
    async fn events_of(&self, task: TaskId) -> Vec<WireEvent> {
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
            .filter(|event| event.task == Some(task.uuid()))
            .collect()
    }
}

/// A copy of the history database in `data`, opened to read.
fn database(data: &Path) -> (tempfile::TempDir, Connection) {
    let copy = tempfile::tempdir().unwrap();
    for entry in fs::read_dir(data).unwrap() {
        let entry = entry.unwrap();
        if entry
            .file_name()
            .to_string_lossy()
            .starts_with("concierge.db")
        {
            fs::copy(entry.path(), copy.path().join(entry.file_name())).unwrap();
        }
    }
    let connection = Connection::open_with_flags(
        copy.path().join("concierge.db"),
        OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .unwrap();
    (copy, connection)
}

/// The payloads of the events the database in `data` holds of `task`.
fn payloads(data: &Path, task: TaskId) -> Vec<String> {
    let (_copy, connection) = database(data);
    let mut select = connection
        .prepare("SELECT payload FROM events WHERE task = ?1")
        .unwrap();
    select
        .query_map([task.uuid().into_bytes()], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// Whether any event the database in `data` holds says `text`.
fn says(data: &Path, text: &str) -> bool {
    let (_copy, connection) = database(data);
    connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM events WHERE instr(payload, ?1) > 0)",
            [text],
            |row| row.get(0),
        )
        .unwrap()
}

/// A Task `ac` made a note in and talked about.
async fn task_with_a_note(a: &Harness, ac: &Client) -> TaskId {
    let task = ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    a.play(&writes_then_answers(
        &a.scratch(task),
        "note.txt",
        "remember the milk",
    ));
    say(ac, task, "make a note").await;
    task
}

/// A copy's address split at its `#`: the page and the key.
fn split_address(url: &str) -> (&str, PublishedKey) {
    let (page, key) = url.split_once('#').expect("a key after the #");
    (page, PublishedKey::from_base64url(key).unwrap())
}

/// The copy's id: the last part of its page's path, which is also what its
/// parts are sealed for.
fn id_of(page: &str) -> &str {
    page.rsplit('/').next().unwrap_or(page)
}

/// The copy at `url` as the reader page opens it: its document, fetched
/// and decrypted. `None` when the server doesn't send it.
async fn read_copy(url: &str) -> Option<serde_json::Value> {
    let (page, key) = split_address(url);
    let (status, sealed) = get(&format!("{page}/document")).await;
    if status != 200 {
        return None;
    }
    Some(serde_json::from_slice(&key.open_document(id_of(page), &sealed).unwrap()).unwrap())
}

/// The page's body of the copy at `url`.
async fn body_of(url: &str) -> String {
    let document = read_copy(url).await.expect("the copy opens");
    document["body"].as_str().unwrap().to_owned()
}

/// File `number` of the copy at `url`, fetched and decrypted.
async fn file_of(url: &str, number: u64) -> (u16, Vec<u8>) {
    let (page, key) = split_address(url);
    let (status, sealed) = get(&format!("{page}/files/{number}")).await;
    if status != 200 {
        return (status, sealed);
    }
    (
        status,
        key.open_file(id_of(page), number_u32(number), &sealed)
            .unwrap(),
    )
}

fn number_u32(number: u64) -> u32 {
    u32::try_from(number).unwrap()
}

/// Every file below `directory`, with its bytes.
fn files_below(directory: &Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                files_below(&path)
            } else {
                vec![(path.clone(), fs::read(&path).unwrap())]
            }
        })
        .collect()
}

fn holds(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_published_task_opens_at_its_address_with_its_files_and_a_later_turn_does_not_change_it()
{
    let server = Server::start(open()).await;
    let (a, ac) = machine(&quick(), Some(&server)).await;
    let task = task_with_a_note(&a, &ac).await;
    assert_eq!(ac.published_copies(task).await.unwrap(), []);

    let copies = ac.publish(task).await.unwrap();

    assert_eq!(copies.len(), 1);
    let url = &copies[0].url;
    let (page, key) = split_address(url);
    assert_eq!(page, format!("{}/p/{}", server.address(), copies[0].id));
    assert_eq!(key.to_base64url().len(), 43);
    assert_eq!(ac.published_copies(task).await.unwrap(), copies);
    let (status, shell) = get(page).await;
    let shell = String::from_utf8(shell).unwrap();
    assert_eq!(status, 200, "{shell}");
    assert!(shell.contains("<script>"), "{shell}");
    assert!(!shell.contains("make a note"), "{shell}");
    let document = read_copy(url).await.unwrap();
    assert_eq!(document["version"], 1);
    assert_eq!(
        document["files"],
        serde_json::json!([{ "number": 0, "name": "note.txt", "type": "text/plain", "size": 17 }])
    );
    let body = document["body"].as_str().unwrap();
    assert!(body.contains("make a note"), "{body}");
    assert!(
        body.contains("<pre class=lines>remember the milk</pre>"),
        "{body}"
    );
    assert!(body.contains("<a data-file=0>"), "{body}");
    let (status, file) = file_of(url, 0).await;
    assert_eq!((status, file.as_slice()), (200, &b"remember the milk"[..]));

    // A turn sent after publishing reaches no copy.
    say(&ac, task, "a later question").await;
    let body = body_of(url).await;
    assert!(body.contains("make a note"), "{body}");
    assert!(!body.contains("a later question"), "{body}");
    // A wrong key opens nothing.
    let (_, sealed) = get(&format!("{page}/document")).await;
    assert!(
        PublishedKey::from_bytes([9; 32])
            .open_document(id_of(page), &sealed)
            .is_err()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_server_holds_none_of_a_published_copys_plaintext() {
    let server = Server::start(open()).await;
    let (a, ac) = machine(&quick(), Some(&server)).await;
    let task = task_with_a_note(&a, &ac).await;

    let copies = ac.publish(task).await.unwrap();

    assert!(body_of(&copies[0].url).await.contains("make a note"));
    let database = server.database();
    let connection =
        Connection::open_with_flags(&database, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let document: Vec<u8> = connection
        .query_row("SELECT document FROM published_copies", [], |row| {
            row.get(0)
        })
        .unwrap();
    let named: Vec<String> = connection
        .prepare("SELECT hash FROM published_files")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(named.len(), 1);
    let blobs = files_below(&database.with_file_name("blobs"));
    let copy_blobs: Vec<_> = blobs
        .iter()
        .filter(|(path, _)| named.iter().any(|hash| path.ends_with(hash)))
        .collect();
    assert_eq!(copy_blobs.len(), 1, "{blobs:?}");
    let mut database_files = files_below(database.parent().unwrap());
    database_files.retain(|(path, _)| {
        path.file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("server.db"))
    });
    for text in ["make a note", "Hello", "remember the milk", "note.txt"] {
        assert!(!holds(&document, text), "the document holds {text}");
        for (path, bytes) in &copy_blobs {
            assert!(!holds(bytes, text), "{} holds {text}", path.display());
        }
        for (path, bytes) in &database_files {
            if text != "remember the milk" {
                assert!(!holds(bytes, text), "{} holds {text}", path.display());
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn publishing_again_makes_a_new_copy_and_unpublishing_removes_each_with_its_files() {
    let server = Server::start(open()).await;
    let (a, ac) = machine(&quick(), Some(&server)).await;
    let task = task_with_a_note(&a, &ac).await;
    let first = ac.publish(task).await.unwrap();
    say(&ac, task, "a later question").await;

    let both = ac.publish(task).await.unwrap();

    assert_eq!(both.len(), 2);
    assert_ne!(both[0].id, first[0].id, "a new address");
    assert_ne!(
        split_address(&both[0].url).1,
        split_address(&first[0].url).1,
        "a new key"
    );
    assert_eq!(both[1], first[0], "the old copy stays, listed after");
    assert!(!body_of(&first[0].url).await.contains("a later question"));
    assert!(body_of(&both[0].url).await.contains("a later question"));

    let left = ac.unpublish(task, both[0].id.clone()).await.unwrap();
    assert_eq!(left, first);
    let (page, _) = split_address(&both[0].url);
    assert_eq!(get(page).await.0, 404);
    assert!(read_copy(&both[0].url).await.is_none());
    assert_eq!(file_of(&both[0].url, 0).await.0, 404);
    assert!(read_copy(&first[0].url).await.is_some());
    let none = ac.unpublish(task, first[0].id.clone()).await.unwrap();
    assert_eq!(none, []);
    assert!(read_copy(&first[0].url).await.is_none());
    assert_eq!(ac.published_copies(task).await.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_is_not_signed_in_publishes_nothing_and_lists_no_copies() {
    let (a, ac) = machine(&quick(), None).await;
    let task = task_with_a_note(&a, &ac).await;

    let refused = ac.publish(task).await.unwrap_err().to_string();
    let copies = ac.published_copies(task).await.unwrap();
    let removal = ac.remove_from_server(task).await.unwrap_err().to_string();

    assert!(refused.contains("Sign this Machine in"), "{refused}");
    assert_eq!(copies, []);
    assert!(removal.contains("Delete the Task first"), "{removal}");
    assert_eq!(ac.storage().await.unwrap().sync_server, None);
    ac.delete_task(task).await.unwrap();
    let removal = ac.remove_from_server(task).await.unwrap_err().to_string();
    assert!(removal.contains("Sign this Machine in"), "{removal}");
}

#[tokio::test(flavor = "multi_thread")]
async fn storage_names_the_server_this_machine_is_signed_in_to() {
    let server = Server::start(open()).await;
    let (_a, ac) = machine(&quick(), Some(&server)).await;

    assert_eq!(
        ac.storage().await.unwrap().sync_server,
        Some(server.address())
    );
}

/// A turn that edits `notes` through Claude's file tool.
fn editing(notes: &Path) -> String {
    format!(
        "{HANDSHAKE}<\n{INIT}> {{\"type\":\"assistant\",\"message\":{{\"id\":\"m-1\",\"content\":[{{\"type\":\"tool_use\",\"id\":\"edit-1\",\"name\":\"Edit\",\"input\":{{\"file_path\":\"{}\"}}}}]}},\"session_id\":\"{{{{session_id}}}}\",\"parent_tool_use_id\":null}}\n> {{\"type\":\"user\",\"message\":{{\"role\":\"user\",\"content\":[{{\"type\":\"tool_result\",\"tool_use_id\":\"edit-1\",\"content\":\"done\",\"is_error\":false}}]}},\"session_id\":\"{{{{session_id}}}}\",\"parent_tool_use_id\":null}}\n{RESULT}",
        notes.display()
    )
}

/// A Task that edited a file in a Folder and was deleted, which leaves the
/// file listed in Storage.
async fn deleted_task_that_left_a_file(harness: &Harness, client: &Client) -> TaskId {
    let folder = harness.folder("Notes");
    let notes = folder.join("notes.md");
    fs::write(&notes, "Groceries\n").unwrap();
    harness.play(&editing(&notes));
    let task = client
        .create_task_with(ApprovalMode::Auto, None, vec![folder])
        .await
        .unwrap()
        .id;
    say(client, task, "add milk").await;
    client.delete_task(task).await.unwrap();
    task
}

/// Whether Storage offers "Remove from the server" for `task`.
async fn offered(client: &Client, task: TaskId) -> bool {
    let report = client.storage().await.unwrap();
    report
        .tasks
        .iter()
        .find(|stored| stored.id == task)
        .unwrap_or_else(|| panic!("{task} isn't listed: {report:?}"))
        .removable_from_server
}

#[tokio::test(flavor = "multi_thread")]
async fn storage_offers_removal_from_the_server_for_a_deleted_task_while_signed_in() {
    let server = Server::start(open()).await;
    let (a, ac) = machine(&quick(), Some(&server)).await;
    let (b, bc) = machine(&quick(), None).await;

    let signed_in = deleted_task_that_left_a_file(&a, &ac).await;
    let signed_out = deleted_task_that_left_a_file(&b, &bc).await;

    assert!(offered(&ac, signed_in).await);
    assert!(!offered(&bc, signed_out).await, "not signed in");
    // A Task that is still there isn't offered.
    let live = ac.create_task(ApprovalMode::Auto).await.unwrap().id;
    let report = ac.storage().await.unwrap();
    assert!(
        report
            .tasks
            .iter()
            .filter(|stored| stored.id == live)
            .all(|stored| !stored.removable_from_server)
    );
    // The report that comes back from moving files to the trash says it too.
    let outcome = ac.trash_files(Vec::new()).await.unwrap();
    assert!(
        outcome
            .report
            .tasks
            .iter()
            .find(|stored| stored.id == signed_in)
            .unwrap()
            .removable_from_server
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_deleted_task_is_removed_from_the_server() {
    let server = Server::start(open()).await;
    let (a, ac) = machine(&quick(), Some(&server)).await;
    let task = task_with_a_note(&a, &ac).await;

    let refused = ac.remove_from_server(task).await.unwrap_err().to_string();

    assert!(
        refused
            .contains("Delete the Task first: only a deleted Task can be removed from the server."),
        "{refused}"
    );
    assert!(
        history(&ac, task).await.is_some(),
        "the Task is still there"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_removed_from_the_server_leaves_only_tombstones_on_the_server_and_both_machines() {
    let server = Server::start(open()).await;
    let (a, ac) = machine(&quick(), Some(&server)).await;
    let (b, bc) = machine(&quick(), Some(&server)).await;
    let task = task_with_a_note(&a, &ac).await;
    until("the note on B", || async {
        (fs::read_to_string(b.scratch(task).join("note.txt")).ok()? == "remember the milk")
            .then_some(())
    })
    .await;
    let copies = ac.publish(task).await.unwrap();

    ac.delete_task(task).await.unwrap();
    ac.remove_from_server(task).await.unwrap();

    until("B dropping the Task", || async {
        (!says(&b.data(), "make a note")
            && !b.scratch(task).exists()
            && bc
                .list_tasks(false)
                .await
                .unwrap()
                .iter()
                .all(|info| info.id != task))
        .then_some(())
    })
    .await;
    let probe = Probe::join(&server).await;
    for (what, events) in [
        ("the server", probe.events_of(task).await.len()),
        ("A", payloads(&a.data(), task).len()),
        ("B", payloads(&b.data(), task).len()),
    ] {
        assert!(events > 0, "{what} lost the events' numbers");
    }
    let held_by_the_server = probe.events_of(task).await;
    assert!(
        held_by_the_server
            .iter()
            .all(|event| event.tombstone && event.payload.is_empty())
    );
    for data in [a.data(), b.data()] {
        assert!(
            payloads(&data, task)
                .iter()
                .all(|payload| *payload == tombstone(task))
        );
        assert!(!says(&data, "make a note"));
    }
    for client in [&ac, &bc] {
        let report = client.storage().await.unwrap();
        assert!(report.tasks.iter().all(|stored| stored.id != task));
        assert!(history(client, task).await.is_none());
    }
    assert!(!a.scratch(task).exists());
    assert_eq!(get(&copies[0].url).await.0, 404, "its copy went with it");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_machine_that_was_off_for_the_removal_drops_its_originals_and_brings_nothing_back() {
    let server = Server::start(open()).await;
    let (a, ac) = machine(&quick(), Some(&server)).await;
    let (mut b, bc) = machine(&quick(), Some(&server)).await;
    let task = task_with_a_note(&a, &ac).await;
    until("the Task on B", || async {
        let entries = history(&bc, task).await?;
        (entries.iter().any(has_text("make a note"))).then_some(())
    })
    .await;
    until("the note on B", || async {
        b.scratch(task).join("note.txt").exists().then_some(())
    })
    .await;
    b.stop().await;
    assert!(says(&b.data(), "make a note"), "B still holds the original");

    ac.delete_task(task).await.unwrap();
    ac.remove_from_server(task).await.unwrap();
    b.restart();
    let bc = b.client().await;

    until("B dropping the Task", || async {
        (!says(&b.data(), "make a note")
            && !b.scratch(task).exists()
            && bc
                .list_tasks(false)
                .await
                .unwrap()
                .iter()
                .all(|info| info.id != task))
        .then_some(())
    })
    .await;
    // Give B's push a chance to bring something back, then look at what a
    // Machine that joins now is given.
    sleep(Duration::from_millis(500)).await;
    let probe = Probe::join(&server).await;
    let held = probe.events_of(task).await;
    assert_ne!(held.len(), 0);
    assert!(
        held.iter()
            .all(|event| event.tombstone && event.payload.is_empty())
    );
    assert!(
        payloads(&b.data(), task)
            .iter()
            .all(|payload| *payload == tombstone(task))
    );
}

fn has_text(text: &'static str) -> impl Fn(&Entry) -> bool {
    move |entry| matches!(&entry.kind, EntryKind::Message { text: said, .. } if said == text)
}
