//! Sessions on a scripted `pi`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use ensemblr_base::{SessionId, ThinkingLevel};
use ensemblr_harness::{Backend, Session, SessionError, SessionStart, SpawnSettings, StartError};
use serde_json::json;

use super::{PiBackend, launch_home, session_not_found};
use crate::pi::Pi;

#[test]
fn pis_home_is_the_one_its_launch_sets_or_removes() {
    let mut command = tokio::process::Command::new("pi");
    command.env("HOME", "/daemon").env("HOME", "/workspace");
    assert_eq!(launch_home(&command), Some("/workspace".into()));
    command.env_remove("HOME");
    assert_eq!(launch_home(&command), None);
}

fn id() -> SessionId {
    "28a5b85d-1e6e-45f4-a642-61ac2d4563c8".parse().unwrap()
}

/// A `pi` in `directory` that writes its arguments to `args` and its
/// commands to `stdin` there, and answers as Pi does on a Claude model
/// at `medium` with two other models listed. It finds `mistral/large` only
/// once it reads its models again, and never `mistral/none`.
fn fake_pi(directory: &Path) -> Pi {
    let program = directory.join("pi");
    let script = r#"#!/bin/sh
echo "$*" >>"$(dirname "$0")/args"
printf '%s|%s\n' "${PI_SKIP_VERSION_CHECK-unset}" "${PI_PROBE-unset}" >"$(dirname "$0")/env"
model='{"provider":"anthropic","id":"claude-x","name":"Claude X"}'
luna='{"provider":"openai","id":"luna","name":"Luna","reasoning":true}'
sol='{"provider":"openai","id":"sol","name":"Sol","reasoning":false}'
found=
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$(dirname "$0")/stdin"
	id=$(printf '%s' "$line" | sed -n 's/.*"id":"\([^"]*\)".*/\1/p')
	kind=$(printf '%s' "$line" | sed -n 's/.*"type":"\([^"]*\)".*/\1/p')
	[ -f "$(dirname "$0")/die" ] && exit 0
	case "$kind" in
	get_state) data="{\"model\":$model,\"thinkingLevel\":\"medium\"}" ;;
	get_available_models) data="{\"models\":[$model,$luna,$sol$found]}" ;;
	get_commands) data='{"commands":[{"name":"concierge-reload-models","source":"extension"}]}' ;;
	*) data='{}' ;;
	esac
	case "$line" in
	*'"/concierge-reload-models"'*) found=',{"provider":"mistral","id":"large","name":"Large","contextWindow":1000}' ;;
	*'"none"'* | *'"large"'*)
		if [ -z "$found" ] || [ "${line#*none}" != "$line" ]; then
			printf '{"id":"%s","type":"response","command":"%s","success":false,"error":"Model not found"}\n' "$id" "$kind"
			continue
		fi
		;;
	esac
	printf '{"id":"%s","type":"response","command":"%s","success":true,"data":%s}\n' "$id" "$kind" "$data"
done
"#;
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    Pi::at(program)
}

/// A backend that runs [`fake_pi`] from `directory`, with no extension
/// and Pi's home in it.
fn fake_backend(directory: &Path) -> PiBackend {
    PiBackend::new(
        fake_pi(directory),
        "/nonexistent/concierge.ts".into(),
        directory.join("pi-home"),
    )
}

/// The `(value, isDefault, default level)` of each model offered.
fn defaults(models: &[ensemblr_harness::ModelOption]) -> Vec<(&str, bool, Option<ThinkingLevel>)> {
    models
        .iter()
        .map(|model| {
            let marked = model.extra.get("isDefault") == Some(&json!(true));
            (model.value.as_str(), marked, model.default_level())
        })
        .collect()
}

#[tokio::test]
async fn the_probe_reads_pis_defaults_without_a_session_a_message_or_a_model_switch() {
    let directory = tempfile::tempdir().unwrap();
    let backend = fake_backend(directory.path());

    let offered = backend.offered(directory.path()).await.unwrap();

    assert_eq!(
        defaults(&offered.models),
        [
            ("openai/luna", true, Some(ThinkingLevel::Medium)),
            ("openai/sol", false, None)
        ]
    );
    let args = fs::read_to_string(directory.path().join("args")).unwrap();
    assert_eq!(args.trim(), "--mode rpc --no-session");
    let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
    assert!(
        !stdin.contains("set_model") && !stdin.contains("prompt"),
        "{stdin}"
    );
    assert!(!directory.path().join("pi-home").exists());
}

#[tokio::test]
async fn a_session_that_names_its_model_and_level_marks_no_default() {
    let directory = tempfile::tempdir().unwrap();
    let backend = fake_backend(directory.path());
    let settings = SpawnSettings {
        model: Some("openai/sol".to_owned()),
        effort: Some(ThinkingLevel::High),
        ..SpawnSettings::new(directory.path())
    };

    let mut session = backend
        .start(&settings, SessionStart::New(id()))
        .await
        .unwrap();

    assert_eq!(
        defaults(&session.options().models),
        [("openai/luna", false, None), ("openai/sol", false, None)]
    );
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_session_that_names_neither_marks_the_model_pi_moved_it_to() {
    let directory = tempfile::tempdir().unwrap();
    let backend = fake_backend(directory.path());

    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::New(id()),
        )
        .await
        .unwrap();

    assert_eq!(
        defaults(&session.options().models),
        [
            ("openai/luna", true, Some(ThinkingLevel::Medium)),
            ("openai/sol", false, None)
        ]
    );
    let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
    assert!(stdin.contains("set_model"), "{stdin}");
    session.stop().await.unwrap();
}

#[tokio::test]
async fn resuming_a_session_without_a_file_fails_as_not_found_without_starting_pi() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    // Never run: the start fails before it would be.
    let backend = PiBackend::new(
        Pi::at("/nonexistent/pi"),
        "/nonexistent/concierge.ts".into(),
        home.path().to_owned(),
    );

    let error = backend
        .start(&SpawnSettings::new(work.path()), SessionStart::Resume(id()))
        .await
        .expect_err("there is no file");

    assert!(session_not_found(&error), "{error:?}");
    assert!(!home.path().join("sessions").exists());
}

#[tokio::test]
async fn a_new_session_gets_its_directory_before_pi_runs() {
    let home = tempfile::tempdir().unwrap();
    let work = tempfile::tempdir().unwrap();
    let backend = PiBackend::new(
        Pi::at("/nonexistent/pi"),
        "/nonexistent/concierge.ts".into(),
        home.path().to_owned(),
    );

    let error = backend
        .start(&SpawnSettings::new(work.path()), SessionStart::New(id()))
        .await
        .expect_err("there is no pi");

    assert!(matches!(error, StartError::Spawn { .. }), "{error:?}");
    assert!(!session_not_found(&error));
    assert!(
        home.path()
            .join(format!("sessions/concierge-{}", id()))
            .is_dir()
    );
}

#[tokio::test]
async fn the_sessions_environment_goes_on_top_of_pis_own() {
    let directory = tempfile::tempdir().unwrap();
    let backend = fake_backend(directory.path());
    let settings = SpawnSettings {
        environment: vec![
            ("PI_SKIP_VERSION_CHECK".into(), None),
            ("PI_PROBE".into(), Some("set".into())),
        ],
        ..SpawnSettings::new(directory.path())
    };

    let mut session = backend
        .start(&settings, SessionStart::New(id()))
        .await
        .unwrap();

    let environment = fs::read_to_string(directory.path().join("env")).unwrap();
    assert_eq!(environment.trim(), "unset|set");
    session.stop().await.unwrap();
}

#[tokio::test]
async fn only_a_steer_the_process_ended_before_answering_is_unanswered() {
    for steer in [true, false] {
        let directory = tempfile::tempdir().unwrap();
        let mut session = fake_backend(directory.path())
            .start(
                &SpawnSettings::new(directory.path()),
                SessionStart::New(id()),
            )
            .await
            .unwrap();
        session.steer("first").await.unwrap();
        fs::write(directory.path().join("die"), "").unwrap();

        let ended = if steer {
            session.steer("more").await
        } else {
            session.set_model(Some("openai/luna")).await
        };

        assert!(
            matches!(
                (steer, &ended),
                (true, Err(SessionError::Unanswered)) | (false, Err(SessionError::Exited))
            ),
            "{ended:?}"
        );
    }
}

#[tokio::test]
async fn a_model_pi_finds_after_it_started_is_switched_to_in_the_same_process() {
    let directory = tempfile::tempdir().unwrap();
    let mut session = fake_backend(directory.path())
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::New(id()),
        )
        .await
        .unwrap();
    assert_eq!(session.options().commands, []);

    session.set_model(Some("mistral/large")).await.unwrap();
    let never = session.set_model(Some("mistral/none")).await;

    assert!(matches!(never, Err(SessionError::Refused(_))), "{never:?}");
    let starts = fs::read_to_string(directory.path().join("args")).unwrap();
    assert_eq!(starts.lines().count(), 1);
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_steer_goes_into_the_turn_that_runs_and_starts_one_otherwise() {
    let directory = tempfile::tempdir().unwrap();
    let backend = fake_backend(directory.path());
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::New(id()),
        )
        .await
        .unwrap();

    session.steer("first").await.unwrap();
    session.steer("more").await.unwrap();

    let stdin = fs::read_to_string(directory.path().join("stdin")).unwrap();
    let sent: Vec<(String, String)> = stdin
        .lines()
        .map(|line| serde_json::from_str::<serde_json::Value>(line).unwrap())
        .filter(|command| matches!(command["type"].as_str(), Some("prompt" | "steer")))
        .map(|command| {
            let text = |field: &str| command[field].as_str().unwrap_or_default().to_owned();
            (text("type"), text("message"))
        })
        .collect();
    assert_eq!(
        sent,
        [
            ("prompt".to_owned(), "first".to_owned()),
            ("steer".to_owned(), "more".to_owned())
        ]
    );
    session.stop().await.unwrap();
}

#[test]
fn only_concierges_own_missing_file_is_a_missing_session() {
    assert!(!session_not_found(&StartError::Exited {
        code: Some(1),
        stderr: "Error: something else".to_owned(),
    }));
    assert!(!session_not_found(&StartError::NotLoggedIn));
}
