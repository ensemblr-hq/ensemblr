//! A daemon asked to stop exits soon after, however slow its store is
//! (TSC-317). The soak's daemon outlived the bench's 20 s wait: a disk
//! under someone else's load held up its last timeline writes, and the
//! shutdown waited for every one of them. Here another process holds the
//! store's write lock while 40 Sessions run, so each write waits out its
//! busy timeout, as one the disk holds up would.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use std::process::Stdio;
use std::time::Duration;

use ensemblr_client::{Client, NewWorkspace, SourceRequest};
use support::Fixture;
use tokio::process::{Child, Command};
use tokio::time::{Instant, sleep, timeout};

/// How long the daemon may take to exit once asked. Held up, its stop waits
/// out two busy timeouts of the store, one after the other: the write the
/// timeline writer has in flight (up to 5 s), then the stop's own flush
/// (5 s). That is 10 s by design, so a budget of 10 s left no room for a
/// loaded machine. 15 s is still under the bench's 20 s wait, and far under
/// what a row-by-row retry cost (a busy timeout for each of 25 or more rows).
const EXIT: Duration = Duration::from_secs(15);

/// How long it may take to start and answer.
const PATIENCE: Duration = Duration::from_secs(30);

const WORKSPACES: usize = 4;
const SESSIONS_PER_WORKSPACE: usize = 10;
/// Messages each Session gets after its first, each one more turn.
const MORE_TURNS: usize = 5;
const SCRIPTS: [&str; 3] = ["mix-a", "mix-b", "mix-c"];

/// The daemon binary on the fixture's places, with the fake at rate 50 and
/// nothing of this process's environment but `HOME`.
fn spawn(fixture: &Fixture) -> Child {
    let config = fixture.config();
    let mut command = Command::new(env!("CARGO_BIN_EXE_ensemblr-daemon"));
    command
        .env_clear()
        .env("PATH", &config.path)
        .envs(config.git_env)
        .env(
            "ENSEMBLR_NEXT_DIRS",
            fixture.places.data_dir.parent().unwrap(),
        )
        .env("ENSEMBLR_NEXT_FAKE_HARNESS", "1")
        .env(
            "ENSEMBLR_NEXT_FAKE_SCRIPTS",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../bench/scripts"),
        )
        .env("ENSEMBLR_NEXT_FAKE_RATE", "50")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(home) = std::env::var_os("HOME") {
        command.env("HOME", home);
    }
    command.spawn().unwrap()
}

/// A client, once the daemon answers.
async fn connect(fixture: &Fixture) -> Client {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Ok(client) = Client::connect(&fixture.places.socket, "stop test").await
            && client.status().await.is_ok()
        {
            return client;
        }
        assert!(Instant::now() < deadline, "the daemon didn't answer");
        sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_daemon_whose_store_is_held_up_exits_soon_after_it_is_asked_to_stop() {
    let fixture = Fixture::new();
    let mut daemon = spawn(&fixture);
    let client = timeout(PATIENCE, connect(&fixture)).await.unwrap();
    let project = client.add_project(&fixture.root).await.unwrap();
    let mut sessions = Vec::new();
    for _ in 0..WORKSPACES {
        let workspace = client
            .create_workspace(NewWorkspace {
                id: None,
                project: project.id,
                source: SourceRequest::DefaultBranch,
                base: None,
                name: None,
                prompt: None,
            })
            .await
            .unwrap()
            .summary
            .id;
        for script in SCRIPTS.iter().cycle().take(SESSIONS_PER_WORKSPACE) {
            let started = client
                .start_session(workspace, format!("fake/{script}"), "go")
                .await
                .unwrap();
            sessions.push(started.id);
        }
    }
    // Every request is answered before the store is held up, so none is in
    // flight when the daemon is asked to stop.
    for session in &sessions {
        for _ in 0..MORE_TURNS {
            client.send_message(*session, "continue").await.unwrap();
        }
    }
    let store = rusqlite::Connection::open(fixture.places.database()).unwrap();
    store.execute_batch("BEGIN IMMEDIATE").unwrap();
    // The Sessions' entries back up behind it.
    sleep(Duration::from_secs(1)).await;

    let asked = Instant::now();
    timeout(EXIT, client.stop()).await.unwrap().unwrap();
    let exited = timeout(EXIT.saturating_sub(asked.elapsed()), daemon.wait()).await;

    assert!(
        exited.is_ok(),
        "the daemon was still running {EXIT:?} after it was asked to stop"
    );
    drop(store);
}
