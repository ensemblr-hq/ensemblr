use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ensemblr_base::{SessionId, ThinkingLevel};
use ensemblr_harness::{SessionError, StartError, default_model};

use super::ending::exited_with;
use super::launch::state_arguments;
use super::{CodexBackend, Step, thread_not_found, thread_refused};
use crate::codex::Codex;

fn id() -> SessionId {
    "01a15d9d-9385-7c73-9d4b-e17628db38e0".parse().unwrap()
}

#[test]
fn only_codexs_no_such_thread_is_a_missing_session() {
    let missing = format!("no rollout found for thread id {}", id());
    let Step::Exited(why) = thread_refused(true, SessionError::Refused(missing.clone())) else {
        panic!("a missing thread isn't a failed start")
    };
    assert!(thread_not_found(&exited_with(
        Some(0),
        "a log line".to_owned(),
        why
    )));

    let other = thread_refused(
        true,
        SessionError::Refused("invalid config: mcp_servers".to_owned()),
    );
    let Step::Failed(error) = other else {
        panic!("any other refusal fails the start")
    };
    assert!(matches!(
        error,
        StartError::Handshake(SessionError::Refused(_))
    ));
    assert!(!thread_not_found(&error));
    // A new thread is never a missing one, nor a process that died.
    assert!(matches!(
        thread_refused(false, SessionError::Refused(missing)),
        Step::Failed(_)
    ));
    assert!(!thread_not_found(&exited_with(
        Some(1),
        "panicked".to_owned(),
        None
    )));
}

#[test]
fn the_state_directory_holds_codexs_databases_and_logs_as_toml_strings() {
    let arguments = state_arguments(Path::new("/tmp/state \"dir\"")).unwrap();

    assert_eq!(
        arguments,
        [
            "-c",
            r#"sqlite_home="/tmp/state \"dir\"""#,
            "-c",
            r#"log_dir="/tmp/state \"dir\"/log""#,
        ]
    );
}

/// Lists skills after registering every root once, without starting a thread.
#[tokio::test]
async fn the_probe_lists_codexs_models_defaults_and_skills_without_starting_a_thread() {
    let directory = tempfile::tempdir().unwrap();
    let program = directory.path().join("codex");
    let script = r#"#!/bin/sh
echo "$*" >>"$(dirname "$0")/args"
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$(dirname "$0")/stdin"
	id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9][0-9]*\),"method":.*/\1/p')
	[ -n "$id" ] || continue
	method=$(printf '%s' "$line" | sed -n 's/^{"id":[0-9]*,"method":"\([^"]*\)".*/\1/p')
	case "$method" in
	account/read) result='{"account":{"type":"chatgpt"}}' ;;
	model/list) result='{"data":[{"id":"gpt-sol","displayName":"Sol","isDefault":true,"defaultReasoningEffort":"high","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"high"}]}]}' ;;
	skills/list) result='{"data":[{"cwd":"/w","errors":[],"skills":[{"name":"review","path":"/w/review/SKILL.md","enabled":true,"scope":"repo","description":"Reviews"}]}]}' ;;
	*) result='{}' ;;
	esac
	printf '{"id":%s,"result":%s}\n' "$id" "$result"
done
"#;
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let backend = CodexBackend::new(Codex::at(program));

    let settings = ensemblr_harness::SpawnSettings {
        skills: vec!["/one".into(), "/two".into()],
        ..ensemblr_harness::SpawnSettings::new(directory.path())
    };
    let offered = backend.offered_with(&settings).await.unwrap();

    assert_eq!(default_model(&offered.models), Some("gpt-sol"));
    let commands: Vec<&str> = offered.commands.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(commands, ["review"]);
    assert_eq!(offered.models[0].default_level(), Some(ThinkingLevel::High));
    let args = fs::read_to_string(directory.path().join("args")).unwrap();
    assert_eq!(args.trim(), "app-server");
    let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
    assert!(stdin.contains("model/list"), "{stdin}");
    let calls: Vec<serde_json::Value> = stdin
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let roots: Vec<_> = calls
        .iter()
        .filter(|call| call["method"] == "skills/extraRoots/set")
        .collect();
    assert_eq!(roots.len(), 1);
    assert_eq!(
        roots[0]["params"]["extraRoots"],
        serde_json::json!(["/one/skills", "/two/skills"])
    );
    assert!(
        calls
            .iter()
            .position(|call| call["method"] == "skills/extraRoots/set")
            .unwrap()
            < calls
                .iter()
                .position(|call| call["method"] == "skills/list")
                .unwrap()
    );
    assert!(!stdin.contains("thread/"), "{stdin}");
}

#[tokio::test]
async fn the_probe_lists_every_page_of_mcp_servers_without_starting_a_thread() {
    let directory = tempfile::tempdir().unwrap();
    let program = directory.path().join("codex");
    let script = r#"#!/bin/sh
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$(dirname "$0")/stdin"
	id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9][0-9]*\),"method":.*/\1/p')
	[ -n "$id" ] || continue
	method=$(printf '%s' "$line" | sed -n 's/^{"id":[0-9]*,"method":"\([^"]*\)".*/\1/p')
	case "$method:$line" in
	account/read:*) result='{"account":{"type":"chatgpt"}}' ;;
	mcpServerStatus/list:*'"cursor":"'*) result='{"data":[{"name":"echo","runtimeStatus":null,"tools":{}}],"nextCursor":null}' ;;
	mcpServerStatus/list:*) result='{"data":[{"name":"codex_apps","runtimeStatus":null,"tools":{"github.get_issue":{"name":"github.get_issue","_meta":{"connector_id":"connector_76","connector_name":"GitHub"}}}}],"nextCursor":"2"}' ;;
	*) result='{}' ;;
	esac
	printf '{"id":%s,"result":%s}\n' "$id" "$result"
done
"#;
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let backend = CodexBackend::new(Codex::at(program));

    let servers = backend.mcp_servers(directory.path()).await.unwrap();

    let names: Vec<&str> = servers.iter().map(|server| server.name.as_str()).collect();
    assert_eq!(names, ["Codex GitHub", "echo"]);
    let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
    assert!(!stdin.contains("thread/"), "{stdin}");
    assert!(!stdin.contains("threadId"), "{stdin}");
}

/// A wait's deadline, which only guards against a hang.
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(60);

/// Pins process arguments with native memory on and off, and refuses unreadable features.
#[tokio::test]
async fn native_memory_launch_disables_only_supported_features() {
    use ensemblr_harness::{Session, SpawnSettings};
    let work = tempfile::tempdir().unwrap();
    let program = work.path().join("codex");
    fs::write(
        &program,
        r#"#!/bin/sh
case "$1" in
--version) echo 'codex-cli 0.180.0';;
features) echo 'memories experimental true'; echo 'other stable true';;
app-server) printf '%s\n' "$@" > arguments.part; mv arguments.part arguments; cat >/dev/null;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let codex = Codex::at(&program);
    for native_memory in [true, false] {
        let settings = SpawnSettings {
            native_memory,
            ..SpawnSettings::new(work.path())
        };
        let mut session = super::spawn(&codex, None, &settings, id()).await.unwrap();
        tokio::time::timeout(PATIENCE, async {
            while !work.path().join("arguments").exists() {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .unwrap();
        let arguments = fs::read_to_string(work.path().join("arguments")).unwrap();
        session.stop().await.unwrap();
        assert_eq!(
            arguments,
            if native_memory {
                "app-server\n"
            } else {
                "app-server\n--disable\nmemories\n-c\nmemories.generate_memories=false\n-c\nmemories.use_memories=false\n"
            }
        );
        fs::remove_file(work.path().join("arguments")).unwrap();
    }
    fs::write(&program, "#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'codex-cli 0.181.0'; else echo 'listing failed' >&2; exit 1; fi\n").unwrap();
    let settings = SpawnSettings {
        native_memory: false,
        ..SpawnSettings::new(work.path())
    };
    let error = super::spawn(&codex, None, &settings, id())
        .await
        .err()
        .unwrap();
    assert!(
        matches!(error, StartError::Handshake(SessionError::Refused(reason))
        if reason.contains("Couldn't disable Codex native memory") && reason.contains("listing failed"))
    );
}
