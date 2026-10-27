//! A [`CodexSession`](super::CodexSession) against a fake `codex
//! app-server`: a shell script that answers the requests a session makes
//! as Codex 0.163.0's JSON schema says, writes down what it was sent, and
//! starts a turn `t2` on every `turn/start`.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use ensemblr_base::SessionId;
use ensemblr_harness::{
    Backend, BranchPoint, Event, Session, SessionError, SessionStart, SpawnSettings, UserMessage,
    Wrapper,
};
use serde_json::{Value, json};

use super::CodexBackend;
use crate::codex::Codex;

/// The thread a new session gets.
const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";

/// The thread a fork gets.
const FORK: &str = "01a15d9e-0000-7000-8000-000000000002";

/// A `codex` in `directory` that writes its environment to `env` and what
/// it reads to `stdin` there, and refuses a Steer that says "refuse".
fn fake_codex(directory: &Path) -> Codex {
    let program = directory.join("codex");
    let script = format!(
        r#"#!/bin/sh
here=$(dirname "$0")
printf '%s|%s\n' "${{ENSEMBLR_CONTROL_TOKEN-unset}}" "${{CODEX_PROBE-unset}}" >"$here/env"
thread={THREAD}
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$here/stdin"
	id=$(printf '%s' "$line" | sed -n 's/^{{"id":\([0-9][0-9]*\),"method":.*/\1/p')
	[ -n "$id" ] || continue
	method=$(printf '%s' "$line" | sed -n 's/^{{"id":[0-9]*,"method":"\([^"]*\)".*/\1/p')
	case "$method:$line" in
	account/read:*) result='{{"account":{{"type":"chatgpt"}}}}' ;;
	model/list:*) result='{{"data":[]}}' ;;
	thread/start:*) result='{{"thread":{{"id":"{THREAD}","turns":[]}},"model":"gpt-sol"}}' ;;
	thread/fork:*) thread={FORK}; result='{{"thread":{{"id":"{FORK}","turns":[{{"id":"t0"}},{{"id":"t1"}}]}},"model":"gpt-sol"}}' ;;
	turn/start:*) result='{{"turn":{{"id":"t2"}}}}' ;;
	turn/steer:*refuse*)
		printf '{{"id":%s,"error":{{"code":-32600,"message":"the active turn can not be steered"}}}}\n' "$id"
		continue ;;
	turn/steer:*) result='{{"turnId":"t2"}}' ;;
	*) result='{{}}' ;;
	esac
	printf '{{"id":%s,"result":%s}}\n' "$id" "$result"
	if [ "$method" = turn/start ]; then
		printf '{{"method":"turn/started","params":{{"threadId":"%s","turn":{{"id":"t2"}}}}}}\n' "$thread"
	fi
done
"#
    );
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    Codex::at(program)
}

/// The next replay `session` sends, skipping everything else.
async fn next_replay(session: &mut impl Session) -> UserMessage {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), session.next_event())
            .await
            .expect("codex said nothing in time")
            .expect("codex's output ended");
        if let Event::User(message) = event
            && message.is_replay()
        {
            return message;
        }
    }
}

fn text(message: &UserMessage) -> Option<&str> {
    match &message.message.content[..] {
        [ensemblr_harness::ContentBlock::Text { text, .. }] => Some(text.as_str()),
        _ => None,
    }
}

/// The params of each request for `method` the fake read.
fn sent(directory: &Path, method: &str) -> Vec<Value> {
    fs::read_to_string(directory.join("stdin"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|message| message["method"] == method)
        .map(|message| message["params"].clone())
        .collect()
}

#[tokio::test]
async fn the_sessions_environment_goes_on_top_of_everything_else() {
    let directory = tempfile::tempdir().unwrap();
    let settings = SpawnSettings {
        wrapper: Some(Wrapper {
            program: "/bin/sh".into(),
            arguments: vec!["-c".into(), r#"exec "$0" "$@""#.into()],
            environment: vec![("ENSEMBLR_CONTROL_TOKEN".into(), "leaked".into())],
        }),
        environment: vec![
            ("ENSEMBLR_CONTROL_TOKEN".into(), None),
            ("CODEX_PROBE".into(), Some("set".into())),
        ],
        ..SpawnSettings::new(directory.path())
    };
    let backend = CodexBackend::new(fake_codex(directory.path()));

    let session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    let environment = fs::read_to_string(directory.path().join("env")).unwrap();
    assert_eq!(environment.trim(), "unset|set");
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_steer_joins_the_turn_that_runs_and_one_codex_refuses_isnt_taken() {
    let directory = tempfile::tempdir().unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let settings = SpawnSettings::new(directory.path());
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    // With no turn running a Steer starts one.
    session.steer("first").await.unwrap();
    let first = next_replay(&mut session).await;
    session.steer("more").await.unwrap();
    let steered = next_replay(&mut session).await;
    let refused = session.steer("refuse this").await;

    assert_eq!(text(&first), Some("first"));
    assert_eq!(first.branch_point(), None);
    assert_eq!(text(&steered), Some("more"));
    assert!(steered.was_kept());
    assert!(
        matches!(&refused, Err(SessionError::Refused(why)) if why.contains("steered")),
        "{refused:?}"
    );
    assert_eq!(sent(directory.path(), "turn/start").len(), 1);
    let steers = sent(directory.path(), "turn/steer");
    assert_eq!(
        steers[0],
        json!({
            "threadId": THREAD,
            "expectedTurnId": "t2",
            "input": [{"type": "text", "text": "more", "text_elements": []}],
        })
    );
    assert_eq!(steers.len(), 2);
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_branch_forks_codexs_thread_through_the_turn_under_the_id_codex_picks() {
    let directory = tempfile::tempdir().unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let from: SessionId = THREAD.parse().unwrap();
    let new = SessionStart::new_session().session_id();
    let settings = SpawnSettings {
        model: Some("gpt-sol".to_owned()),
        ..SpawnSettings::new(directory.path())
    };

    let mut session = backend
        .branch(&settings, from, BranchPoint("t1".to_owned()), new)
        .await
        .unwrap();

    assert_eq!(session.session_id(), FORK.parse::<SessionId>().unwrap());
    let forks = sent(directory.path(), "thread/fork");
    let [fork] = &forks[..] else {
        panic!("{forks:?}")
    };
    assert_eq!(fork["threadId"], THREAD);
    assert_eq!(fork["lastTurnId"], "t1");
    assert_eq!(fork["approvalPolicy"], "untrusted");
    assert_eq!(fork["model"], "gpt-sol");
    assert_eq!(sent(directory.path(), "thread/start"), [] as [Value; 0]);
    // The fork's next prompt branches after the fork's last turn.
    session.send_user_message("again").await.unwrap();
    let replay = next_replay(&mut session).await;
    assert_eq!(replay.branch_point(), Some("t1"));
    session.stop().await.unwrap();
}
