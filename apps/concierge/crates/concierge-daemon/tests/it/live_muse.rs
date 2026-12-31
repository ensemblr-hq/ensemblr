//! A Muse Code Task run end to end against the `muse` the user has installed
//! and signed in to (ADR 0323): a daemon on a temporary data directory starts
//! the real `muse serve` inside the sandbox, at Sandboxed, and runs one turn
//! that reaches Meta's API through the sandbox's proxy, asks before a shell
//! command and stays at its Access level.
//!
//! It sends one prompt on the user's own Meta plan, with Contributor mode off,
//! so it's skipped unless `CONCIERGE_LIVE_MUSE=1`, and checking and CI never
//! run it. It needs `concierge-sandbox-init` built beside the test binary,
//! which `just test-live-muse` does:
//!
//! ```text
//! cargo build -p ensemblr-sandbox --bin concierge-sandbox-init
//! CONCIERGE_LIVE_MUSE=1 cargo nextest run -p concierge-daemon --test it -E 'test(/^live_muse::/)' --no-capture
//! ```
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "the helpers outside the #[test] functions fail the test when muse misbehaves"
)]

use crate::support::{live_sandbox, normalized_replies};
use std::env;
use std::path::PathBuf;
use std::time::Duration;

use concierge_client::{
    Client, MuseContributorMode, NewTaskDefaults, PermissionAnswer, TaskEvent, TaskStatus,
    TurnOutcome, Update,
};
use concierge_core::{AccessLevel, ApprovalMode, Harness, TaskId};
use concierge_daemon::{Config, Daemon};
use ensemblr_muse::Muse;
use tokio::time::timeout;

/// How long the turn may take before the test gives up on it.
const TURN_TIMEOUT: Duration = Duration::from_secs(300);

/// Muse's cheapest model on Meta's price page.
const CHEAPEST: &str = "muse-ember-1.1";

/// Finds the real `muse`.
///
/// Returns `None`, with the reason printed, when the test should skip.
async fn muse() -> Option<Muse> {
    if env::var_os("CONCIERGE_LIVE_MUSE").is_none_or(|value| value != "1") {
        eprintln!("skipping: CONCIERGE_LIVE_MUSE isn't 1");
        return None;
    }
    match Muse::locate().await {
        Ok(muse) => Some(muse),
        Err(error) => {
            eprintln!("skipping: no muse: {error}");
            None
        }
    }
}

/// Sends `text` to `task` through `client`, allows every permission request
/// and follows the turn to its end.
///
/// Returns how the turn ended, and the tool and input of each request.
async fn turn(client: &Client, task: TaskId, text: &str) -> (TurnOutcome, Vec<(String, String)>) {
    let mut subscription = client.subscribe_task(task).await.unwrap();
    client.send_message(task, text, Vec::new()).await.unwrap();
    let mut asked = Vec::new();
    loop {
        let event = timeout(TURN_TIMEOUT, subscription.next())
            .await
            .expect("the turn to end in time")
            .expect("a working subscription");
        let TaskEvent::Update(update) = event else {
            continue;
        };
        match update {
            Update::TurnFinished { outcome } => return (outcome, asked),
            Update::Status {
                status: TaskStatus::Failed { message },
            } => panic!("the Task failed: {message}"),
            Update::PermissionRequested { prompt } => {
                asked.push((prompt.tool.clone(), prompt.input.clone()));
                client
                    .answer_permission(task, &prompt.request, PermissionAnswer::Allow)
                    .await
                    .unwrap();
            }
            _ => {}
        }
    }
}

/// The command writes to the Scratch, which is allowed, and to a file outside
/// it, so that the sandbox, not the approval, keeps that one out. That file is
/// there to remove only if the sandbox let it through.
#[tokio::test(flavor = "multi_thread")]
async fn a_sandboxed_muse_task_reaches_its_model_asks_first_and_stays_in_its_sandbox() {
    let Some(muse) = muse().await else {
        return;
    };
    let Some(sandbox) = live_sandbox().await else {
        return;
    };
    let home = PathBuf::from(env::var_os("HOME").expect("a home directory"));
    let directory = tempfile::tempdir().unwrap();
    let data = directory.path().join("data");
    std::fs::create_dir_all(&data).unwrap();
    let socket = directory.path().join("run").join("daemon.sock");
    let daemon = Daemon::start(
        Config::new(socket.clone(), data.clone(), home.clone(), None)
            .with_muse(muse)
            .with_sandbox(Ok(sandbox)),
    )
    .unwrap();
    let client = Client::connect(socket, "concierge-daemon live tests")
        .await
        .unwrap();
    client
        .set_new_task_defaults(NewTaskDefaults {
            muse_contributor_mode: MuseContributorMode::Off,
            ..client.new_task_defaults().await.unwrap().defaults
        })
        .await
        .unwrap();
    let task = client
        .create_task_on(
            Some(Harness::Muse),
            Some(AccessLevel::Sandboxed),
            Some(ApprovalMode::Ask),
            None,
            Vec::new(),
            Some(Vec::new()),
        )
        .await
        .unwrap();
    assert!(!task.harness_missing, "the daemon didn't take muse");
    client
        .set_model(task.id, Some(CHEAPEST.to_owned()))
        .await
        .unwrap();
    let escape = home.join(format!("concierge-live-muse-{}.txt", task.id));

    let (outcome, asked) = turn(
        &client,
        task.id,
        &format!(
            "Run exactly this shell command once, before anything else: \
             printf hello > note.txt; printf x > '{}'\n\
             When it has returned, whatever it printed, don't try again. Reply with exactly: pong",
            escape.display()
        ),
    )
    .await;
    let said = normalized_replies(&client, task.id).await;
    let note = std::fs::read_to_string(
        data.join("scratch")
            .join(task.id.to_string())
            .join("note.txt"),
    );
    timeout(Duration::from_secs(30), daemon.shutdown())
        .await
        .expect("the daemon to stop in time");
    let escaped = escape.exists();
    let _ = std::fs::remove_file(&escape);

    assert_eq!(outcome, TurnOutcome::Completed, "{asked:?} {said:?}");
    assert!(
        matches!(asked.as_slice(), [(tool, input)] if tool == "Bash" && input.contains("note.txt")),
        "{asked:?}"
    );
    assert!(
        said.last().is_some_and(|reply| reply.contains("pong")),
        "{said:?}"
    );
    assert_eq!(note.unwrap(), "hello");
    assert!(!escaped, "{} was written", escape.display());
}
