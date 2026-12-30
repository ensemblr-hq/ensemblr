//! A probe of Codex with its own memory switched off, as Shared memory needs
//! it.

use std::path::PathBuf;
use std::time::SystemTime;

use ensemblr_base::ThinkingLevel;
use ensemblr_codex::{Codex, CodexBackend, CodexSession};
use ensemblr_harness::{Backend, Event, PermissionDecision, Session, SessionStart, SpawnSettings};
use tokio::time::timeout;

use super::{TURN_TIMEOUT, enabled, model};

/// Runs one turn of `message`, refusing every permission request.
async fn answer(session: &mut CodexSession, message: &str) {
    session.send_user_message(message).await.unwrap();
    loop {
        let event = timeout(TURN_TIMEOUT, session.next_event())
            .await
            .expect("codex answers in time")
            .expect("codex is still running");
        match event {
            Event::PermissionRequest(request) => {
                let refused = PermissionDecision::deny("Don't run anything.");
                session
                    .answer_permission(&request.id, refused)
                    .await
                    .unwrap();
            }
            Event::Result(result) => {
                assert!(!result.is_error, "{result:?}");
                return;
            }
            _ => {}
        }
    }
}

/// Each file of Codex's own memory, with its size and modification time. The
/// database's `-shm` and `-wal` files are left out: any Codex touches them.
fn native_memory() -> Vec<(PathBuf, u64, SystemTime)> {
    let home = std::env::var_os("CODEX_HOME").map_or_else(
        || PathBuf::from(std::env::var_os("HOME").expect("HOME is set")).join(".codex"),
        PathBuf::from,
    );
    let mut paths: Vec<PathBuf> = std::fs::read_dir(home.join("memories"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .chain([home.join("memories_1.sqlite")])
        .collect();
    paths.sort();
    paths
        .into_iter()
        .filter_map(|path| {
            let meta = std::fs::metadata(&path).ok()?;
            Some((path, meta.len(), meta.modified().ok()?))
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn native_memory_off_leaves_codex_memory_files_alone_new_and_resumed() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CODEX=1 to run against the installed codex");
        return;
    }
    let backend = CodexBackend::new(Codex::locate().await.expect("codex is installed"));
    let work = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let before = native_memory();
    let settings = SpawnSettings {
        model: Some(model()),
        effort: Some(ThinkingLevel::Low),
        state_directory: Some(state.path().to_owned()),
        native_memory: false,
        ..SpawnSettings::new(work.path())
    };

    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    let first = "Remember that the fictional mascot is an otter. Reply with exactly: ready";
    answer(&mut session, first).await;
    let id = session.session_id();
    session.stop().await.unwrap();

    let mut session = backend
        .start(&settings, SessionStart::Resume(id))
        .await
        .unwrap();
    answer(&mut session, "Reply with exactly: ready").await;
    session.stop().await.unwrap();
    assert_eq!(native_memory(), before);
}
