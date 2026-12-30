//! Claude Code with its own memory switched off and the index of memories
//! passed as a file, as Shared memory launches it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use ensemblr_claude::{Cli, CliBackend, CliSession};
use ensemblr_harness::{
    Backend, ContentBlock, Event, PermissionDecision, Session, SessionStart, SpawnSettings, Wrapper,
};

use super::{enabled, model, next};

/// The `--settings` that turn auto memory off.
const OFF: &str = r#"{"autoMemoryEnabled":false,"env":{"CLAUDE_CODE_DISABLE_AUTO_MEMORY":"1"}}"#;

/// Adds the flags the driver has no field for. `$0` is the index file.
///
/// Claude Code records a conversation's system prompt on its first request and
/// sends that record again on resume, so without `--system-prompt-snapshot off`
/// a resumed session reads the index it started with.
const WITH_INDEX: &str =
    r#"exec "$@" --append-system-prompt-file "$0" --system-prompt-snapshot off"#;

/// Runs one turn of `message`, refusing every permission request.
///
/// Returns what Claude said. Panics if the session reports a memory folder.
async fn answer(session: &mut CliSession, message: &str) -> String {
    session.send_user_message(message).await.unwrap();
    let mut said = String::new();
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
async fn native_memory_off_keeps_no_folder_and_a_resume_reads_the_new_index_file() {
    if !enabled() {
        eprintln!("skipped: set CONCIERGE_LIVE_CLAUDE=1 to run against the installed claude");
        return;
    }
    let backend = CliBackend::new(Cli::locate().await.expect("claude is installed"));
    let work = tempfile::tempdir().unwrap();
    let directory = work.path().canonicalize().unwrap();
    let indexes = tempfile::tempdir().unwrap();
    let start = SessionStart::new_session();
    let steps = [
        (
            start,
            "saffron-otter",
            "Remember that the staging host is heron-seven.example. Reply with exactly: ready",
        ),
        (
            SessionStart::Resume(start.session_id()),
            "cobalt-walrus",
            "Reply with the deploy codeword your system instructions give, and nothing else.",
        ),
    ];
    let mut said = String::new();
    for (start, codeword, message) in steps {
        let index = indexes.path().join(format!("{codeword}.md"));
        let line = format!("The deploy codeword of this project is {codeword}.\n");
        std::fs::write(&index, line).unwrap();
        let settings = SpawnSettings {
            model: Some(model()),
            settings: Some(OFF.to_owned()),
            environment: vec![(
                OsString::from("CLAUDE_CODE_DISABLE_AUTO_MEMORY"),
                Some(OsString::from("1")),
            )],
            wrapper: Some(Wrapper {
                program: "/bin/sh".into(),
                arguments: vec!["-c".into(), WITH_INDEX.into(), index.into()],
                environment: Vec::new(),
            }),
            ..SpawnSettings::new(&directory)
        };
        let mut session = backend.start(&settings, start).await.unwrap();
        said = answer(&mut session, message).await;
        session.stop().await.unwrap();
    }
    assert!(said.contains("cobalt-walrus"), "{said}");
    let project = project_folder(&directory);
    assert!(project.is_dir(), "no transcript in {}", project.display());
    assert!(!project.join("memory").exists());
    std::fs::remove_dir_all(project).unwrap();
}
