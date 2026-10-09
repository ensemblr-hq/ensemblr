//! The composer through `concierge-client`: the model a Task runs on, the
//! models and slash commands its `claude` offers, Attachments, and the
//! files "@" finds (ADR 0026).

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::fs;
use std::io;
use std::path::PathBuf;

use concierge_client::{Author, ClientError, EntryKind, FailureKind, Place, Update};
use concierge_core::{AccessLevel, ApprovalMode};
use support::{Fake, HANDSHAKE, Harness, REPLY, eventually, turn_finished, updates_until};

/// A handshake whose answer lists models and a command, then one turn.
const OFFERING: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{"models":[{"value":"default","displayName":"Default"},{"value":"opus","displayName":"Opus","description":"For complex work"}],"commands":[{"name":"review","description":"Review a change","argumentHint":"<pr>"}]}}}
"#;

/// The largest file an Attachment can be.
const MAX_ATTACHMENT: u64 = 50 * 1024 * 1024;

/// Refuses the `set_model` that follows its handshake.
const REFUSING_MODEL: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
<
> {"type":"control_response","response":{"subtype":"error","request_id":"{{request_id}}","error":"unknown model"}}
"#;

/// Reads a control request and says yes.
const ACCEPT: &str = r#"<
> {"type":"control_response","response":{"subtype":"success","request_id":"{{request_id}}","response":{}}}
"#;

/// Reads a control request and refuses it.
const REFUSE: &str = r#"<
> {"type":"control_response","response":{"subtype":"error","request_id":"{{request_id}}","error":"unknown model"}}
"#;

/// Not a step of the fake `claude`'s own: [`Gate::play`] makes it wait
/// there for the test.
const GATE: &str = "gate\n";

/// Reads the user's message and ends the turn once the test opens the
/// gate, so the test decides what happens while the turn runs.
const GATED_REPLY: &str = r#"<
> {"type":"system","subtype":"init","session_id":"{{session_id}}"}
gate
> {"type":"result","subtype":"success","is_error":false,"result":"Hello","session_id":"{{session_id}}"}
"#;

/// Where the fake `claude` waits for the test, so a test's steps happen
/// at a known point of its scenario rather than within a sleep.
struct Gate {
    /// Made by a `claude` once it waits at the gate.
    reached: PathBuf,
    /// Made by the test to let it, and every `claude` after it, go on.
    opened: PathBuf,
}

impl Gate {
    /// Makes every `claude` from now on play `scenario`, waiting at its
    /// [`GATE`] steps until the test opens the gate.
    fn play(harness: &Harness, scenario: &str) -> Self {
        let directory = harness.directory.path();
        let gate = Self {
            reached: directory.join("gate-reached"),
            opened: directory.join("gate-opened"),
        };
        let wait = format!(
            "run touch '{}'; while [ ! -e '{}' ]; do sleep 0.02; done\n",
            gate.reached.display(),
            gate.opened.display()
        );
        harness.play(&scenario.replace(GATE, &wait));
        gate
    }

    /// Whether a `claude` waits at the gate, or has.
    fn reached(&self) -> bool {
        self.reached.exists()
    }

    fn open(&self) -> io::Result<()> {
        fs::write(&self.opened, "")
    }
}

/// The kind of every line written to every `claude`: the control
/// request's subtype, or the line's type.
fn written_kinds(harness: &Harness) -> Vec<String> {
    harness
        .stdin()
        .iter()
        .map(|line| match line["type"].as_str().unwrap_or_default() {
            "control_request" => line["request"]["subtype"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            other => other.to_owned(),
        })
        .collect()
}

/// Where each `claude` started in [`written_kinds`]: its `initialize`.
fn starts(kinds: &[String]) -> Vec<usize> {
    (0..kinds.len())
        .filter(|&n| kinds[n] == "initialize")
        .collect()
}

/// Where each user message is in [`written_kinds`].
fn messages(kinds: &[String]) -> Vec<usize> {
    (0..kinds.len()).filter(|&n| kinds[n] == "user").collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_picked_model_is_kept_and_claude_starts_on_it() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    assert_eq!(task.model, None);

    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(subscription.state().task.model.as_deref(), Some("opus"));
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;
    assert!(harness.arguments().contains(&"--model=opus".to_owned()));

    // Back to the default: a `claude` started with `--model` isn't asked
    // to switch, it starts again without the flag before the next message.
    client
        .set_model(task.id, Some("default".to_owned()))
        .await
        .unwrap();
    assert_eq!(harness.started().len(), 1);
    client
        .send_message(task.id, "again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(harness.started().len(), 2);
    assert!(
        !harness.arguments().iter().any(|a| a.starts_with("--model")),
        "{:?}",
        harness.arguments()
    );
    assert!(
        !harness
            .stdin()
            .iter()
            .any(|line| line["request"]["subtype"] == "set_model"),
        "the old claude was asked to switch"
    );
    let listed = client.list_tasks(false).await.unwrap();
    assert_eq!(listed[0].model, None);
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let changes: Vec<Option<String>> = history
        .iter()
        .rev()
        .filter_map(|entry| match &entry.kind {
            EntryKind::ModelChanged { model } => Some(model.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(changes, [Some("opus".to_owned()), None]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_on_the_default_switches_models_without_restarting() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{ACCEPT}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();

    let switch = harness
        .stdin()
        .into_iter()
        .filter(|line| line["type"] == "control_request")
        .map(|line| line["request"].clone())
        .next_back()
        .unwrap();
    assert_eq!(
        switch,
        serde_json::json!({"subtype": "set_model", "model": "opus"})
    );
    assert_eq!(harness.started().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_claude_that_refuses_the_model_while_starting_starts_again_before_the_message() {
    let harness = Harness::start("");
    let gate = Gate::play(&harness, &format!("{GATE}{REFUSING_MODEL}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    // The model is picked while the first `claude` starts on the default.
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();
    // It has its scenario open; the one after it plays another.
    eventually(|| gate.reached()).await;
    harness.play(&format!("{HANDSHAKE}{REPLY}"));
    gate.open().unwrap();
    updates_until(&mut subscription, turn_finished).await;

    assert_eq!(harness.started().len(), 2);
    assert!(harness.arguments().contains(&"--model=opus".to_owned()));
    let kinds = written_kinds(&harness);
    let starts = starts(&kinds);
    assert_eq!(starts.len(), 2, "{kinds:?}");
    assert!(
        kinds[..starts[1]].contains(&"set_model".to_owned()),
        "{kinds:?}"
    );
    assert!(
        messages(&kinds)[0] > starts[1],
        "the first claude got the message: {kinds:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn going_back_to_the_default_while_claude_starts_on_a_model_starts_it_again_without_it() {
    let harness = Harness::start("");
    let gate = Gate::play(&harness, &format!("{GATE}{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    eventually(|| gate.reached()).await;

    // The first `claude` is still starting on `--model=opus`.
    client.set_model(task.id, None).await.unwrap();
    gate.open().unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert!(invocations[0].contains("--model=opus"), "{invocations:?}");
    assert!(!invocations[1].contains("--model"), "{invocations:?}");
    let kinds = written_kinds(&harness);
    assert!(!kinds.contains(&"set_model".to_owned()), "{kinds:?}");
    let starts = starts(&kinds);
    assert_eq!(messages(&kinds).len(), 1, "{kinds:?}");
    assert!(
        messages(&kinds)[0] > *starts.last().unwrap(),
        "the first claude got the message: {kinds:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_claude_that_refuses_the_model_starts_again_on_it_before_the_next_message() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REFUSE}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();
    assert_eq!(harness.started().len(), 1);
    client
        .send_message(task.id, "again", Vec::new())
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert!(!invocations[0].contains("--model"), "{invocations:?}");
    assert!(invocations[1].contains("--model=opus"), "{invocations:?}");
    let kinds = written_kinds(&harness);
    let starts = starts(&kinds);
    assert_eq!(starts.len(), 2, "{kinds:?}");
    assert!(
        kinds[..starts[1]].contains(&"set_model".to_owned()),
        "{kinds:?}"
    );
    let messages = messages(&kinds);
    assert_eq!(messages.len(), 2, "{kinds:?}");
    assert!(
        messages[0] < starts[1] && messages[1] > starts[1],
        "{kinds:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_message_sent_mid_turn_after_going_back_to_the_default_waits_for_a_claude_on_it() {
    let harness = Harness::start("");
    let gate = Gate::play(&harness, &format!("{HANDSHAKE}{GATED_REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    client
        .set_model(task.id, Some("opus".to_owned()))
        .await
        .unwrap();
    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    // The `claude` on `--model=opus` took the message and works on it.
    eventually(|| gate.reached()).await;

    client.set_model(task.id, None).await.unwrap();
    client
        .send_message(task.id, "again", Vec::new())
        .await
        .unwrap();
    // Both reached the Task while the turn on the old model still runs.
    gate.open().unwrap();
    updates_until(&mut subscription, turn_finished).await;
    updates_until(&mut subscription, turn_finished).await;

    let invocations = harness.invocations();
    assert_eq!(invocations.len(), 2, "{invocations:?}");
    assert!(invocations[0].contains("--model=opus"), "{invocations:?}");
    assert!(!invocations[1].contains("--model"), "{invocations:?}");
    let kinds = written_kinds(&harness);
    let starts = starts(&kinds);
    assert_eq!(starts.len(), 2, "{kinds:?}");
    let messages = messages(&kinds);
    assert_eq!(messages.len(), 2, "{kinds:?}");
    assert!(
        messages[0] < starts[1] && messages[1] > starts[1],
        "the claude on the old model got the second message: {kinds:?}"
    );
    let stdin = harness.stdin();
    let second = &stdin[messages[1]];
    assert!(second.to_string().contains("again"), "{second}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_that_cant_be_a_model_is_refused() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();

    let refused = client
        .set_model(task.id, Some("--bare".to_owned()))
        .await
        .unwrap_err();

    assert!(
        matches!(&refused, ClientError::Daemon(failure) if failure.kind == FailureKind::InvalidRequest),
        "{refused:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn what_claude_offers_reaches_the_task_and_the_next_one() {
    let harness = Harness::start(&format!("{OFFERING}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();
    assert_eq!(subscription.state().options.models, []);

    client
        .send_message(task.id, "hello", Vec::new())
        .await
        .unwrap();
    let updates = updates_until(&mut subscription, turn_finished).await;

    let offered = updates
        .iter()
        .find_map(|update| match update {
            Update::OptionsChanged { options } => Some(options.clone()),
            _ => None,
        })
        .unwrap();
    let models: Vec<&str> = offered.models.iter().map(|m| m.value.as_str()).collect();
    assert_eq!(models, ["default", "opus"]);
    assert_eq!(offered.commands[0].argument_hint, "<pr>");
    let next_task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let state = client
        .subscribe_task(next_task.id)
        .await
        .unwrap()
        .state()
        .clone();
    assert_eq!(state.options, offered);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_attachment_is_copied_into_the_scratch_and_claude_is_told_where() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let receipt = harness.folder("Taxes").join("receipt.pdf");
    fs::write(&receipt, "pdf").unwrap();
    let mut subscription = client.subscribe_task(task.id).await.unwrap();

    client
        .send_message(task.id, "File this", vec![receipt])
        .await
        .unwrap();
    updates_until(&mut subscription, turn_finished).await;

    let copy = harness
        .scratch(task.id)
        .join("attachments")
        .join("receipt.pdf");
    assert_eq!(fs::read_to_string(&copy).unwrap(), "pdf");
    let sent = harness
        .stdin()
        .into_iter()
        .find(|line| line["type"] == "user")
        .unwrap();
    let text = sent["message"]["content"][0]["text"].as_str().unwrap();
    assert!(text.starts_with("File this\n\n"), "{text}");
    assert!(text.contains(&copy.display().to_string()), "{text}");
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let message = history
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::Message {
                text, attachments, ..
            } if !attachments.is_empty() => Some((text.clone(), attachments.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(message, ("File this".to_owned(), vec![copy]));
    assert_eq!(client.outputs(task.id).await.unwrap(), []);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_attachment_that_cant_be_read_sends_nothing() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let missing = harness.folder("Taxes").join("missing.pdf");

    let refused = client
        .send_message(task.id, "File this", vec![missing])
        .await
        .unwrap_err();

    assert!(
        matches!(&refused, ClientError::Daemon(failure) if failure.kind == FailureKind::InvalidRequest),
        "{refused:?}"
    );
    assert_eq!(harness.started(), Vec::<u32>::new());
    let history = client.history(task.id, None, 100).await.unwrap().entries;
    assert!(
        !history
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Message { .. })),
        "{history:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_to_one_task_keep_their_order_while_attachments_copy() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}{REPLY}"));
    let client = harness.client().await;
    let task = client.create_task(ApprovalMode::Ask).await.unwrap();
    let large = harness.folder("Taxes").join("large.bin");
    fs::File::create(&large)
        .unwrap()
        .set_len(MAX_ATTACHMENT)
        .unwrap();

    // The first goes out first; its copy takes a while.
    let (first, second) = tokio::join!(
        client.send_message(task.id, "first", vec![large]),
        client.send_message(task.id, "second", Vec::new()),
    );
    first.unwrap();
    second.unwrap();

    let history = client.history(task.id, None, 100).await.unwrap().entries;
    let messages: Vec<String> = history
        .iter()
        .rev()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Message {
                author: Author::User,
                text,
                ..
            } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(messages, ["first", "second"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn another_tasks_request_does_not_wait_for_a_copy() {
    let harness = Harness::start(&format!("{HANDSHAKE}{REPLY}"));
    let client = harness.client().await;
    let copying = client.create_task(ApprovalMode::Ask).await.unwrap();
    let other = client.create_task(ApprovalMode::Ask).await.unwrap();
    let large: Vec<_> = (0..3)
        .map(|n| {
            let path = harness.folder("Taxes").join(format!("large-{n}.bin"));
            fs::File::create(&path)
                .unwrap()
                .set_len(MAX_ATTACHMENT)
                .unwrap();
            path
        })
        .collect();
    let last = harness
        .scratch(copying.id)
        .join("attachments")
        .join("large-2.bin");

    let send = client.send_message(copying.id, "big", large);
    tokio::pin!(send);
    let interrupt = client.interrupt(other.id);
    // The message goes out first; the other Task's answer comes back
    // while its Attachments are still being copied.
    tokio::select! {
        biased;
        finished = &mut send => panic!("the copy finished first: {finished:?}"),
        interrupted = interrupt => interrupted.unwrap(),
    }
    let copied = fs::metadata(&last).is_ok_and(|copy| copy.len() == MAX_ATTACHMENT);
    assert!(!copied, "the other Task waited for the copy");
    send.await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn at_finds_the_tasks_folders_and_home_but_never_secrets() {
    let harness = Harness::start(HANDSHAKE);
    let client = harness.client().await;
    let folder = harness.folder("Taxes");
    fs::write(folder.join("receipt.pdf"), "").unwrap();
    let home = harness.home();
    fs::create_dir_all(home.join("Documents")).unwrap();
    fs::write(home.join("Documents/notes.md"), "").unwrap();
    fs::create_dir_all(home.join(".ssh")).unwrap();
    fs::write(home.join(".ssh/id_ed25519"), "").unwrap();
    fs::create_dir_all(home.join(".aws")).unwrap();
    fs::write(home.join(".aws/credentials"), "").unwrap();
    let task = client
        .create_task_at(
            AccessLevel::FullAccess,
            ApprovalMode::Ask,
            None,
            vec![folder.clone()],
        )
        .await
        .unwrap();

    let receipts = client.find_files(task.id, "rcpt", 10).await.unwrap();
    let notes = client.find_files(task.id, "notes", 10).await.unwrap();
    let secrets = client.find_files(task.id, "cred", 10).await.unwrap();
    let keys = client.find_files(task.id, "id_ed", 10).await.unwrap();

    assert_eq!(receipts.len(), 1);
    assert_eq!(receipts[0].place, Place::Folder);
    assert_eq!(receipts[0].path, folder.join("receipt.pdf"));
    assert_eq!(receipts[0].shown, "receipt.pdf");
    // A Chat at Full access runs in the home directory.
    assert_eq!(notes[0].place, Place::Home);
    assert_eq!(notes[0].mention, "Documents/notes.md");
    assert_eq!(secrets, []);
    assert_eq!(keys, []);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sandboxed_task_finds_only_its_scratch() {
    let harness = Harness::with(&Fake {
        scenario: HANDSHAKE,
        sandbox: true,
        ..Fake::default()
    });
    let client = harness.client().await;
    let folder = harness.folder("Taxes");
    fs::write(folder.join("receipt.pdf"), "").unwrap();
    fs::create_dir_all(harness.home().join("Documents")).unwrap();
    fs::write(harness.home().join("Documents/receipt-old.pdf"), "").unwrap();
    let task = client
        .create_task_at(
            AccessLevel::Sandboxed,
            ApprovalMode::Ask,
            None,
            vec![folder],
        )
        .await
        .unwrap();
    let scratch = harness.scratch(task.id);
    fs::create_dir_all(&scratch).unwrap();
    fs::write(scratch.join("receipt-draft.md"), "").unwrap();

    let found = client.find_files(task.id, "receipt", 10).await.unwrap();

    let shown: Vec<(&str, Place)> = found
        .iter()
        .map(|found| (found.shown.as_str(), found.place))
        .collect();
    assert_eq!(shown, [("receipt-draft.md", Place::Scratch)]);
}
