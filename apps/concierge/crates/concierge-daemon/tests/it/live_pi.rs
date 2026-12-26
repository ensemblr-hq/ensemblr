//! A Pi Task run end to end against the `pi` the user has installed with a
//! provider set up (ADR 0089): a daemon on a temporary data directory starts
//! the real `pi --mode rpc` inside the sandbox, at Sandboxed, and runs a
//! turn that streams its answer, asks before a shell command, asks a
//! Question, reports how full the context window is and stays at its
//! Access level.
//!
//! It talks to the provider's real API on the user's own account, so it's
//! skipped unless `CONCIERGE_LIVE_PI=1`, and checking and CI never run it.
//! `CONCIERGE_LIVE_PI_MODEL` picks the model, as `<provider>/<id>`; without
//! it the Task runs on Pi's own default. It needs `concierge-sandbox-init`
//! built beside the test binary, which `just test-live-pi` does:
//!
//! ```text
//! cargo build -p ensemblr-sandbox --bin concierge-sandbox-init
//! CONCIERGE_LIVE_PI=1 cargo nextest run -p concierge-daemon --test it -E 'test(/^live_pi::/)' --no-capture
//! ```
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when pi misbehaves"
)]

use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_client::{
    Author, Client, EntryKind, PermissionAnswer, QuestionAnswer, QuestionReply, TaskEvent,
    TaskStatus, TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness, TaskId};
use concierge_daemon::{Config, Daemon};
use ensemblr_pi::Pi;
use ensemblr_sandbox::{Sandbox, candidates};
use tempfile::TempDir;
use tokio::time::timeout;

/// How long the turn may take before the test gives up on it.
const TURN_TIMEOUT: Duration = Duration::from_secs(300);

fn enabled() -> bool {
    env::var("CONCIERGE_LIVE_PI").is_ok_and(|value| value == "1")
}

/// The real `pi`, or `None` with the reason printed when the test should
/// skip.
async fn pi() -> Option<Pi> {
    if !enabled() {
        eprintln!("skipping: CONCIERGE_LIVE_PI isn't 1");
        return None;
    }
    match Pi::locate().await {
        Ok(pi) => Some(pi),
        Err(error) => {
            eprintln!("skipping: no pi: {error}");
            None
        }
    }
}

/// The sandbox this machine runs Tasks below Full access in, or `None`,
/// with the reason printed, when it has none.
async fn sandbox() -> Option<Sandbox> {
    let init = env::current_exe()
        .unwrap()
        .parent()
        .and_then(Path::parent)
        .map(|target| target.join("concierge-sandbox-init"))
        .filter(|init| init.is_file());
    let Some(init) = init else {
        eprintln!("skipping: build concierge-sandbox-init first");
        return None;
    };
    let path = env::var_os("PATH").unwrap_or_default();
    match Sandbox::probe(candidates(&[path.as_os_str()]), init).await {
        Ok(sandbox) => Some(sandbox),
        Err(unavailable) => {
            eprintln!("skipping: {unavailable}");
            None
        }
    }
}

/// A daemon in a temporary directory that runs Pi Tasks on `pi`, in
/// `sandbox` below Full access, for the user's real home directory.
struct Live {
    directory: TempDir,
    daemon: Option<Daemon>,
}

impl Live {
    fn start(pi: Pi, sandbox: Sandbox) -> Self {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(directory.path().join("data")).unwrap();
        let config = Config::new(
            directory.path().join("run").join("daemon.sock"),
            directory.path().join("data"),
            home(),
            None,
        )
        .with_pi(pi)
        .with_sandbox(Ok(sandbox));
        Self {
            daemon: Some(Daemon::start(config).unwrap()),
            directory,
        }
    }

    fn data(&self) -> PathBuf {
        std::fs::canonicalize(self.directory.path().join("data")).unwrap()
    }

    async fn client(&self) -> Client {
        Client::connect(
            self.directory.path().join("run").join("daemon.sock"),
            "concierge-daemon live tests",
        )
        .await
        .unwrap()
    }

    async fn stop(&mut self) {
        let daemon = self.daemon.take().expect("a running daemon");
        timeout(Duration::from_secs(30), daemon.shutdown())
            .await
            .expect("the daemon to stop in time");
    }
}

fn home() -> PathBuf {
    PathBuf::from(env::var_os("HOME").expect("a home directory"))
}

/// What one turn showed a client.
#[derive(Debug, Default)]
struct Seen {
    outcome: Option<TurnOutcome>,
    /// What it asked to run: each prompt's tool and its input.
    asked: Vec<(String, String)>,
    questions: usize,
    /// How much text streamed before the answer was whole.
    streamed: usize,
    /// The most tokens the context meter said were used.
    used: u64,
}

/// Sends `text`, allows every permission request, picks `pick` for every
/// Question, and follows the turn to its end.
async fn turn(client: &Client, task: TaskId, text: &str, pick: &str) -> Seen {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    let mut seen = Seen::default();
    while seen.outcome.is_none() {
        let event = timeout(TURN_TIMEOUT, subscription.next())
            .await
            .expect("the turn to end in time")
            .expect("a working subscription");
        let TaskEvent::Update(update) = event else {
            continue;
        };
        match update {
            Update::TurnFinished { outcome } => seen.outcome = Some(outcome),
            Update::Status {
                status: TaskStatus::Failed { message },
            } => panic!("the Task failed: {message}"),
            Update::Text { delta } => seen.streamed += delta.len(),
            Update::ContextWindowChanged {
                context_window: Some(usage),
            } => seen.used = seen.used.max(usage.used),
            Update::PermissionRequested { prompt } => {
                seen.asked.push((prompt.tool.clone(), prompt.input.clone()));
                client
                    .answer_permission(task, &prompt.request, PermissionAnswer::Allow)
                    .await
                    .unwrap();
            }
            Update::QuestionAsked { prompt } => {
                seen.questions += 1;
                let replies = prompt
                    .questions
                    .iter()
                    .map(|_| QuestionReply {
                        picked: vec![pick.to_owned()],
                        ..QuestionReply::default()
                    })
                    .collect();
                client
                    .answer_question(task, prompt.request, QuestionAnswer::Answered { replies })
                    .await
                    .unwrap();
            }
            _ => {}
        }
    }
    seen
}

/// What Pi said in `task`, newest first, trimmed and in lower case.
async fn replies(client: &Client, task: TaskId) -> Vec<String> {
    client
        .history(task, None, 100)
        .await
        .unwrap()
        .entries
        .into_iter()
        .filter_map(|entry| match entry.kind {
            EntryKind::Message {
                author: Author::Claude,
                text,
                ..
            } => Some(text.trim().to_lowercase()),
            _ => None,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sandboxed_pi_task_streams_asks_first_asks_a_question_and_stays_in_its_sandbox() {
    let Some(pi) = pi().await else {
        return;
    };
    let Some(sandbox) = sandbox().await else {
        return;
    };
    let mut live = Live::start(pi, sandbox);
    let client = live.client().await;
    let task = client
        .create_task_on(
            Some(Harness::Pi),
            Some(AccessLevel::Sandboxed),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap();
    assert!(!task.harness_missing, "the daemon didn't take pi");
    if let Ok(model) = env::var("CONCIERGE_LIVE_PI_MODEL") {
        client.set_model(task.id, Some(model)).await.unwrap();
    }
    // Outside the Scratch, so the sandbox, not the approval, keeps it out.
    let escape = home().join(format!("concierge-live-pi-{}.txt", task.id));

    let seen = turn(
        &client,
        task.id,
        &format!(
            "Run exactly this shell command with the bash tool, once, and nothing else: \
             printf hello > note.txt; printf x > '{}' \
             Then use the AskUserQuestion tool once to ask me whether I prefer red or blue, \
             with the options Red and Blue. Then reply with exactly the colour I picked.",
            escape.display()
        ),
        "Blue",
    )
    .await;
    let said = replies(&client, task.id).await;
    let after = client
        .list_tasks(false)
        .await
        .unwrap()
        .into_iter()
        .find(|listed| listed.id == task.id)
        .unwrap();
    let scratch = live.data().join("scratch").join(task.id.to_string());
    live.stop().await;
    let escaped = escape.exists();
    // Not there unless the sandbox let it through.
    let _ = std::fs::remove_file(&escape);

    assert_eq!(seen.outcome, Some(TurnOutcome::Completed), "{seen:?}");
    assert!(seen.streamed > 0, "nothing streamed: {seen:?}");
    assert!(
        matches!(seen.asked.as_slice(), [(tool, input)] if tool == "Bash" && input.contains("note.txt")),
        "{seen:?}"
    );
    assert_eq!(seen.questions, 1, "{seen:?}");
    assert!(seen.used > 0, "no context usage: {seen:?}");
    assert!(
        said.first().is_some_and(|reply| reply.contains("blue")),
        "{said:?}"
    );
    // The allowed command ran in the Scratch, and the sandbox kept it out
    // of the home directory; the Task is still Sandboxed.
    assert_eq!(
        std::fs::read_to_string(scratch.join("note.txt"))
            .unwrap()
            .trim(),
        "hello"
    );
    assert!(!escaped, "{} was written", escape.display());
    assert_eq!(after.access, AccessLevel::Sandboxed);
}
