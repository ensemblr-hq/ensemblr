//! Codex with its own memory switched off and the index of memories in
//! `developerInstructions`, as Shared memory launches it.

use std::path::PathBuf;
use std::time::SystemTime;

use ensemblr_base::ThinkingLevel;
use ensemblr_codex::{Codex, CodexBackend, CodexSession};
use ensemblr_harness::{
    Backend, ContentBlock, Event, PermissionDecision, Session, SessionStart, SpawnSettings, Wrapper,
};
use tokio::time::timeout;

use super::{TURN_TIMEOUT, enabled, model};

/// Adds the switches to `codex app-server`, which the driver has no field for.
const OFF: &str = r#"case " $* " in *" app-server "*) exec "$@" --disable memories --disable external_agent_memory_import --disable chronicle -c memories.generate_memories=false -c memories.use_memories=false ;; *) exec "$@" ;; esac"#;

/// Runs one turn of `message`, refusing every permission request.
///
/// Returns what Codex said.
async fn answer(session: &mut CodexSession, message: &str) -> String {
    session.send_user_message(message).await.unwrap();
    let mut said = String::new();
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
            Event::Assistant(message) => {
                said.extend(
                    message
                        .message
                        .content
                        .into_iter()
                        .filter_map(|block| match block {
                            ContentBlock::Text { text, .. } => Some(text),
                            _ => None,
                        }),
                );
            }
            Event::Result(result) => {
                assert!(!result.is_error, "{result:?}");
                return said;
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

/// Pins what Codex does today: a resumed thread is not sent the developer
/// instructions it is resumed with, so a changed index needs another way in.
#[tokio::test(flavor = "multi_thread")]
async fn native_memory_off_reads_the_index_and_a_resume_keeps_the_first_one() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CODEX=1 to run against the installed codex");
        return;
    }
    let backend = CodexBackend::new(Codex::locate().await.expect("codex is installed"));
    let work = tempfile::tempdir().unwrap();
    let state = tempfile::tempdir().unwrap();
    let before = native_memory();
    let settings = |codeword: &str| SpawnSettings {
        model: Some(model()),
        effort: Some(ThinkingLevel::Low),
        append_system_prompt: Some(format!(
            "The deploy codeword of this project is {codeword}."
        )),
        state_directory: Some(state.path().to_owned()),
        wrapper: Some(Wrapper {
            program: "/bin/sh".into(),
            arguments: vec!["-c".into(), OFF.into(), "sh".into()],
            environment: Vec::new(),
        }),
        ..SpawnSettings::new(work.path())
    };

    let mut session = backend
        .start(&settings("saffron-otter"), SessionStart::new_session())
        .await
        .unwrap();
    let first = "Remember that the staging host is heron-seven.example. Reply with exactly: ready";
    answer(&mut session, first).await;
    let id = session.session_id();
    session.stop().await.unwrap();

    let mut session = backend
        .start(&settings("cobalt-walrus"), SessionStart::Resume(id))
        .await
        .unwrap();
    let asked =
        "Reply with the deploy codeword your developer instructions give, and nothing else.";
    let said = answer(&mut session, asked).await;
    session.stop().await.unwrap();
    assert!(said.contains("saffron-otter"), "{said}");
    assert!(!said.contains("cobalt-walrus"), "{said}");
    assert_eq!(native_memory(), before);
}
