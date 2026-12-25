//! A Codex Task run end to end against the `codex` the user has installed
//! and signed in (ADR 0087): a daemon on a temporary data directory starts
//! the real `codex app-server`, runs a turn, records the thread Codex
//! picked, and resumes it after a restart.
//!
//! It talks to the real API on the user's own account, so it's skipped
//! unless `CONCIERGE_LIVE_CODEX=1`, and checking and CI never run it.
//! `CONCIERGE_LIVE_CODEX_MODEL` picks the model, `gpt-6-luna` by default,
//! at the lowest thinking level. The Sandboxed test also needs
//! `concierge-sandbox-init` built beside the test binary:
//!
//! ```text
//! cargo build -p ensemblr-sandbox --bin concierge-sandbox-init
//! CONCIERGE_LIVE_CODEX=1 cargo nextest run -p concierge-daemon --test it -E 'test(/^live_codex::/)' --no-capture
//! ```
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when codex misbehaves"
)]

use std::env;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_client::{Author, Client, EntryKind, TaskEvent, TaskStatus, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode, Harness, TaskId, ThinkingLevel};
use concierge_daemon::{Config, Daemon};
use concierge_store::Store;
use ensemblr_codex::Codex;
use ensemblr_sandbox::{Sandbox, candidates};
use tempfile::TempDir;
use tokio::time::timeout;

/// How long one turn may take before the test gives up on it.
const TURN_TIMEOUT: Duration = Duration::from_secs(300);

fn enabled() -> bool {
    env::var("CONCIERGE_LIVE_CODEX").is_ok_and(|value| value == "1")
}

fn model() -> String {
    env::var("CONCIERGE_LIVE_CODEX_MODEL").unwrap_or_else(|_| "gpt-6-luna".to_owned())
}

/// A daemon in `directory` that runs Codex Tasks on `codex`, in `sandbox`
/// below Full access.
struct Live {
    directory: TempDir,
    codex: Codex,
    sandbox: Option<Sandbox>,
    daemon: Option<Daemon>,
}

impl Live {
    fn start(codex: Codex, sandbox: Option<Sandbox>) -> Self {
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(directory.path().join("data")).unwrap();
        let mut live = Self {
            directory,
            codex,
            sandbox,
            daemon: None,
        };
        live.restart();
        live
    }

    fn socket(&self) -> PathBuf {
        self.directory.path().join("run").join("daemon.sock")
    }

    fn data(&self) -> PathBuf {
        self.directory.path().join("data")
    }

    fn restart(&mut self) {
        let home = PathBuf::from(env::var_os("HOME").expect("a home directory"));
        let config =
            Config::new(self.socket(), self.data(), home, None).with_codex(self.codex.clone());
        let config = match self.sandbox.clone() {
            Some(sandbox) => config.with_sandbox(Ok(sandbox)),
            None => config,
        };
        self.daemon = Some(Daemon::start(config).unwrap());
    }

    async fn stop(&mut self) {
        let daemon = self.daemon.take().expect("a running daemon");
        timeout(Duration::from_secs(30), daemon.shutdown())
            .await
            .expect("the daemon to stop in time");
    }

    async fn client(&self) -> Client {
        Client::connect(self.socket(), "concierge-daemon live tests")
            .await
            .unwrap()
    }
}

/// The real `codex`, or `None` with the reason printed when the test
/// should skip.
async fn codex() -> Option<Codex> {
    if !enabled() {
        eprintln!("skipping: CONCIERGE_LIVE_CODEX isn't 1");
        return None;
    }
    match Codex::locate().await {
        Ok(codex) => Some(codex),
        Err(error) => {
            eprintln!("skipping: no codex: {error}");
            None
        }
    }
}

/// A Codex Task at `level` on the cheapest settings.
async fn codex_task(client: &Client, level: AccessLevel) -> TaskId {
    let task = client
        .create_task_on(
            Some(Harness::Codex),
            Some(level),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap();
    assert!(!task.harness_missing, "the daemon didn't take codex");
    client.set_model(task.id, Some(model())).await.unwrap();
    client
        .set_thinking_level(task.id, Some(ThinkingLevel::Low))
        .await
        .unwrap();
    task.id
}

/// Sends `text` and returns how the turn it starts ends. A permission
/// request fails the test: a reply-only turn needs none.
async fn turn(client: &Client, task: TaskId, text: &str) -> TurnOutcome {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    loop {
        let event = timeout(TURN_TIMEOUT, subscription.next())
            .await
            .expect("the turn to end in time")
            .expect("a working subscription");
        match event {
            TaskEvent::Update(Update::TurnFinished { outcome }) => return outcome,
            TaskEvent::Update(Update::Status {
                status: TaskStatus::Failed { message },
            }) => panic!("the Task failed: {message}"),
            TaskEvent::Update(Update::PermissionRequested { prompt }) => {
                panic!("codex asked for a permission: {prompt:?}")
            }
            _ => {}
        }
    }
}

/// What Codex said in `task`, newest first, trimmed and in lower case.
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

/// The session the store holds for `task`, read once the daemon stopped.
fn stored_session(data: &Path, task: TaskId) -> String {
    let store = Store::open(data.join("concierge.db")).unwrap();
    let summary = store.reader().unwrap().task(task).unwrap().unwrap();
    summary.task.session().to_string()
}

/// Whether Codex keeps a rollout for `thread`, which it resumes it from.
fn has_rollout(codex: &Codex, thread: &str) -> bool {
    let home = codex.home_directory().map_or_else(
        || PathBuf::from(env::var_os("HOME").unwrap()).join(".codex"),
        PathBuf::from,
    );
    let mut stack = vec![home.join("sessions")];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.to_string_lossy().contains(thread) {
                return true;
            }
        }
    }
    false
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_task_at_full_access_answers_and_resumes_its_thread_after_a_restart() {
    let Some(codex) = codex().await else {
        return;
    };
    let mut live = Live::start(codex.clone(), None);
    let client = live.client().await;
    let task = codex_task(&client, AccessLevel::FullAccess).await;

    let first = turn(&client, task, "Reply with the single word: hi").await;
    live.stop().await;
    let thread = stored_session(&live.data(), task);
    live.restart();
    let client = live.client().await;
    let second = turn(&client, task, "Reply with the single word: again").await;
    let said = replies(&client, task).await;
    live.stop().await;

    assert_eq!(first, TurnOutcome::Completed);
    assert_eq!(second, TurnOutcome::Completed);
    // The page lists the newest first.
    assert_eq!(said, ["again", "hi"]);
    // The session the log recorded is Codex's thread, and the second turn
    // went on in it rather than in a new one.
    assert!(has_rollout(&codex, &thread), "no rollout for {thread}");
    assert_eq!(stored_session(&live.data(), task), thread);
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

#[tokio::test(flavor = "multi_thread")]
async fn a_sandboxed_codex_task_answers() {
    let Some(codex) = codex().await else {
        return;
    };
    let Some(sandbox) = sandbox().await else {
        return;
    };
    let mut live = Live::start(codex, Some(sandbox));
    let client = live.client().await;
    let task = codex_task(&client, AccessLevel::Sandboxed).await;

    let outcome = turn(&client, task, "Reply with the single word: hi").await;
    let said = replies(&client, task).await;
    live.stop().await;

    assert_eq!(outcome, TurnOutcome::Completed);
    assert!(
        said.first().is_some_and(|reply| reply.contains("hi")),
        "{said:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_thread_started_at_full_access_goes_on_in_the_sandbox() {
    let Some(codex) = codex().await else {
        return;
    };
    let Some(sandbox) = sandbox().await else {
        return;
    };
    let mut live = Live::start(codex.clone(), Some(sandbox));
    let client = live.client().await;
    let task = codex_task(&client, AccessLevel::FullAccess).await;

    let first = turn(&client, task, "Reply with the single word: hi").await;
    // Sandboxed, Codex keeps the Task's databases in a directory of its
    // own, which has never heard of the thread: it has to find the rollout.
    client
        .set_access_level(task, AccessLevel::Sandboxed)
        .await
        .unwrap();
    let second = turn(&client, task, "Reply with the single word: again").await;
    let said = replies(&client, task).await;
    live.stop().await;
    let thread = stored_session(&live.data(), task);

    assert_eq!(first, TurnOutcome::Completed);
    // A Codex Task never falls back to a new thread, so a completed turn
    // is one that resumed it.
    assert_eq!(second, TurnOutcome::Completed, "{said:?}");
    assert!(
        said.first().is_some_and(|reply| reply.contains("again")),
        "{said:?}"
    );
    assert!(has_rollout(&codex, &thread), "no rollout for {thread}");
}
