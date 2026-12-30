//! A probe of Claude Code with its own memory switched off, as Shared memory
//! needs it.

use std::path::{Path, PathBuf};

use ensemblr_claude::{Cli, CliBackend, CliSession};
use ensemblr_harness::{Backend, Event, PermissionDecision, Session, SessionStart, SpawnSettings};

use super::{enabled, model, next};

/// Runs one turn of `message`, refusing every permission request.
///
/// Panics if the session reports a memory folder.
async fn answer(session: &mut CliSession, message: &str) {
    session.send_user_message(message).await.unwrap();
    loop {
        match next(session).await {
            Event::Init(init) => {
                assert_eq!(init.extra.get("memory_paths"), None);
            }
            Event::PermissionRequest(request) => {
                let refused = PermissionDecision::deny("Don't write anything.");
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

/// The folder Claude Code keeps the transcripts and memory of `directory` in.
fn project_folder(directory: &Path) -> PathBuf {
    let config = std::env::var_os("CLAUDE_CONFIG_DIR").map_or_else(
        || PathBuf::from(std::env::var_os("HOME").expect("HOME is set")).join(".claude"),
        PathBuf::from,
    );
    let key: String = directory
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    config.join("projects").join(key)
}

#[tokio::test(flavor = "multi_thread")]
async fn native_memory_off_keeps_no_folder_on_a_new_or_a_resumed_session() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CLAUDE=1 to run against the installed claude");
        return;
    }
    let backend = CliBackend::new(Cli::locate().await.expect("claude is installed"));
    let work = tempfile::tempdir().unwrap();
    let directory = work.path().canonicalize().unwrap();
    let start = SessionStart::new_session();
    let steps = [
        (
            start,
            "Remember that the staging host is heron-seven.example. Reply with exactly: ready",
        ),
        (
            SessionStart::Resume(start.session_id()),
            "Reply with exactly: ready",
        ),
    ];
    for (start, message) in steps {
        let settings = SpawnSettings {
            model: Some(model()),
            native_memory: false,
            ..SpawnSettings::new(&directory)
        };
        let mut session = backend.start(&settings, start).await.unwrap();
        answer(&mut session, message).await;
        session.stop().await.unwrap();
    }
    let project = project_folder(&directory);
    assert!(project.is_dir(), "no transcript in {}", project.display());
    assert!(!project.join("memory").exists());
    std::fs::remove_dir_all(project).unwrap();
}
