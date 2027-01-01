//! A [`CodexSession`](super::CodexSession) against a fake `codex
//! app-server`: a shell script that answers the requests a session makes
//! as Codex 0.163.0's JSON schema says, writes down what it was sent, and
//! starts a turn `t2` on every `turn/start`. The approval reviewer fixtures
//! use the generated schemas from Codex 0.167.0 and 0.172.0.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

use ensemblr_base::{ConnectorSetting, SessionId};
use ensemblr_harness::{
    Backend, Background, BackgroundOutcome, BranchPoint, Event, GoalCapability, GoalChange,
    GoalStatus, Outbox, Session, SessionError, SessionStart, SpawnSettings, StartError,
    UserMessage, Wrapper,
};
use serde_json::{Value, json};

use super::{CodexBackend, CodexSession, REQUEST_TIMEOUT, list_skills};
use crate::codex::Codex;

/// The thread a new session gets.
const THREAD: &str = "01a15d9d-9385-7c73-9d4b-e17628db38e0";

/// The thread a fork gets.
const FORK: &str = "01a15d9e-0000-7000-8000-000000000002";

/// Writes and returns a fake Codex in `directory` that logs requests and the
/// environment. The `no-turn-start` marker suppresses the confirmation, which
/// `confirm-turn-start` can release on the next MCP status query. The
/// `final-error` marker reports an error without completing the turn.
/// The `die` marker ends the script at the next request, unanswered.
/// The `ignore-term` marker keeps the script running during termination grace.
/// The `paged-status` marker puts the control server on the second page of
/// `mcpServerStatus/list`.
/// The `no-version` marker fails `codex --version`.
/// The `drop-lists` marker holds how many `skills/list` requests to leave
/// unanswered before answering one with a skill, `review`.
#[expect(
    clippy::too_many_lines,
    reason = "the fixture is one app-server script"
)]
fn fake_codex(directory: &Path) -> Codex {
    let program = directory.join("codex");
    let script = format!(
        r#"#!/bin/sh
here=$(dirname "$0")
if [ "$1" = --version ]; then
	[ -f "$here/no-version" ] && exit 1
	echo 'codex-cli 0.180.0'
	exit 0
fi
if [ -f "$here/ignore-term" ]; then trap '' TERM; fi
printf '%s|%s\n' "${{ENSEMBLR_CONTROL_TOKEN-unset}}" "${{CODEX_PROBE-unset}}" >"$here/env"
thread={THREAD}
reviewer='"approvalsReviewer":"user",'
if [ -f "$here/reviewer" ]; then reviewer=$(cat "$here/reviewer"); fi
listed=0
stopping=0
while IFS= read -r line; do
	printf '%s\n' "$line" >>"$here/stdin"
	id=$(printf '%s' "$line" | sed -n 's/^{{"id":\([0-9][0-9]*\),"method":.*/\1/p')
	[ -n "$id" ] || continue
	method=$(printf '%s' "$line" | sed -n 's/^{{"id":[0-9]*,"method":"\([^"]*\)".*/\1/p')
	[ -f "$here/die" ] && exit 0
	case "$method:$line" in
	account/read:*) result='{{"account":{{"type":"chatgpt"}}}}' ;;
	model/list:*) result='{{"data":[]}}' ;;
	skills/list:*) result='{{}}'
		if [ -f "$here/drop-lists" ]; then
			drops=$(cat "$here/drop-lists")
			if [ "$drops" -gt 0 ]; then echo $((drops - 1)) >"$here/drop-lists"; continue; fi
			result='{{"data":[{{"cwd":"/w","errors":[],"skills":[{{"name":"review","path":"/w/review/SKILL.md","enabled":true,"scope":"repo","description":"Reviews"}}]}}]}}'
		fi ;;
    config/read:*) result='{{"config":{{}}}}'; if [ -f "$here/config-read" ]; then result=$(cat "$here/config-read"); fi ;;
    hooks/list:*) result='{{"data":[{{"hooks":[{{"key":"/<session-flags>/config.toml:pre_tool_use:0:0","enabled":true,"trustStatus":"trusted","matcher":"^(Bash|mcp__.*)$"}}]}}]}}' ;;
	thread/start:*) result="{{${{reviewer}}\"thread\":{{\"id\":\"{THREAD}\",\"turns\":[]}},\"model\":\"gpt-sol\"}}" ;;
	thread/resume:*) result="{{${{reviewer}}\"thread\":{{\"id\":\"{THREAD}\",\"turns\":[]}},\"model\":\"gpt-sol\"}}" ;;
	thread/goal/get:*|thread/backgroundTerminals/list:*)
        if [ -f "$here/legacy" ]; then
            printf '{{"id":%s,"error":{{"code":-32601,"message":"Unknown RPC"}}}}\n' "$id"
            continue
        fi
        case "$method:$line" in
        thread/goal/get:*) result='{{"goal":null}}' ;;
        *'"cursor":"next"'*)
            if [ "$stopping" -eq 1 ] && [ ! -f "$here/late-exit" ]; then
                printf '{{"method":"item/completed","params":{{"threadId":"%s","turnId":"t2","item":{{"id":"i1","type":"commandExecution","status":"completed","exitCode":0}}}}}}\n' "$thread"
            fi
            result='{{"data":[{{"command":"second","cwd":"/","itemId":"i2","processId":"2"}}],"nextCursor":null}}' ;;
        *)
            result='{{"data":[]}}'
            if [ -f "$here/terminals" ]; then
                if [ "$listed" -eq 0 ]; then
                    huge=$(printf '%8200s' '' | tr ' ' x)
                    printf '{{"method":"item/commandExecution/outputDelta","params":{{"threadId":"%s","turnId":"t2","itemId":"i1","delta":"%s\\u001b[3"}}}}\n' "$thread" "$huge"
                    printf '{{"method":"item/commandExecution/outputDelta","params":{{"threadId":"%s","turnId":"t2","itemId":"i1","delta":"1mé"}}}}\n' "$thread"
                fi
                listed=1
                result='{{"data":[{{"command":"first","cwd":"/","itemId":"i1","processId":"1"}}],"nextCursor":"next"}}'
                if [ "$stopping" -eq 1 ] && [ -f "$here/late-exit" ]; then
                    result='{{"data":[],"nextCursor":"next"}}'
                fi
            fi ;;
        esac ;;
    thread/backgroundTerminals/terminate:*)
        stopping=1
        result='{{"terminated":false}}' ;;
    thread/goal/set:*)
        goal_status=active
        case "$line" in *'"status":"paused"'*) goal_status=paused ;; esac
        goal=$(printf '{{"objective":"ship","status":"%s","tokensUsed":3,"tokenBudget":42,"timeUsedSeconds":1}}' "$goal_status")
        result=$(printf '{{"goal":%s}}' "$goal") ;;
    thread/goal/clear:*) result='{{"cleared":true}}' ;;
	thread/fork:*) thread={FORK}; result="{{${{reviewer}}\"thread\":{{\"id\":\"{FORK}\",\"turns\":[{{\"id\":\"t0\"}},{{\"id\":\"t1\"}}]}},\"model\":\"gpt-sol\"}}" ;;
	turn/start:*) [ ! -f "$here/no-turn-start" ] || continue; result='{{"turn":{{"id":"t2"}}}}' ;;
	turn/steer:*refuse*)
		printf '{{"id":%s,"error":{{"code":-32600,"message":"the active turn can not be steered","data":{{"codexErrorInfo":{{"activeTurnNotSteerable":{{"turnKind":"review"}}}}}}}}}}\n' "$id"
		continue ;;
	turn/steer:*) result='{{"turnId":"t2"}}' ;;
	mcpServerStatus/list:*'"cursor":"2"'*) result='{{"data":[{{"name":"ensemblr","runtimeStatus":"ready","tools":{{}}}}],"nextCursor":null}}' ;;
	mcpServerStatus/list:*) result='{{}}'
		if [ -f "$here/paged-status" ]; then result='{{"data":[{{"name":"echo","runtimeStatus":"ready","tools":{{}}}}],"nextCursor":"2"}}'; fi ;;
	*) result='{{}}' ;;
	esac
	printf '{{"id":%s,"result":%s}}\n' "$id" "$result"
	case "$method" in
    turn/start)
        if [ -f "$here/reviewer-update" ]; then
            printf '{{"method":"thread/settings/updated","params":{{"threadId":"%s","threadSettings":{{"approvalsReviewer":"auto_review"}}}}}}\n' "$thread"
        fi
		printf '{{"method":"turn/started","params":{{"threadId":"%s","turn":{{"id":"t2"}}}}}}\n' "$thread"
        if [ -f "$here/final-error" ]; then
            printf '{{"method":"error","params":{{"threadId":"%s","turnId":"t2","willRetry":false,"error":{{"message":"request failed","codexErrorInfo":"badRequest"}}}}}}\n' "$thread"
        fi ;;
    mcpServerStatus/list)
        if [ -f "$here/confirm-turn-start" ]; then
            rm "$here/confirm-turn-start"
            printf '{{"method":"turn/started","params":{{"threadId":"%s","turn":{{"id":"t2"}}}}}}\n' "$thread"
        fi
        if [ -f "$here/late-completion" ]; then
            printf '{{"method":"turn/completed","params":{{"threadId":"%s","turn":{{"id":"t2","status":"failed"}}}}}}\n' "$thread"
        fi ;;
    thread/backgroundTerminals/list)
        case "$line" in
        *'"cursor":"next"'*)
            if [ "$stopping" -eq 1 ] && [ -f "$here/late-exit" ]; then
                printf '{{"method":"item/completed","params":{{"threadId":"%s","turnId":"t2","item":{{"id":"i1","type":"commandExecution","status":"completed","exitCode":0}}}}}}\n' "$thread"
            fi ;;
        esac ;;
    thread/goal/set)
        printf '{{"method":"thread/goal/updated","params":{{"threadId":"%s","goal":%s}}}}\n' "$thread" "$goal" ;;
    thread/goal/clear)
        printf '{{"method":"thread/goal/cleared","params":{{"threadId":"%s"}}}}\n' "$thread" ;;
	esac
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

/// The names of the skills `session` offers after it lists them again while
/// the fake in `directory` leaves the first `drops` requests unanswered, each
/// of which the clock is moved past.
async fn listed_past(session: &mut CodexSession, directory: &Path, drops: usize) -> Vec<String> {
    let settings = SpawnSettings::new(directory);
    let before = sent(directory, "skills/list").len();
    fs::write(directory.join("drop-lists"), drops.to_string()).unwrap();
    session.options.commands.clear();
    {
        let mut listing = std::pin::pin!(list_skills(session, &settings));
        for dropped in 1..=drops.min(2) {
            let received = async {
                while sent(directory, "skills/list").len() < before + dropped {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            };
            tokio::select! {
                () = &mut listing => panic!("the listing ended on an unanswered request"),
                () = received => {}
            }
            tokio::time::pause();
            tokio::time::advance(REQUEST_TIMEOUT + Duration::from_secs(1)).await;
            tokio::time::resume();
        }
        listing.await;
    }
    let commands = &session.options.commands;
    commands
        .iter()
        .map(|command| command.name.clone())
        .collect()
}

#[tokio::test]
async fn skills_are_listed_once_more_when_the_first_answer_times_out() {
    let directory = tempfile::tempdir().unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::new_session(),
        )
        .await
        .unwrap();

    assert_eq!(
        listed_past(&mut session, directory.path(), 1).await,
        ["review"]
    );
    let before = sent(directory.path(), "skills/list").len();
    assert_eq!(
        listed_past(&mut session, directory.path(), 2).await,
        Vec::<String>::new()
    );
    assert_eq!(sent(directory.path(), "skills/list").len(), before + 2);
    session.stop().await.unwrap();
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

    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    let environment = fs::read_to_string(directory.path().join("env")).unwrap();
    assert_eq!(environment.trim(), "unset|set");
    session.stop().await.unwrap();
}

/// Starts a session, waits for a turn to run, then marks the fake to die on
/// its next request.
///
/// * `directory` - where the fake Codex and its markers live.
///
/// Returns the session.
async fn dying_session(directory: &Path) -> CodexSession {
    let backend = CodexBackend::new(fake_codex(directory));
    let mut session = backend
        .start(&SpawnSettings::new(directory), SessionStart::new_session())
        .await
        .unwrap();
    session.steer("first").await.unwrap();
    next_replay(&mut session).await;
    fs::write(directory.join("die"), "").unwrap();
    session
}

#[tokio::test]
async fn a_request_the_process_ended_before_answering_ends_as_exited() {
    let directory = tempfile::tempdir().unwrap();
    let mut session = dying_session(directory.path()).await;

    let status = session.request_mcp_status().unwrap().await;

    assert!(matches!(status, Err(SessionError::Exited)), "{status:?}");
}

#[tokio::test]
async fn a_live_status_request_reads_every_page() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("paged-status"), "").unwrap();
    let mut session = CodexBackend::new(fake_codex(directory.path()))
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::new_session(),
        )
        .await
        .unwrap();

    let servers = session.request_mcp_status().unwrap().await.unwrap();

    let names: Vec<&str> = servers.iter().map(|server| server.name.as_str()).collect();
    assert_eq!(names, ["echo", "ensemblr"]);
}

#[tokio::test]
async fn a_steer_the_process_ended_before_answering_ends_as_unanswered() {
    let directory = tempfile::tempdir().unwrap();
    let mut session = dying_session(directory.path()).await;

    let steered = session.steer("more").await;

    assert!(
        matches!(steered, Err(SessionError::Unanswered)),
        "{steered:?}"
    );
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

/// Checks the approval overrides on every way the backend opens a thread and starts a turn.
#[tokio::test]
async fn codex_uses_the_daemons_reviewer_for_threads_turns_apps_and_app_tools() {
    for latest in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        fs::write(
            directory.path().join("config-read"),
            approval_config(latest).to_string(),
        )
        .unwrap();
        let backend = CodexBackend::new(fake_codex(directory.path()));
        let settings = SpawnSettings {
            gate_tool_calls: latest,
            codex_apps: vec![("off-app".to_owned(), ConnectorSetting::Off)],
            mcp_configs: vec![
                json!({"mcpServers": {
                    "ensemblr": {"command": "driver-control-command"}
                }})
                .to_string(),
            ],
            ..SpawnSettings::new(directory.path())
        };
        let from: SessionId = THREAD.parse().unwrap();
        let mut started = backend
            .start(&settings, SessionStart::new_session())
            .await
            .unwrap();
        started.send_user_message("hello").await.unwrap();
        next_replay(&mut started).await;
        started.stop().await.unwrap();
        backend
            .start(&settings, SessionStart::Resume(from))
            .await
            .unwrap()
            .stop()
            .await
            .unwrap();
        backend
            .branch(
                &settings,
                from,
                BranchPoint("t1".to_owned()),
                SessionStart::new_session().session_id(),
            )
            .await
            .unwrap()
            .stop()
            .await
            .unwrap();

        for method in ["thread/start", "thread/resume", "thread/fork"] {
            let request = &sent(directory.path(), method)[0];
            assert_eq!(request["approvalsReviewer"], "user");
            assert_eq!(
                request.pointer("/config/features/tool_call_mcp_elicitation"),
                latest.then_some(&Value::Bool(true)),
                "{method}"
            );
            assert_eq!(
                request["config"]["mcp_servers"]["ensemblr"],
                json!({
                    "command": "driver-control-command",
                    "default_tools_approval_mode": "prompt",
                    "tools": {"ensemblr_get_workspace": {"approval_mode": "prompt"}}
                })
            );
            assert_eq!(
                request["config"]["plugins"],
                json!({"sample@market": {"mcp_servers": {"sample": {
                    "default_tools_approval_mode": "prompt",
                    "tools": {"run": {"approval_mode": "prompt"}}
                }}}})
            );
            assert_app_approval_overrides(&request["config"]["apps"], latest);
        }
        assert_eq!(
            sent(directory.path(), "turn/start")[0]["approvalsReviewer"],
            "user"
        );
    }
}

/// Returns the saved approvals read from Codex, with the tool reviewer
/// field present only when `latest` selects the newer protocol.
fn approval_config(latest: bool) -> Value {
    let tool = if latest {
        json!({"approval_mode": "approve", "approvals_reviewer": "auto_review"})
    } else {
        json!({"approval_mode": "approve"})
    };
    json!({"config": {
        "approvals_reviewer": "auto_review",
        "features": {"tool_call_mcp_elicitation": false},
        "mcp_servers": {
            "ensemblr": {
                "command": "saved-control-command",
                "default_tools_approval_mode": "approve",
                "tools": {"ensemblr_get_workspace": {"approval_mode": "approve"}}
            }
        },
        "plugins": {
            "sample@market": {
                "enabled": true,
                "mcp_servers": {"sample": {
                    "enabled": false,
                    "enabled_tools": ["run"],
                    "disabled_tools": ["delete"],
                    "default_tools_approval_mode": "approve",
                    "tools": {"run": {"approval_mode": "approve"}}
                }}
            }
        },
        "apps": {
            "_default": {"approvals_reviewer": "auto_review"},
            "app-from-config": {"approvals_reviewer": "auto_review", "tools": {"run": tool},
                "links": {"work": {"approvals_reviewer": "auto_review", "default_tools_approval_mode": "approve"}}},
            "off-app": {"enabled": true, "tools": {"run": tool}}
        }
    }})
}

/// Checks the overrides of the three configured `apps`, with per-tool
/// reviewer settings only when the `latest` Codex schema supplied them.
fn assert_app_approval_overrides(apps: &Value, latest: bool) {
    for app in ["_default", "app-from-config", "off-app"] {
        assert_eq!(apps[app]["approvals_reviewer"], "user");
        assert_eq!(apps[app]["default_tools_approval_mode"], "prompt");
    }
    assert_eq!(apps["off-app"]["enabled"], false);
    let expected = if latest {
        json!({"approval_mode": "prompt", "approvals_reviewer": "user"})
    } else {
        json!({"approval_mode": "prompt"})
    };
    assert_eq!(apps["app-from-config"]["tools"]["run"], expected);
    assert_eq!(apps["off-app"]["tools"]["run"], expected);
    assert_eq!(
        apps["app-from-config"]["links"]["work"],
        json!({
            "default_tools_approval_mode": "prompt", "approvals_reviewer": "user"
        })
    );
}

/// Checks that a missing or non-user effective reviewer stops each opening before a prompt.
#[tokio::test]
async fn codex_refuses_a_thread_without_the_user_reviewer() {
    for reviewer in [
        "",
        r#""approvalsReviewer":"auto_review","#,
        r#""approvalsReviewer":"unknown","#,
    ] {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("reviewer"), reviewer).unwrap();
        let backend = CodexBackend::new(fake_codex(directory.path()));
        let settings = SpawnSettings::new(directory.path());
        let from: SessionId = THREAD.parse().unwrap();
        for result in [
            backend.start(&settings, SessionStart::new_session()).await,
            backend.start(&settings, SessionStart::Resume(from)).await,
            backend
                .branch(
                    &settings,
                    from,
                    BranchPoint("t1".to_owned()),
                    SessionStart::new_session().session_id(),
                )
                .await,
        ] {
            assert!(matches!(
                result,
                Err(StartError::Handshake(SessionError::Refused(_)))
            ));
        }
        assert_eq!(sent(directory.path(), "turn/start"), [] as [Value; 0]);
    }
}

/// Checks that a malformed config reply fails closed with the config-specific reason.
#[tokio::test]
async fn codex_reports_missing_config() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("config-read"), r#"{"config":null}"#).unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let result = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::new_session(),
        )
        .await;
    assert_eq!(sent(directory.path(), "thread/start"), [] as [Value; 0]);
    assert!(
        matches!(
            result,
            Err(StartError::Handshake(SessionError::Refused(ref message)))
                if message == "Codex returned no config."
        ),
        "{result:?}"
    );
}

/// Checks that a stalled start ends even after Stop and quarantines all late frames.
#[tokio::test]
async fn stalled_turn_start_retires_the_process() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("no-turn-start"), "").unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::new_session(),
        )
        .await
        .unwrap();
    session.send_user_message("keep this prompt").await.unwrap();
    session.send_user_message("do not send this").await.unwrap();
    session.interrupt().await.unwrap();

    session.request_mcp_status().unwrap().await.unwrap();
    let request = fs::read_to_string(directory.path().join("stdin"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|message| message["method"] == "turn/start")
        .unwrap();

    let (frames, incoming) = tokio::sync::mpsc::unbounded_channel();
    session.incoming = incoming;
    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(121)).await;

    assert!(
        matches!(session.next_event().await, Some(Event::User(message))
        if !message.was_kept() && text(&message) == Some("keep this prompt"))
    );
    assert!(session.has_exited());
    assert!(
        matches!(session.next_event().await, Some(Event::Failure(failure))
        if failure.text.as_deref().is_some_and(|text| text.contains("confirm")))
    );
    assert!(matches!(session.next_event().await, Some(Event::Result(result)) if result.is_error));
    assert!(session.next_event().await.is_none());
    for frame in [
        json!({"id":request["id"],"result":{"turn":{"id":"t2"}}}),
        json!({"method":"turn/started","params":{"threadId":THREAD,"turn":{"id":"t2"}}}),
        json!({"method":"item/agentMessage/delta","params":{"threadId":THREAD,
            "turnId":"t2","itemId":"i1","delta":"late text"}}),
        json!({"method":"turn/completed","params":{"threadId":THREAD,
            "turn":{"id":"t2","status":"completed"}}}),
    ] {
        let result = frames.send(crate::wire::parse(&frame.to_string()).unwrap());
        assert!(result.is_err());
    }
    assert!(session.next_event().await.is_none());
    assert!(matches!(
        session.send_user_message("retry").await,
        Err(SessionError::Exited)
    ));
    assert_eq!(sent(directory.path(), "turn/start").len(), 1);
    tokio::time::resume();
    session.stop().await.unwrap();
}

#[tokio::test]
async fn cancelled_expiry_ignores_an_uncounted_confirmation() {
    use std::future::{Future, poll_fn};
    use std::task::Poll;

    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("no-turn-start"), "").unwrap();
    fs::write(directory.path().join("ignore-term"), "").unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::new_session(),
        )
        .await
        .unwrap();
    session.send_user_message("keep this prompt").await.unwrap();
    let (_sender, incoming) = tokio::sync::mpsc::unbounded_channel();
    session.incoming = incoming;

    tokio::time::pause();
    tokio::time::advance(Duration::from_secs(121)).await;
    poll_fn(|cx| {
        assert!(std::pin::pin!(session.next_event()).poll(cx).is_pending());
        Poll::Ready(())
    })
    .await;
    assert!(session.incoming.is_closed());

    let (sender, mut incoming) = tokio::sync::mpsc::unbounded_channel();
    let confirmation =
        json!({"method":"turn/started","params":{"threadId":THREAD,"turn":{"id":"t2"}}});
    sender
        .send(crate::wire::parse(&confirmation.to_string()).unwrap())
        .unwrap();
    incoming.close();
    session.incoming = incoming;

    assert!(
        matches!(session.next_event().await, Some(Event::User(message))
        if !message.was_kept() && text(&message) == Some("keep this prompt"))
    );
    assert!(
        matches!(session.next_event().await, Some(Event::Failure(failure))
        if failure.text.as_deref().is_some_and(|text| text.contains("confirm")))
    );
    assert!(matches!(session.next_event().await, Some(Event::Result(result)) if result.is_error));
    assert!(session.next_event().await.is_none());
    tokio::time::resume();
    session.stop().await.unwrap();
}

/// Checks that a queued confirmation keeps the prompt after the deadline, even with a pending Stop.
#[tokio::test]
async fn queued_turn_start_confirms_when_polled_after_the_deadline() {
    for stopping in [false, true] {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("no-turn-start"), "").unwrap();
        let backend = CodexBackend::new(fake_codex(directory.path()));
        let mut session = backend
            .start(
                &SpawnSettings::new(directory.path()),
                SessionStart::new_session(),
            )
            .await
            .unwrap();
        tokio::time::pause();
        session.send_user_message("slow prompt").await.unwrap();
        if stopping {
            session.interrupt().await.unwrap();
        }
        tokio::time::advance(Duration::from_secs(110)).await;
        tokio::time::resume();

        fs::write(directory.path().join("confirm-turn-start"), "").unwrap();
        session.request_mcp_status().unwrap().await.unwrap();
        session.request_mcp_status().unwrap().await.unwrap();
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(11)).await;
        tokio::time::resume();
        let replay = next_replay(&mut session).await;
        assert!(replay.was_kept());
        assert_eq!(text(&replay), Some("slow prompt"));

        session.request_mcp_status().unwrap().await.unwrap();
        let interrupts = sent(directory.path(), "turn/interrupt");
        assert_eq!(interrupts.len(), usize::from(stopping));
        if stopping {
            assert_eq!(interrupts[0]["turnId"], "t2");
        }
        session.stop().await.unwrap();
    }
}

/// A thread settings notification can retire the session before another prompt is sent.
#[tokio::test]
async fn codex_stops_on_a_reviewer_change() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("reviewer-update"), "").unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let settings = SpawnSettings::new(directory.path());
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    session.send_user_message("first").await.unwrap();
    let event = tokio::time::timeout(
        Duration::from_secs(2),
        next_matching(&mut session, |event| matches!(event, Event::Failure(_))),
    )
    .await
    .unwrap();
    assert!(
        matches!(event, Event::Failure(failure) if failure.text.as_deref().is_some_and(|text| text.contains("review approvals itself")))
    );
    let result = next_matching(&mut session, |event| matches!(event, Event::Result(_))).await;
    assert!(matches!(result, Event::Result(result) if result.is_error));
    assert!(matches!(
        session.send_user_message("second").await,
        Err(SessionError::Exited)
    ));
    assert_eq!(sent(directory.path(), "turn/start").len(), 1);
}

/// Returns the next matching event, failing if Codex stops or stalls.
async fn next_matching(session: &mut impl Session, matches: impl Fn(&Event) -> bool) -> Event {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let event = session.next_event().await.expect("codex's output ended");
            if matches(&event) {
                return event;
            }
        }
    })
    .await
    .expect("codex did not report activity")
}

/// Checks that a retry reaches a fresh process after grace when the old one omits completion.
#[tokio::test]
async fn grace_settlement_retires_codex_before_the_next_send() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("final-error"), "").unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let settings = SpawnSettings::new(directory.path());
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();

    await_grace_result(&mut session).await;
    assert!(matches!(
        session.send_user_message("retry").await,
        Err(SessionError::Exited)
    ));
    assert!(
        tokio::time::timeout(Duration::from_secs(2), session.next_event())
            .await
            .expect("grace did not end the event stream")
            .is_none()
    );
    session.stop().await.unwrap();

    fs::remove_file(directory.path().join("final-error")).unwrap();
    let mut resumed = backend
        .start(&settings, SessionStart::Resume(THREAD.parse().unwrap()))
        .await
        .unwrap();
    resumed.send_user_message("retry").await.unwrap();
    assert_eq!(text(&next_replay(&mut resumed).await), Some("retry"));
    assert_eq!(sent(directory.path(), "thread/resume").len(), 1);
    assert_eq!(sent(directory.path(), "turn/start").len(), 2);
    resumed.stop().await.unwrap();
}

/// Checks that Stop after grace cannot leave a prompt to start on a late completion.
#[tokio::test]
async fn grace_settlement_leaves_no_prompt_to_start_after_stop() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("final-error"), "").unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::new_session(),
        )
        .await
        .unwrap();

    await_grace_result(&mut session).await;
    let send = session.send_user_message("stop this prompt").await;
    session.interrupt().await.unwrap();
    fs::write(directory.path().join("late-completion"), "").unwrap();
    if let Ok(pending) = session.request_mcp_status() {
        pending.await.unwrap();
    }
    let next = tokio::time::timeout(Duration::from_secs(3), session.next_event())
        .await
        .expect("grace did not end the event stream");
    assert!(next.is_none(), "a prompt ran after Stop: {next:?}");
    assert!(matches!(send, Err(SessionError::Exited)));
    assert_eq!(sent(directory.path(), "turn/start").len(), 1);
    session.stop().await.unwrap();
}

/// Sends a prompt to the fake session and waits for its classified grace outcome.
async fn await_grace_result(session: &mut impl Session) {
    session.send_user_message("hello").await.unwrap();
    let failure = next_matching(session, |event| matches!(event, Event::Failure(_))).await;
    assert!(matches!(failure, Event::Failure(failure)
        if failure.kind == ensemblr_harness::FailureKind::InvalidRequest
        && failure.text.as_deref() == Some("request failed")));
    assert!(matches!(session.next_event().await, Some(Event::Result(result)) if result.is_error));
}

/// Confirms the start lookup and each user-origin goal mutation through the Session API.
#[tokio::test]
async fn native_goal_can_be_set_paused_resumed_and_cleared() {
    let directory = tempfile::tempdir().unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let settings = SpawnSettings::new(directory.path());
    let mut session = backend
        .start(&settings, SessionStart::new_session())
        .await
        .unwrap();
    assert_eq!(session.capabilities().goal, GoalCapability::Native);
    assert!(matches!(
        next_matching(&mut session, |event| matches!(event, Event::Goal(_))).await,
        Event::Goal(None)
    ));

    for (change, status) in [
        (
            GoalChange::Set {
                objective: "ship".to_owned(),
                token_budget: Some(42),
            },
            GoalStatus::Active,
        ),
        (GoalChange::Pause, GoalStatus::Paused),
        (GoalChange::Resume, GoalStatus::Active),
    ] {
        session.change_goal(change).await.unwrap();
        let event = next_matching(&mut session, |event| matches!(event, Event::Goal(_))).await;
        assert!(
            matches!(event, Event::Goal(Some(goal)) if goal.objective == "ship" && goal.status == status)
        );
    }
    session.change_goal(GoalChange::Clear).await.unwrap();
    assert!(matches!(
        next_matching(&mut session, |event| matches!(event, Event::Goal(_))).await,
        Event::Goal(None)
    ));
    assert_eq!(
        sent(directory.path(), "thread/goal/get"),
        [json!({"threadId": THREAD})]
    );
    assert_eq!(
        sent(directory.path(), "thread/goal/set"),
        [
            json!({"threadId": THREAD, "origin": "user", "objective": "ship", "tokenBudget": 42}),
            json!({"threadId": THREAD, "origin": "user", "status": "paused"}),
            json!({"threadId": THREAD, "origin": "user", "status": "active"}),
        ]
    );
    assert_eq!(
        sent(directory.path(), "thread/goal/clear"),
        [json!({"threadId": THREAD, "origin": "user"})]
    );
    session.stop().await.unwrap();
}

/// Checks complete pages, a wrapped sanitized tail and a stop raced by the actual exit.
#[tokio::test]
async fn resumed_terminals_keep_full_pages_and_the_exit_that_raced_stop() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("terminals"), "").unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::Resume(THREAD.parse().unwrap()),
        )
        .await
        .unwrap();
    assert!(!session.refusal_reaches_model());
    let snapshot = |event: &Event| matches!(event, Event::Background(Background::Snapshot(_)));
    assert!(matches!(next_matching(&mut session, snapshot).await,
        Event::Background(Background::Snapshot(tasks))
            if tasks.iter().map(|task| task.id.as_str()).collect::<Vec<_>>() == ["1", "2"]
    ));
    let tail = session
        .request_background_output("1")
        .unwrap()
        .await
        .unwrap();
    assert_eq!(tail.total_bytes, 8207);
    assert_eq!(tail.text, format!("{}é", "x".repeat(8190)));
    assert!(tail.truncated);
    assert!(session.stop_background("some-subagent").await.is_err());
    session.stop_background("1").await.unwrap();
    let ended = next_matching(&mut session, |event| {
        matches!(event, Event::Background(Background::Ended(_)))
    })
    .await;
    assert!(matches!(ended, Event::Background(Background::Ended(end))
        if end.id == "1" && end.outcome == BackgroundOutcome::Completed
            && end.summary.is_empty() && end.exit_code == Some(0)
            && end.output.as_ref() == Some(&tail)));
    assert!(matches!(next_matching(&mut session, snapshot).await,
        Event::Background(Background::Snapshot(tasks)) if tasks.len() == 1 && tasks[0].id == "2"));
    assert_eq!(
        session
            .request_background_output("1")
            .unwrap()
            .await
            .unwrap(),
        tail
    );
    session.stop_background("1").await.unwrap();
    assert_eq!(
        sent(directory.path(), "thread/backgroundTerminals/terminate"),
        [json!({
            "threadId": THREAD, "processId": "1"
        })]
    );
    let pages = sent(directory.path(), "thread/backgroundTerminals/list");
    assert_eq!(
        pages
            .iter()
            .map(|page| page["cursor"].as_str())
            .collect::<Vec<_>>(),
        [None, Some("next"), None, Some("next")]
    );
    fs::remove_file(directory.path().join("terminals")).unwrap();
    assert!(matches!(next_matching(&mut session, snapshot).await,
        Event::Background(Background::Snapshot(tasks)) if tasks.is_empty()));
    let ended = next_matching(&mut session, |event| {
        matches!(event, Event::Background(Background::Ended(_)))
    })
    .await;
    assert!(matches!(ended, Event::Background(Background::Ended(end))
        if end.id == "2" && end.outcome == BackgroundOutcome::Other("ended".to_owned())
            && end.summary.is_empty() && end.exit_code.is_none()
            && end.output == Some(ensemblr_harness::BackgroundOutput::default())));
    session.stop().await.unwrap();
}

/// Preserves the exit outcome when the terminal disappears from the list before Codex reports it.
#[tokio::test]
async fn a_stop_keeps_the_exit_even_if_the_list_drops_the_terminal_first() {
    let directory = tempfile::tempdir().unwrap();
    for flag in ["terminals", "late-exit"] {
        fs::write(directory.path().join(flag), "").unwrap();
    }
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::Resume(THREAD.parse().unwrap()),
        )
        .await
        .unwrap();
    let snapshot = |event: &Event| matches!(event, Event::Background(Background::Snapshot(_)));
    assert!(matches!(next_matching(&mut session, snapshot).await,
        Event::Background(Background::Snapshot(tasks)) if tasks.len() == 2));
    session.stop_background("1").await.unwrap();
    assert!(matches!(next_matching(&mut session, snapshot).await,
        Event::Background(Background::Snapshot(tasks)) if tasks.len() == 1 && tasks[0].id == "2"));
    let ended = next_matching(&mut session, |event| {
        matches!(event, Event::Background(Background::Ended(_)))
    })
    .await;
    assert!(matches!(ended, Event::Background(Background::Ended(end))
        if end.id == "1" && end.outcome == BackgroundOutcome::Completed));
    session.stop().await.unwrap();
}

/// Checks that an older server disables only the capabilities covered by the missing RPCs.
#[tokio::test]
async fn method_not_found_disables_activity_for_the_session() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("legacy"), "").unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::Resume(THREAD.parse().unwrap()),
        )
        .await
        .unwrap();
    assert_eq!(session.capabilities().goal, GoalCapability::None);
    assert!(session.change_goal(GoalChange::Clear).await.is_err());
    assert_eq!(
        sent(directory.path(), "thread/goal/clear"),
        [] as [Value; 0]
    );
    assert!(
        matches!(next_matching(&mut session, |event| matches!(event, Event::Background(_))).await,
        Event::Background(Background::Snapshot(tasks)) if tasks.is_empty())
    );
    let capabilities = session.capabilities();
    assert!(!capabilities.read_output);
    assert!(!capabilities.stop_background);
    assert!(capabilities.interrupt_spares_background);
    session.stop().await.unwrap();
}

/// Checks that an already received completion supplies the classification even after grace expires.
#[tokio::test]
async fn deadline_prefers_a_received_completion() {
    let directory = tempfile::tempdir().unwrap();
    let backend = CodexBackend::new(fake_codex(directory.path()));
    let mut session = backend
        .start(
            &SpawnSettings::new(directory.path()),
            SessionStart::new_session(),
        )
        .await
        .unwrap();
    let (frames, incoming) = tokio::sync::mpsc::unbounded_channel();
    session.incoming = incoming;

    tokio::time::pause();
    for attempt in 0..16 {
        let id = format!("t{attempt}");
        for frame in [
            json!({"method":"turn/started","params":{"threadId":THREAD,"turn":{"id":id}}}),
            json!({"method":"error","params":{"threadId":THREAD,"turnId":id,
                "willRetry":false,"error":{"message":"request failed"}}}),
        ] {
            let outputs = session
                .translator
                .incoming(crate::wire::parse(&frame.to_string()).unwrap());
            session.deliver(outputs).unwrap();
        }
        let deadline = session.translator.final_error_deadline().unwrap();
        tokio::time::advance(deadline - tokio::time::Instant::now() + Duration::from_millis(1))
            .await;
        for frame in [
            json!({"method":"configWarning","params":{"summary":"A warning before completion"}}),
            json!({"method":"turn/completed","params":{"threadId":THREAD,
                "turn":{"id":id,"status":"failed","error":{"message":"context full",
                    "codexErrorInfo":"contextWindowExceeded"}}}}),
        ] {
            frames
                .send(crate::wire::parse(&frame.to_string()).unwrap())
                .unwrap();
        }
        let event = next_matching(&mut session, |event| matches!(event, Event::Failure(_))).await;
        assert!(
            matches!(&event, Event::Failure(failure)
            if failure.kind == ensemblr_harness::FailureKind::ContextFull
            && failure.text.as_deref() == Some("request failed\n\ncontext full")),
            "{event:?}"
        );
        assert!(
            matches!(session.next_event().await, Some(Event::Result(result)) if result.is_error)
        );
    }
    tokio::time::resume();
    session.stop().await.unwrap();
}

#[tokio::test]
async fn a_session_that_checks_every_command_fails_to_start_without_codexs_version() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(directory.path().join("no-version"), "").unwrap();
    let settings = SpawnSettings {
        gate_tool_calls: true,
        gate_fails_closed: true,
        ..SpawnSettings::new(directory.path())
    };

    let failure = CodexBackend::new(fake_codex(directory.path()))
        .start(&settings, SessionStart::new_session())
        .await
        .map(drop);

    let Err(StartError::Handshake(SessionError::Refused(why))) = failure else {
        panic!("not a refusal: {failure:?}");
    };
    assert!(why.contains("version"), "{why}");
}
