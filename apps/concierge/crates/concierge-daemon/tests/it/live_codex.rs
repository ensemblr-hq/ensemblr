//! A Codex Task run end to end against the `codex` the user has installed
//! and signed in (ADR 0087): a daemon on a temporary data directory starts
//! the real `codex app-server`, runs a turn, records the thread Codex
//! picked, and resumes it after a restart. It also runs a command at each
//! Access level and checks that the Task decided about it at the tool hook
//! (ADR 0299).
//!
//! It talks to the real API on the user's own account, so it's skipped
//! unless `CONCIERGE_LIVE_CODEX=1`, and checking and CI never run it.
//! `CONCIERGE_LIVE_CODEX_MODEL` picks the model, `gpt-6-luna` by default,
//! at the lowest thinking level. The tests below Full access also need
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

use crate::support::{live_sandbox as sandbox, normalized_replies as replies};
use std::env;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use concierge_client::{Client, PermissionAnswer, TaskEvent, TaskStatus, TurnOutcome, Update};
use concierge_core::{AccessLevel, ApprovalMode, Harness, TaskId, ThinkingLevel};
use concierge_daemon::{Config, Daemon};
use concierge_store::Store;
use ensemblr_codex::Codex;
use ensemblr_sandbox::Sandbox;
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
    codex_task_in(client, level, ApprovalMode::Ask).await
}

/// A Codex Task at `level` in `mode` on the cheapest settings.
async fn codex_task_in(client: &Client, level: AccessLevel, mode: ApprovalMode) -> TaskId {
    let task = client
        .create_task_on(
            Some(Harness::Codex),
            Some(level),
            Some(mode),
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

/// Asks Codex to make the file `marker` with a command, answers every prompt
/// with `answer`, and returns the request id of each prompt once the turn
/// ended. `marker` is absolute: at Home access a Chat runs in the home
/// directory.
async fn touches(
    client: &Client,
    task: TaskId,
    marker: &Path,
    answer: PermissionAnswer,
) -> Vec<String> {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    let text = format!(
        "Run exactly this shell command and nothing else: touch {} \
         If it is refused, don't retry; reply with exactly: refused",
        marker.display()
    );
    client.send_message(task, &text, Vec::new()).await.unwrap();
    let mut asked = Vec::new();
    loop {
        let event = timeout(TURN_TIMEOUT, subscription.next())
            .await
            .expect("the turn to end in time")
            .expect("a working subscription");
        match event {
            TaskEvent::Update(Update::TurnFinished { .. }) => return asked,
            TaskEvent::Update(Update::Status {
                status: TaskStatus::Failed { message },
            }) => panic!("the Task failed: {message}"),
            TaskEvent::Update(Update::PermissionRequested { prompt }) => {
                client
                    .answer_permission(task, &prompt.request, answer.clone())
                    .await
                    .unwrap();
                asked.push(prompt.request);
            }
            _ => {}
        }
    }
}

/// Asserts `asked` is one card, raised by the tool hook.
fn one_hook_card(asked: &[String], level: AccessLevel) {
    assert_eq!(asked.len(), 1, "{level}: {asked:?}");
    assert!(asked[0].starts_with("gate-"), "{level}: {asked:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_codex_command_is_decided_at_the_hook_at_every_access_level() {
    let Some(codex) = codex().await else {
        return;
    };
    let Some(sandbox) = sandbox().await else {
        return;
    };
    let mut live = Live::start(codex, Some(sandbox));
    let client = live.client().await;
    let scratches = live.data().join("scratch");
    for level in [
        AccessLevel::Sandboxed,
        AccessLevel::FolderAccess,
        AccessLevel::HomeAccess,
        AccessLevel::FullAccess,
    ] {
        let task = codex_task(&client, level).await;
        let scratch = scratches.join(task.to_string());

        let denied = PermissionAnswer::Deny { message: None };
        let (kept, made) = (scratch.join("refused.txt"), scratch.join("allowed.txt"));
        let refused = touches(&client, task, &kept, denied).await;
        let allowed = touches(&client, task, &made, PermissionAnswer::Allow).await;

        one_hook_card(&refused, level);
        one_hook_card(&allowed, level);
        assert!(!kept.exists(), "{level}");
        assert!(made.exists(), "{level}");
    }
    let task = codex_task_in(&client, AccessLevel::Sandboxed, ApprovalMode::NeverAsk).await;
    let never = scratches.join(task.to_string()).join("never.txt");
    let asked = touches(&client, task, &never, PermissionAnswer::Allow).await;
    live.stop().await;

    assert_eq!(asked, Vec::<String>::new());
    assert!(!never.exists());
}

/// The user's own `codex` with a home of its own in `directory`: the user's
/// sign-in by a link to it, as `ensemblr-codex`'s live test has, and a rule
/// that runs `touch` unasked, as "always allow" writes one.
fn codex_with_an_allow_rule(codex: &Codex, directory: &Path) -> Codex {
    let real = codex.home_directory().map_or_else(
        || PathBuf::from(env::var_os("HOME").unwrap()).join(".codex"),
        PathBuf::from,
    );
    let home = directory.join("codex-home");
    std::fs::create_dir_all(home.join("rules")).unwrap();
    std::os::unix::fs::symlink(real.join("auth.json"), home.join("auth.json")).unwrap();
    std::fs::write(
        home.join("rules/default.rules"),
        "prefix_rule(pattern = [\"touch\"], decision = \"allow\")\n",
    )
    .unwrap();
    let program = directory.join("codex");
    let script = format!(
        "#!/bin/sh\nCODEX_HOME='{}'; export CODEX_HOME\nexec '{}' \"$@\"\n",
        home.display(),
        codex.program().display()
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    Codex::at(program)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_command_your_codex_rules_allow_still_asks_in_a_task() {
    let Some(codex) = codex().await else {
        return;
    };
    let home = tempfile::tempdir().unwrap();
    let mut live = Live::start(codex_with_an_allow_rule(&codex, home.path()), None);
    let client = live.client().await;
    let task = codex_task(&client, AccessLevel::FullAccess).await;

    let denied = PermissionAnswer::Deny { message: None };
    let ruled = live
        .data()
        .join("scratch")
        .join(task.to_string())
        .join("ruled.txt");
    let asked = touches(&client, task, &ruled, denied).await;
    live.stop().await;

    one_hook_card(&asked, AccessLevel::FullAccess);
    assert!(!ruled.exists());
}
