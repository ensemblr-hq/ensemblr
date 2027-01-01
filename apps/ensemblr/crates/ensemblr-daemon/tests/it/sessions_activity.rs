//! Activity requests against local Claude Code and Codex protocol fixtures.

#![expect(
    clippy::unwrap_used,
    reason = "fixture helpers fail the test on setup errors"
)]

mod codex_mcp;
mod stop_holds;

mod clear;
mod moves;
mod plan_calls;

use crate::support::PATIENCE;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::support::{Fixture, add_project, create, new_workspace};
use ensemblr_core::followup::{Disposition, SendHow};
use ensemblr_core::message::{Message, PromptId, TakeId};
use ensemblr_core::timeline::{BackgroundPhase, EntryKind, KeptRun, TimelineEntry};
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_daemon::testing::InProcess;
use ensemblr_harness::{BackgroundOutcome, BackgroundOutput};
use ensemblr_protocol::{
    AgentFailure, Failure, GoalChange, NewSession, Request, Response, SessionState, SourceRequest,
    Taken,
};

const CODEX: &str = r#"#!/bin/sh
case "$1" in
  --version) echo 'codex-cli 0.166.0'; exit 0 ;;
  login) exit 0 ;;
  features) echo 'memories stable true'; exit 0 ;;
esac
here=$(dirname "$0")
while IFS= read -r line; do
    case "$line" in
        *'"id":"fixture-approval"'*)
            printf '%s\n' "$line" >"$here/mcp-answer-writing"
            mv "$here/mcp-answer-writing" "$here/mcp-answer"
            continue ;;
    esac
    id=$(printf '%s' "$line" | sed -n 's/^{"id":\([0-9][0-9]*\),"method":.*/\1/p')
    [ -n "$id" ] || continue
    case "$line" in
        *'"method":"thread/goal/set"'*)
            printf '{"id":%s,"error":{"code":-32600,"message":"the goal was refused"}}\n' "$id"
            continue ;;
        *'"method":"account/read"'*) result='{"account":{"type":"chatgpt"}}' ;;
        *'"method":"config/read"'*) result='{"config":{}}' ;;
        *'"method":"thread/start"'*)
            printf '%s\n' "$line" >"$here/mcp-thread"
            result='{"thread":{"id":"01a15d9e-0000-7000-8000-000000000001","turns":[]},"model":"gpt-sol","approvalsReviewer":"user"}' ;;
        *'"method":"turn/start"'*) result='{"turn":{"id":"t2"}}' ;;
        *'"method":"turn/steer"'*) result='{"turnId":"t2"}' ;;
        *'"method":"thread/goal/get"'*) result='{"goal":null}' ;;
        *'"method":"hooks/list"'*) result='{"data":[{"hooks":[{"key":"/<session-flags>/config.toml:pre_tool_use:0:0","enabled":true,"trustStatus":"trusted","matcher":"^(Bash|mcp__.*)$"}]}]}' ;;
        *'"method":"mcpServerStatus/list"'*) result='{"data":[{"name":"ensemblr","runtimeStatus":"connected"}]}' ;;
        *) result='{"data":[]}' ;;
    esac
    printf '{"id":%s,"result":%s}\n' "$id" "$result"
    case "$line" in
        *'"method":"turn/start"'*)
            printf '%s\n' '{"method":"turn/started","params":{"threadId":"01a15d9e-0000-7000-8000-000000000001","turn":{"id":"t2"}}}'
            touch "$here/mcp-turn" ;;
        *'"method":"turn/steer"'*'fixture sends MCP approval'*)
            cat "$here/mcp-approval" ;;
    esac
done
"#;

/// A fake `claude`. Its main loop and its background shell share stdout, so
/// each frame goes out whole in one `printf`. Otherwise two can mix on a line.
const CLAUDE: &str = r#"#!/bin/sh
case "$1" in
  --version) echo '2.1.332'; exit 0 ;;
  --help) exit 0 ;;
  auth) echo '{"loggedIn":true}'; exit 0 ;;
esac
here=$(dirname "$0")
initialized=0
result='{"type":"result","subtype":"success","is_error":false,"local_command":"goal","result":"","duration_ms":1,"num_turns":1,"usage":{}}'
failed='{"type":"result","subtype":"error_during_execution","is_error":true,"result":"","duration_ms":1,"num_turns":1,"usage":{}}'
if [ -n "$ENSEMBLR_CONTROL_TOKEN" ]; then
    printf '%s\n%s\n' "$ENSEMBLR_CONTROL_URL" "$ENSEMBLR_CONTROL_TOKEN" >"$here/control-writing"
    mv "$here/control-writing" "$here/control"
fi
# Ends the Clear turn: prints its result, a failed one when $here/fail-clear is
# there, then the output of the Clear.
# Arguments: none. Reads $here, $result and $failed.
# Exit code: that of printf.
clear_ends() {
    end=$result
    if [ -f "$here/fail-clear" ]; then end=$failed; fi
    printf '%s\n%s\n' "$end" '{"type":"system","subtype":"local_command_output","content":"Goal cleared"}'
}
while IFS= read -r line; do
    refresh=0
    case "$line" in
        *'"subtype":"get_task_output"'*)
            printf '%s\n' "$line" >>"$here/reads"
            id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
            (
                while [ ! -f "$here/release-output" ]; do sleep 0.02; done
                printf '{"type":"control_response","response":{"request_id":"%s","subtype":"success","response":{"output":"ready","total_bytes":5,"truncated":false}}}\n' "$id"
            ) &
            continue ;;
        *'"subtype":"initialize"'*)
            reply='{"commands":[{"name":"goal"}]}'
            refresh=$initialized
            initialized=1 ;;
        *'"subtype":"mcp_status"'*) reply='{"mcpServers":[{"name":"ensemblr","status":"connected"}]}' ;;
        *'"subtype":"interrupt"'*)
            printf '%s\n' "$line" >>"$here/interrupts"
            reply='{}'
            if [ -f "$here/forget-goal" ]; then
                printf '%s\n' '{"type":"system","subtype":"init","session_id":"s","slash_commands":[]}' \
                    '{"type":"system","subtype":"commands_changed","commands":[]}'
            fi
            (
                while [ ! -f "$here/release-interrupt" ]; do sleep 0.02; done
                if [ ! -f "$here/exit-on-interrupt" ]; then printf '%s\n' "$result"; fi
            ) &
            if [ -f "$here/exit-on-interrupt" ]; then
                id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
                printf '{"type":"control_response","response":{"request_id":"%s","subtype":"success","response":{}}}\n' "$id"
                wait
                exit 0
            fi ;;
        *'"subtype":"background_tasks"'*)
            printf '%s\n' "$line" >>"$here/moves"
            if [ -f "$here/refuse-move" ]; then
                id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
                printf '{"type":"control_response","response":{"request_id":"%s","subtype":"error","error":"not now"}}\n' "$id"
                continue
            fi
            if [ -f "$here/moved-events" ]; then
                cat "$here/moved-events"
                reply='{"backgrounded":true}'
            else
                reply='{"backgrounded":false}'
            fi ;;
        *'"subtype":"stop_task"'*)
            echo stop >>"$here/stops"
            if [ -f "$here/timeout-stop" ]; then
                rm "$here/timeout-stop"
                continue
            fi
            reply='{}'
            printf '%s\n' '{"type":"system","subtype":"task_notification","task_id":"shell","run_id":"1","status":"stopped"}' ;;
        *'"/goal clear"'*)
            echo clear >>"$here/clears"
            touch "$here/cleared"
            if [ -f "$here/hold-clear" ]; then
                (
                    while [ ! -f "$here/release-clear" ]; do sleep 0.02; done
                    clear_ends
                ) &
            else
                clear_ends
            fi
            continue ;;
        *'"request_id":"fixture-plan"'*)
            if [ ! -f "$here/hold-planning-turn" ]; then printf '%s\n' "$result"; fi
            touch "$here/plan-submitted"
            continue ;;
        *'"type":"user"'*)
            printf '%s\n' '{"type":"system","subtype":"init","session_id":"s","slash_commands":["goal"]}'
            if [ -f "$here/plan-test" ]; then
                printf '%s\n' '{"type":"control_request","request_id":"fixture-plan","request":{"subtype":"can_use_tool","tool_name":"ExitPlanMode","input":{"plan":"Review this plan"},"tool_use_id":"fixture-plan"}}'
                continue
            fi
            printf '%s\n' '{"type":"system","subtype":"task_started","task_id":"shell","run_id":"1","task_type":"local_bash","description":"Shell","is_backgrounded":true}'
            if [ -f "$here/activity-test" ]; then
                (
                    while [ ! -f "$here/activity-events" ]; do sleep 0.02; done
                    while IFS= read -r event || [ -n "$event" ]; do
                        printf '%s\n' "$event"
                    done <"$here/activity-events"
                ) &
            fi
            if [ -f "$here/end-turns" ]; then printf '%s\n' "$result"; fi
            continue ;;
        *) reply='{}' ;;
    esac
    id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
    [ -n "$id" ] || continue
    printf '{"type":"control_response","response":{"request_id":"%s","subtype":"success","response":%s}}\n' "$id" "$reply"
    if [ "$refresh" -eq 1 ]; then
        echo refresh >>"$here/refreshes"
        printf '%s\n' '{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"shell","run_id":"1","task_type":"local_bash","description":"Shell"}]}'
    fi
done
"#;

/// Installs one fixture Harness and opens a Workspace for the activity requests.
pub(crate) async fn world(name: &str, script: &str) -> (Fixture, InProcess, WorkspaceId) {
    let fixture = Fixture::new();
    let bin = fixture.temp.path().join("bin");
    let program = bin.join(name);
    fs::write(&program, script).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let config_path = fixture.places.config_file();
    fs::create_dir_all(config_path.parent().unwrap()).unwrap();
    let config = serde_json::json!({
        "schemaVersion": 1,
        "repositoryDefaults": {
            "claudeExecutablePath": bin.join("claude"),
            "codexExecutablePath": bin.join("codex"),
            "piExecutablePath": bin.join("pi"),
            "museExecutablePath": bin.join("muse"),
        }
    });
    fs::write(config_path, config.to_string()).unwrap();
    let daemon = InProcess::open(ensemblr_daemon::Config {
        harnesses: true,
        ..fixture.config()
    })
    .unwrap();
    let project = add_project(&daemon, &fixture.root).await;
    let (workspace, _) = create(
        &daemon,
        new_workspace(project.id, SourceRequest::DefaultBranch),
    )
    .await
    .unwrap();
    (fixture, daemon, workspace.id)
}

/// Starts a Session in `workspace` on `model` with the given first prompt.
pub(crate) async fn start(
    daemon: &InProcess,
    workspace: WorkspaceId,
    model: &str,
    prompt: &str,
) -> ensemblr_protocol::SessionSummary {
    let response = daemon
        .request(Request::StartSession(NewSession {
            id: None,
            workspace,
            model: Some(model.to_owned()),
            thinking: None,
            prompt: Some(Message::text(prompt)),
            prompt_id: None,
            modes: None,
            linked: Vec::new(),
            worktree: None,
        }))
        .await
        .unwrap();
    let Response::SessionStarted { summary } = response else {
        panic!("{response:?}")
    };
    summary
}

/// A `claude` running `script` with the `markers` files beside it: the
/// fixture, its daemon, the program's folder and a Session whose first turn
/// runs.
async fn running(script: &str, markers: &[&str]) -> (Fixture, InProcess, PathBuf, SessionId) {
    let (fixture, daemon, workspace) = world("claude", script).await;
    let bin = fixture.temp.path().join("bin");
    for marker in markers {
        fs::write(bin.join(marker), "").unwrap();
    }
    let session = start(&daemon, workspace, "claude-code/opus", "work")
        .await
        .id;
    (fixture, daemon, bin, session)
}

/// Waits for the fixture's request marker at `path`.
async fn marked(path: &Path) {
    tokio::time::timeout(PATIENCE, async {
        while !path.is_file() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

/// Reads the latest entries for `session` through the public timeline request.
pub(crate) async fn entries(daemon: &InProcess, session: SessionId) -> Vec<TimelineEntry> {
    let response = daemon
        .request(Request::ReadTimeline {
            session,
            before: None,
            after: None,
            limit: 20,
        })
        .await
        .unwrap();
    let Response::Timeline { page } = response else {
        panic!("{response:?}")
    };
    page.entries
}

/// Returns the visible run token for the fixture shell, waiting for the named run.
async fn shell_run(daemon: &InProcess, session: SessionId, description: &str) -> String {
    tokio::time::timeout(PATIENCE, async {
        loop {
            if let Some(activity) = daemon.session_activity(session)
                && let Some(row) = activity
                    .background
                    .iter()
                    .find(|row| row.task.id == "shell" && row.task.description == description)
            {
                return row.run.clone();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap()
}

/// Waits for the output the fixture writes right behind a Clear's result, so
/// the Clear's turn is over for `session` when this returns.
async fn clear_over(daemon: &InProcess, session: SessionId) {
    tokio::time::timeout(PATIENCE, async {
        while !entries(daemon, session).await.iter().any(|entry| {
            matches!(&entry.kind,
                EntryKind::CommandOutput { markdown, .. } if markdown == "Goal cleared")
        }) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

/// A new Codex Session with a local-only first command reaches Idle without a turn.
#[tokio::test]
async fn a_first_bare_codex_goal_lookup_settles_to_idle() {
    let (_fixture, daemon, workspace) = world("codex", CODEX).await;
    let summary = start(&daemon, workspace, "codex/gpt-sol", "/goal").await;
    assert_eq!(summary.state, SessionState::Idle);
    assert!(
        entries(&daemon, summary.id)
            .await
            .iter()
            .any(|entry| matches!(&entry.kind,
                EntryKind::CommandOutput { markdown, .. } if markdown == "No goal is set."
            ))
    );
    daemon.close();
}

/// Sends a Clear through the public daemon request and returns its outcome.
async fn clear_goal(daemon: &InProcess, session: SessionId) -> Result<Response, Failure> {
    daemon
        .request(Request::ChangeGoal {
            session,
            change: GoalChange::Clear,
        })
        .await
}

/// A refused queued goal keeps its row and parks the next message.
#[tokio::test]
async fn a_refused_codex_goal_keeps_its_place_in_the_queue() {
    let (_fixture, daemon, workspace) = world("codex", CODEX).await;
    let session = start(&daemon, workspace, "codex/gpt-sol", "/goal").await.id;
    daemon
        .request(Request::EditQueue {
            session,
            queue: vec![Message::text("/goal ship"), Message::text("next")],
            prompt_ids: Vec::new(),
            base: Vec::new(),
        })
        .await
        .unwrap();
    daemon
        .request(Request::ResumeQueue { session })
        .await
        .unwrap();
    daemon.request(Request::MarkRead { session }).await.unwrap();
    assert!(
        matches!(daemon.request(Request::ReopenSession { session }).await.unwrap(), Response::Session { summary } if summary.queued == 2)
    );
    assert!(!entries(&daemon, session).await.iter().any(|entry| matches!(
        &entry.kind, EntryKind::UserPrompt { text, .. } if text == "/goal ship" || text == "next"
    )));
    daemon.close();
}

/// Composer, explicit, and deferred Claude Clear all work during plan review.
#[tokio::test]
async fn claude_clear_works_with_a_pending_plan() {
    use ensemblr_core::{followup::SendHow, modes::SessionModes};
    for (composer, running) in [(true, false), (false, false), (false, true)] {
        let (fixture, daemon, workspace) = world("claude", CLAUDE).await;
        let bin = fixture.temp.path().join("bin");
        fs::write(bin.join("plan-test"), "").unwrap();
        if running {
            fs::write(bin.join("hold-planning-turn"), "").unwrap();
        }
        let response = daemon
            .request(Request::StartSession(NewSession {
                id: None,
                workspace,
                model: Some("claude-code/opus".into()),
                thinking: None,
                prompt: Some(Message::text("plan first")),
                prompt_id: None,
                modes: Some(SessionModes {
                    plan: true,
                    ..SessionModes::OFF
                }),
                linked: Vec::new(),
                worktree: None,
            }))
            .await
            .unwrap();
        let Response::SessionStarted { summary } = response else {
            panic!("{response:?}");
        };
        let session = summary.id;
        marked(&bin.join("plan-submitted")).await;
        if !running {
            tokio::time::timeout(PATIENCE, async {
                loop {
                    let state = daemon.request(Request::ReopenSession { session }).await.unwrap();
                    if matches!(state, Response::Session { summary } if summary.state == SessionState::AwaitingPlanReview) {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }).await.unwrap();
        }
        let result = {
            let reply = async {
                if composer {
                    daemon
                        .request(Request::SendMessage {
                            session,
                            message: Message::text("/goal clear"),
                            how: SendHow::Auto,
                            prompt_id: None,
                        })
                        .await
                } else {
                    clear_goal(&daemon, session).await
                }
            };
            let mut reply = std::pin::pin!(reply);
            if running {
                let interrupts = bin.join("interrupts");
                tokio::select! {
                    () = marked(&interrupts) => {},
                    result = &mut reply => panic!("deferred clear answered before its turn stopped: {result:?}"),
                }
                fs::write(bin.join("release-interrupt"), "").unwrap();
            }
            tokio::time::timeout(PATIENCE, reply).await.unwrap()
        };
        assert!(
            matches!(result, Ok(Response::Sent { .. } | Response::Done)),
            "{result:?}"
        );
        marked(&bin.join("cleared")).await;
        assert_eq!(fs::read_to_string(bin.join("clears")).unwrap(), "clear\n");
        daemon.close();
    }
}

/// Sends `text` to `session` through `daemon` as `id`, following `how`, and
/// returns the daemon's answer.
async fn send_as(
    daemon: &InProcess,
    session: SessionId,
    (text, how): (&str, SendHow),
    id: PromptId,
) -> Result<Response, Failure> {
    daemon
        .request(Request::SendMessage {
            session,
            message: Message::text(text),
            how,
            prompt_id: Some(id),
        })
        .await
}

/// How often the fixture in `bin` was told to interrupt.
fn interrupts(bin: &Path) -> usize {
    fs::read_to_string(bin.join("interrupts")).map_or(0, |told| told.lines().count())
}

/// A Clear under the prompt id of a message taken back to edit is refused, and
/// the running turn goes on.
#[tokio::test]
async fn claude_clear_under_a_taken_prompt_id_is_refused() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["release-interrupt"]).await;
    shell_run(&daemon, session, "Shell").await;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    send_as(&daemon, session, ("later", SendHow::Queue), id)
        .await
        .unwrap();
    let take = TakeId::from_uuid(uuid::Uuid::now_v7());
    let answer = daemon
        .request(Request::TakeQueued {
            session,
            prompt_id: id,
            take,
        })
        .await;
    let message = Message::text("later");
    let taken = Taken::You { message };
    assert_eq!(answer, Ok(Response::TakenQueued { taken }));

    let sent = send_as(&daemon, session, ("/goal clear", SendHow::Auto), id).await;

    let taken = AgentFailure::QueuedMessageTaken { session };
    assert_eq!(sent, Err(Failure::Agent(taken)));
    assert_eq!(interrupts(&bin), 0);
    daemon.close();
}

/// A Clear sent again during a later turn, its answer lost, answers again
/// without a second interrupt or a second Clear.
#[tokio::test]
async fn claude_clear_sent_again_under_its_id_runs_once() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["release-interrupt"]).await;
    shell_run(&daemon, session, "Shell").await;
    let id = PromptId::from_uuid(uuid::Uuid::now_v7());
    let clear = || send_as(&daemon, session, ("/goal clear", SendHow::Auto), id);
    let started = Ok(Response::Sent {
        disposition: Disposition::Start,
    });
    assert_eq!(clear().await, started);
    clear_over(&daemon, session).await;
    let next = PromptId::from_uuid(uuid::Uuid::now_v7());
    let more = send_as(&daemon, session, ("more work", SendHow::Auto), next).await;
    assert_eq!(more, started);

    assert_eq!(clear().await, started);

    assert_eq!(interrupts(&bin), 1);
    assert_eq!(fs::read_to_string(bin.join("clears")).unwrap(), "clear\n");
    daemon.close();
}

/// A Clear reply waits for dispatch and returns the typed failure on Harness exit.
#[tokio::test]
async fn claude_clear_waits_for_result_or_harness_exit() {
    for exit in [false, true] {
        let (fixture, daemon, workspace) = world("claude", CLAUDE).await;
        let bin = fixture.temp.path().join("bin");
        if exit {
            fs::write(bin.join("exit-on-interrupt"), "").unwrap();
        }
        let session = start(&daemon, workspace, "claude-code/opus", "work")
            .await
            .id;
        tokio::time::timeout(PATIENCE, async {
            loop {
                let state = daemon.request(Request::ReopenSession { session }).await.unwrap();
                if matches!(state, Response::Session { summary } if summary.state == SessionState::Running) {
                    break;
                }
                tokio::task::yield_now().await;
            }
        }).await.unwrap();
        let ids = [
            PromptId::from_uuid(uuid::Uuid::now_v7()),
            PromptId::from_uuid(uuid::Uuid::now_v7()),
        ];
        let result = {
            let interrupts = bin.join("interrupts");
            let mut clear = std::pin::pin!(clear_goal(&daemon, session));
            tokio::select! {
                () = marked(&interrupts) => {},
                result = &mut clear => panic!("clear returned before the turn finished: {result:?}"),
            }
            let send = |id| {
                daemon.request(Request::SendMessage {
                    session,
                    message: Message::text("/goal clear"),
                    how: SendHow::Auto,
                    prompt_id: Some(id),
                })
            };
            let mut replies =
                std::pin::pin!(async { tokio::join!(clear, send(ids[0]), send(ids[1])) });
            assert!(
                tokio::time::timeout(Duration::from_millis(100), &mut replies)
                    .await
                    .is_err()
            );
            assert!(!bin.join("clears").exists());
            fs::write(bin.join("release-interrupt"), "").unwrap();
            tokio::time::timeout(PATIENCE, replies).await.unwrap()
        };
        if exit {
            assert_eq!(result.0, Err(Failure::SessionNotRunning { session }));
            assert_eq!(result.1, result.0);
            assert_eq!(result.2, result.0);
            assert!(!bin.join("clears").exists());
        } else {
            assert_eq!(result.0, Ok(Response::Done));
            assert!(matches!(result.1, Ok(Response::Sent { .. })));
            assert!(matches!(result.2, Ok(Response::Sent { .. })));
            marked(&bin.join("cleared")).await;
            assert_eq!(fs::read_to_string(bin.join("clears")).unwrap(), "clear\n");
            assert_eq!(
                fs::read_to_string(bin.join("interrupts"))
                    .unwrap()
                    .lines()
                    .count(),
                1
            );
            let recorded = entries(&daemon, session).await;
            for id in ids {
                assert_eq!(recorded.iter().filter(|entry| matches!(&entry.kind,
                    EntryKind::UserPrompt { prompt_id: Some(prompt_id), .. } if *prompt_id == id
                )).count(), 1);
            }
        }
        daemon.close();
    }
}

/// A stalled output RPC leaves the actor free to process Stop and coalesces
/// duplicate reads. The end the Stop brings reads the output once more, since
/// the user's read may have been answered before the task's last words.
#[tokio::test]
async fn claude_output_does_not_block_a_stop() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &[]).await;
    let run = shell_run(&daemon, session, "Shell").await;
    let read = || {
        daemon.request(Request::ReadBackgroundOutput {
            session,
            task: "shell".into(),
            run: run.clone(),
        })
    };
    let reads = async { tokio::join!(Box::pin(read()), Box::pin(read())) };
    let stop = async {
        marked(&bin.join("reads")).await;
        let result = daemon
            .request(Request::StopBackground {
                session,
                task: "shell".into(),
                run: run.clone(),
            })
            .await;
        assert_eq!(result, Ok(Response::Done));
        assert_eq!(fs::read_to_string(bin.join("stops")).unwrap(), "stop\n");
        fs::write(bin.join("release-output"), "").unwrap();
    };

    let concurrent = Box::pin(async { tokio::join!(reads, stop) });
    let ((first, second), ()) = tokio::time::timeout(PATIENCE, concurrent).await.unwrap();
    assert_eq!(first, second);
    assert!(matches!(first, Ok(Response::BackgroundOutput(tail)) if tail.text == "ready"));
    ended(&daemon, session, "shell").await;
    assert_eq!(
        fs::read_to_string(bin.join("reads"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    daemon.close();
}

/// A missed stop reply requests fresh membership and never retries the stop itself.
#[tokio::test]
async fn claude_refreshes_membership_after_an_uncertain_stop() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &[]).await;
    let run = shell_run(&daemon, session, "Shell").await;
    fs::write(bin.join("timeout-stop"), "").unwrap();
    let stop = || {
        daemon.request(Request::StopBackground {
            session,
            task: "shell".into(),
            run: run.clone(),
        })
    };
    assert_eq!(stop().await, Ok(Response::Done));
    marked(&bin.join("refreshes")).await;
    assert_eq!(fs::read_to_string(bin.join("stops")).unwrap(), "stop\n");
    daemon.close();
}

/// A replaced run accepts neither a stale Stop nor a stale output request.
#[tokio::test]
async fn an_old_click_cannot_reach_a_replacement_run() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["activity-test"]).await;
    let old = shell_run(&daemon, session, "Shell").await;
    fs::write(bin.join("activity-staged"), r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"shell","run_id":"2","task_type":"local_bash","description":"Replacement"}]}"#).unwrap();
    fs::rename(bin.join("activity-staged"), bin.join("activity-events")).unwrap();
    let current = shell_run(&daemon, session, "Replacement").await;
    assert_ne!(old, current);
    let activity = daemon.session_activity(session).unwrap();
    let replacement = activity
        .background
        .iter()
        .find(|row| row.run == current)
        .unwrap();
    assert_eq!(replacement.task.started_at, None);
    let recorded = entries(&daemon, session).await;
    assert!(recorded.iter().any(|entry| matches!(
        &entry.kind, EntryKind::Background { run: Some(run), .. } if run == &old
    )));
    assert!(recorded.iter().any(|entry| matches!(
        &entry.kind, EntryKind::Background { run: Some(run), .. } if run == &current
    )));
    for (run, expected) in [
        (old.clone(), Err(Failure::BackgroundRunGone)),
        (current.clone(), Ok(())),
    ] {
        if expected.is_ok() {
            fs::write(bin.join("release-output"), "").unwrap();
        }
        let result = daemon
            .request(Request::ReadBackgroundOutput {
                session,
                task: "shell".into(),
                run,
            })
            .await;
        assert_eq!(result.map(|_| ()), expected);
    }
    assert_eq!(
        daemon
            .request(Request::StopBackground {
                session,
                task: "shell".into(),
                run: old
            })
            .await,
        Ok(Response::Done)
    );
    assert!(!bin.join("stops").exists());
    assert_eq!(
        daemon
            .request(Request::StopBackground {
                session,
                task: "shell".into(),
                run: current
            })
            .await,
        Ok(Response::Done)
    );
    assert!(bin.join("stops").exists());
    daemon.close();
}

/// An undecodable replacement closes the old run's timeline when its Stop arrives.
#[tokio::test]
async fn stop_retires_the_old_run_after_an_undecodable_replacement() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["activity-test"]).await;
    let run = shell_run(&daemon, session, "Shell").await;
    let frames = concat!(
        r#"{"type":"system","subtype":"task_started","task_id":"shell","run_id":"2","task_type":"local_bash","description":[],"is_backgrounded":true}"#,
        "\n",
        r#"{"type":"system","subtype":"task_started","task_id":"marker","run_id":"1","task_type":"local_bash","description":"Marker","is_backgrounded":true}"#,
    );
    fs::write(bin.join("activity-staged"), frames).unwrap();
    fs::rename(bin.join("activity-staged"), bin.join("activity-events")).unwrap();
    tokio::time::timeout(PATIENCE, async {
        loop {
            if daemon.session_activity(session).is_some_and(|activity| {
                activity
                    .background
                    .iter()
                    .any(|row| row.task.id == "marker")
            }) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(shell_run(&daemon, session, "Shell").await, run);
    assert_eq!(
        daemon
            .request(Request::StopBackground {
                session,
                task: "shell".into(),
                run: run.clone(),
            })
            .await,
        Ok(Response::Done)
    );
    assert!(!bin.join("stops").exists());
    let activity = daemon.session_activity(session).unwrap();
    assert_eq!(activity.background.len(), 1);
    assert_eq!(activity.background[0].task.id, "marker");
    let recorded = entries(&daemon, session).await;
    let phases: Vec<_> = recorded
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Background {
                id,
                run: Some(token),
                phase,
                ..
            } if id == "shell" && token == &run => Some(phase),
            _ => None,
        })
        .collect();
    let [
        BackgroundPhase::Started,
        BackgroundPhase::Ended {
            outcome: BackgroundOutcome::Other(outcome),
            kept: Some(kept),
            ..
        },
    ] = phases[..]
    else {
        panic!("not one start and one end: {phases:?}");
    };
    assert_eq!(outcome, "replaced");
    assert!(kept.duration_ms.is_some() && kept.output.is_none());
    daemon.close();
}

/// Foreground-only shells leave no background history, while moved shells keep their name.
#[tokio::test]
async fn background_history_starts_when_work_joins_background_membership() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["activity-test"]).await;
    fs::write(bin.join("activity-staged"), concat!(
        r#"{"type":"system","subtype":"task_started","task_id":"fg","task_type":"local_bash","description":"Foreground","is_backgrounded":false}"#, "\n",
        r#"{"type":"system","subtype":"task_notification","task_id":"fg","status":"completed"}"#, "\n",
        r#"{"type":"system","subtype":"task_started","task_id":"fg-agent","task_type":"local_agent","description":"Foreground agent","is_backgrounded":false}"#, "\n",
        r#"{"type":"system","subtype":"task_notification","task_id":"fg-agent","status":"completed"}"#, "\n",
        r#"{"type":"system","subtype":"task_started","task_id":"moved","task_type":"local_bash","description":"Moved shell","is_backgrounded":false}"#, "\n",
        r#"{"type":"system","subtype":"task_updated","task_id":"moved","patch":{"is_backgrounded":true}}"#, "\n",
        r#"{"type":"system","subtype":"task_notification","task_id":"moved","status":"completed"}"#,
    )).unwrap();
    fs::rename(bin.join("activity-staged"), bin.join("activity-events")).unwrap();
    let recorded = tokio::time::timeout(PATIENCE, async {
        loop {
            let recorded = entries(&daemon, session).await;
            if recorded.iter().any(|entry| {
                matches!(&entry.kind, EntryKind::Background {
                id, phase: BackgroundPhase::Ended { .. }, ..
            } if id == "moved")
            }) {
                break recorded;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert!(
        !recorded
            .iter()
            .any(|entry| matches!(&entry.kind, EntryKind::Background { id, .. } if id == "fg" || id == "fg-agent"))
    );
    let titles: Vec<_> = recorded
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Background {
                id, description, ..
            } if id == "moved" => Some(description.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(titles, ["Moved shell", "Moved shell"]);
    let (_, _, kept) = ended(&daemon, session, "moved").await;
    assert_eq!(
        kept.output, None,
        "a read that timed out still ends the task"
    );
    daemon.close();
}

/// Has the fixture in `bin` send `frames`, one on a line.
fn send_frames(bin: &Path, frames: &str) {
    fs::write(bin.join("activity-staged"), frames).unwrap();
    fs::rename(bin.join("activity-staged"), bin.join("activity-events")).unwrap();
}

/// Waits until `session` recorded the end of the task `id`, and returns its
/// outcome, its report and what was kept of it.
async fn ended(
    daemon: &InProcess,
    session: SessionId,
    id: &str,
) -> (BackgroundOutcome, String, KeptRun) {
    tokio::time::timeout(PATIENCE, async {
        loop {
            let found = entries(daemon, session)
                .await
                .into_iter()
                .find_map(|entry| match entry.kind {
                    EntryKind::Background {
                        id: task,
                        phase:
                            BackgroundPhase::Ended {
                                outcome,
                                summary,
                                kept: Some(kept),
                            },
                        ..
                    } if task == id => Some((outcome, summary, *kept)),
                    _ => None,
                });
            if let Some(found) = found {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap()
}

/// How the fixture's shell ends, in Claude Code's words.
const SHELL_FAILED: &str = r#"{"type":"system","subtype":"task_notification","task_id":"shell","run_id":"1","status":"failed","summary":"Background command \"Shell\" failed with exit code 2"}"#;

/// A finished shell's entry holds its exit code, its run time and the output
/// the Harness still had, and holds them after the daemon starts again.
#[tokio::test]
async fn a_finished_task_keeps_its_last_output_after_a_restart() {
    let (fixture, daemon, bin, session) =
        running(CLAUDE, &["activity-test", "release-output"]).await;
    shell_run(&daemon, session, "Shell").await;
    send_frames(&bin, SHELL_FAILED);

    let (outcome, summary, kept) = ended(&daemon, session, "shell").await;

    assert_eq!((outcome, summary.as_str()), (BackgroundOutcome::Failed, ""));
    assert_eq!(kept.exit_code, Some(2));
    assert!(kept.duration_ms.is_some());
    let output = BackgroundOutput {
        text: "ready".to_owned(),
        total_bytes: 5,
        truncated: false,
    };
    assert_eq!(kept.output, Some(output));
    daemon.close();
    let daemon = InProcess::open(ensemblr_daemon::Config {
        harnesses: true,
        ..fixture.config()
    })
    .unwrap();
    assert_eq!(ended(&daemon, session, "shell").await.2, kept);
    daemon.close();
}

/// An end whose output is still being read is recorded without it when the
/// Harness goes first.
#[tokio::test]
async fn an_end_is_recorded_when_the_harness_goes_before_its_output_came() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &["activity-test"]).await;
    shell_run(&daemon, session, "Shell").await;
    send_frames(&bin, SHELL_FAILED);
    marked(&bin.join("reads")).await;

    daemon
        .request(Request::RestartHarness { session })
        .await
        .unwrap();

    let (outcome, _, kept) = ended(&daemon, session, "shell").await;
    assert_eq!(outcome, BackgroundOutcome::Failed);
    assert_eq!((kept.exit_code, kept.output), (Some(2), None));
    daemon.close();
}

/// An end whose output is still being read is recorded without it when the
/// daemon stops first.
#[tokio::test]
async fn an_end_is_recorded_when_the_daemon_stops_before_its_output_came() {
    let (fixture, daemon, bin, session) = running(CLAUDE, &["activity-test"]).await;
    shell_run(&daemon, session, "Shell").await;
    send_frames(&bin, SHELL_FAILED);
    marked(&bin.join("reads")).await;

    daemon.stop().await;

    let daemon = InProcess::open(fixture.config()).unwrap();
    let (outcome, _, kept) = ended(&daemon, session, "shell").await;
    assert_eq!(outcome, BackgroundOutcome::Failed);
    assert_eq!((kept.exit_code, kept.output), (Some(2), None));
    daemon.close();
}

/// The same when the daemon stops while the Session waits for its Harness to
/// answer another request.
#[tokio::test]
async fn an_end_is_recorded_when_the_daemon_stops_during_another_request() {
    let (fixture, daemon, bin, session) = running(CLAUDE, &["activity-test", "timeout-stop"]).await;
    shell_run(&daemon, session, "Shell").await;
    let other = r#"{"type":"system","subtype":"task_started","task_id":"other","run_id":"1","task_type":"local_bash","description":"Other","is_backgrounded":true}"#;
    send_frames(&bin, &format!("{other}\n{SHELL_FAILED}"));
    marked(&bin.join("reads")).await;
    let activity = daemon.session_activity(session).unwrap();
    assert_eq!(activity.background[0].task.id, "other");
    let stop = daemon.request(Request::StopBackground {
        session,
        task: "other".into(),
        run: activity.background[0].run.clone(),
    });
    let stops = bin.join("stops");
    tokio::select! {
        answer = stop => panic!("the stop was answered: {answer:?}"),
        () = marked(&stops) => {}
    }

    daemon.stop().await;

    let daemon = InProcess::open(fixture.config()).unwrap();
    let (outcome, _, kept) = ended(&daemon, session, "shell").await;
    assert_eq!(outcome, BackgroundOutcome::Failed);
    assert_eq!((kept.exit_code, kept.output), (Some(2), None));
    daemon.close();
}

/// Waits until the turn `session` was told to stop has ended.
async fn turn_stopped(daemon: &InProcess, session: SessionId) {
    tokio::time::timeout(PATIENCE, async {
        while !entries(daemon, session)
            .await
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Failure { .. }))
        {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

/// An acknowledged interrupt without a Result eventually fails all waiting
/// Clears, and what was queued stays queued when the turn ends at last, a
/// message sent with Send Now meanwhile too.
#[tokio::test]
async fn claude_clear_expires_without_a_result() {
    let (_fixture, daemon, bin, session) = running(CLAUDE, &[]).await;
    shell_run(&daemon, session, "Shell").await;
    let later = PromptId::from_uuid(uuid::Uuid::now_v7());
    send_as(&daemon, session, ("later", SendHow::Queue), later)
        .await
        .unwrap();
    let started = tokio::time::Instant::now();
    let send_now = async {
        marked(&bin.join("interrupts")).await;
        let prompt_id = later;
        daemon
            .request(Request::SendQueued { session, prompt_id })
            .await
    };
    let waiters = async {
        tokio::join!(
            clear_goal(&daemon, session),
            clear_goal(&daemon, session),
            send_now
        )
    };
    let (first, second, now) = tokio::time::timeout(PATIENCE, Box::pin(waiters))
        .await
        .unwrap();
    let disposition = Disposition::Queue;
    assert_eq!(now, Ok(Response::Sent { disposition }));
    assert!(started.elapsed() >= Duration::from_secs(30));
    assert_eq!(first, Err(Failure::GoalClearTimedOut));
    assert_eq!(first, second);
    assert!(!bin.join("clears").exists());
    fs::write(bin.join("release-interrupt"), "").unwrap();
    turn_stopped(&daemon, session).await;
    daemon.request(Request::MarkRead { session }).await.unwrap();
    let reopened = daemon.request(Request::ReopenSession { session }).await;
    assert!(
        matches!(&reopened, Ok(Response::Session { summary }) if summary.queued == 1),
        "{reopened:?}"
    );
    daemon.close();
}
