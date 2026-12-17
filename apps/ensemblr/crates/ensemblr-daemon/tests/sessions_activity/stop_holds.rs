//! One Stop holds: what Claude Code does by itself after it, and a Stop
//! that lands while the Session is still starting.

use std::fs;
use std::path::Path;
use std::time::Duration;

use ensemblr_core::SessionId;
use ensemblr_core::message::Message;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TurnFailure};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{NewSession, Request, Response, SessionState};

use super::{entries, marked, start, world};

/// A `claude` whose turn runs until it is interrupted. The marker files
/// beside it choose what it does then: `late-run` starts a run of its own
/// after the stopped turn's Result, `early` starts the turn only after the
/// first interrupt, and `hold-init` waits for `release-init` before the
/// handshake's answer.
const CLAUDE: &str = r#"#!/bin/sh
case "$1" in
  --version) echo '2.1.332'; exit 0 ;;
  --help) exit 0 ;;
  auth) echo '{"loggedIn":true}'; exit 0 ;;
esac
here=$(dirname "$0")
messages=0
interrupts=0
init='{"type":"system","subtype":"init","session_id":"s","slash_commands":[]}'
stopped='{"type":"result","subtype":"error_during_execution","is_error":true,"session_id":"s","duration_ms":1,"num_turns":1,"usage":{}}'
while IFS= read -r line; do
    id=$(printf '%s' "$line" | sed -n 's/.*"request_id":"\([^"]*\)".*/\1/p')
    reply='{}'
    case "$line" in
        *'"type":"control_response"'*)
            printf '%s\n' "$line" >>"$here/answers"
            continue ;;
        *'"subtype":"initialize"'*)
            if [ -f "$here/hold-init" ]; then
                touch "$here/initializing"
                while [ ! -f "$here/release-init" ]; do sleep 0.02; done
            fi ;;
        *'"subtype":"mcp_status"'*) reply='{"mcpServers":[]}' ;;
        *'"subtype":"interrupt"'*)
            interrupts=$((interrupts + 1))
            printf '%s\n' "$line" >>"$here/interrupts"
            printf '{"type":"control_response","response":{"request_id":"%s","subtype":"success","response":{}}}\n' "$id"
            if [ -f "$here/early" ] && [ "$interrupts" -eq 1 ]; then
                printf '%s\n' "$init"
                continue
            fi
            printf '%s\n' "$stopped"
            if [ -f "$here/late-run" ] && [ "$interrupts" -eq 1 ]; then
                printf '%s\n' "$init"
                printf '%s\n' '{"type":"assistant","message":{"id":"late","content":[{"type":"text","text":"carrying on"}]},"session_id":"s","parent_tool_use_id":null}'
                printf '%s\n' '{"type":"control_request","request_id":"late-tool","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"late.txt","content":"x"},"tool_use_id":"late-tool"}}'
            fi
            continue ;;
        *'"type":"user"'*)
            messages=$((messages + 1))
            if [ -f "$here/early" ]; then continue; fi
            printf '%s\n' "$init"
            if [ "$messages" -gt 1 ]; then
                printf '%s\n' '{"type":"assistant","message":{"id":"next","content":[{"type":"text","text":"answered again"}]},"session_id":"s","parent_tool_use_id":null}'
                printf '%s\n' '{"type":"result","subtype":"success","is_error":false,"session_id":"s","duration_ms":1,"num_turns":1,"usage":{},"result":"answered again"}'
            fi
            continue ;;
    esac
    [ -n "$id" ] || continue
    printf '{"type":"control_response","response":{"request_id":"%s","subtype":"success","response":%s}}\n' "$id" "$reply"
done
"#;

/// Waits until the fixture has written `count` lines to the file at `path`.
async fn lines_reach(path: &Path, count: usize) {
    tokio::time::timeout(Duration::from_secs(10), async {
        while fs::read_to_string(path).map_or(0, |text| text.lines().count()) < count {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
}

/// Presses Stop on `session`.
async fn stop(daemon: &InProcess, session: SessionId) {
    let response = daemon
        .request(Request::InterruptSession { session })
        .await
        .unwrap();
    assert_eq!(response, Response::Done);
}

/// Waits until `session`'s timeline has an entry `wanted` accepts, and
/// returns the timeline.
async fn timeline_with(
    daemon: &InProcess,
    session: SessionId,
    wanted: impl Fn(&EntryKind) -> bool,
) -> Vec<TimelineEntry> {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let found = entries(daemon, session).await;
            if found.iter().any(|entry| wanted(&entry.kind)) {
                return found;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap()
}

/// Whether `kind` is the notice of a stopped turn.
fn interrupted(kind: &EntryKind) -> bool {
    matches!(
        kind,
        EntryKind::Failure {
            failure: TurnFailure::Interrupted,
            ..
        }
    )
}

/// Whether `kind` is Claude's text `said`.
fn says(kind: &EntryKind, said: &str) -> bool {
    matches!(kind, EntryKind::Text { text, .. } if text == said)
}

#[tokio::test]
async fn a_run_claude_starts_by_itself_after_a_stop_is_stopped_without_a_second_notice() {
    let (fixture, daemon, workspace) = world("claude", CLAUDE).await;
    let bin = fixture.temp.path().join("bin");
    fs::write(bin.join("late-run"), "").unwrap();
    let session = start(&daemon, workspace, "claude-code/opus", "work")
        .await
        .id;

    stop(&daemon, session).await;

    lines_reach(&bin.join("interrupts"), 2).await;
    lines_reach(&bin.join("answers"), 1).await;
    let answers = fs::read_to_string(bin.join("answers")).unwrap();
    assert!(answers.contains(r#""behavior":"deny""#), "{answers}");

    daemon
        .request(Request::SendMessage {
            session,
            message: Message::text("again"),
            how: ensemblr_core::followup::SendHow::Auto,
            prompt_id: None,
        })
        .await
        .unwrap();
    let recorded = timeline_with(&daemon, session, |kind| says(kind, "answered again")).await;
    let count = |wanted: &dyn Fn(&EntryKind) -> bool| {
        recorded.iter().filter(|entry| wanted(&entry.kind)).count()
    };
    assert_eq!(count(&interrupted), 1, "{recorded:#?}");
    assert_eq!(count(&|kind| says(kind, "carrying on")), 0, "{recorded:#?}");
    assert_eq!(count(&|kind| says(kind, "answered again")), 1);
    daemon.close();
}

#[tokio::test]
async fn a_stop_before_claude_starts_the_turn_is_repeated_when_it_does() {
    let (fixture, daemon, workspace) = world("claude", CLAUDE).await;
    let bin = fixture.temp.path().join("bin");
    fs::write(bin.join("early"), "").unwrap();
    let session = start(&daemon, workspace, "claude-code/opus", "work")
        .await
        .id;

    stop(&daemon, session).await;

    lines_reach(&bin.join("interrupts"), 2).await;
    let recorded = timeline_with(&daemon, session, interrupted).await;
    assert_eq!(
        recorded
            .iter()
            .filter(|entry| interrupted(&entry.kind))
            .count(),
        1
    );
    daemon.close();
}

#[tokio::test]
async fn a_stop_while_the_session_starts_stops_its_first_message() {
    let (fixture, daemon, workspace) = world("claude", CLAUDE).await;
    let bin = fixture.temp.path().join("bin");
    fs::write(bin.join("hold-init"), "").unwrap();
    let session = SessionId::from_uuid(uuid::Uuid::now_v7());
    let open = daemon.request(Request::StartSession(NewSession {
        id: Some(session),
        workspace,
        model: Some("claude-code/opus".to_owned()),
        thinking: None,
        prompt: Some(Message::text("work")),
        prompt_id: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    }));
    let stopping = async {
        marked(&bin.join("initializing")).await;
        let pressed = stop(&daemon, session);
        let released = async {
            tokio::time::sleep(Duration::from_millis(100)).await;
            fs::write(bin.join("release-init"), "").unwrap();
        };
        tokio::join!(pressed, released);
    };

    let (opened, ()) = tokio::join!(open, stopping);

    let Ok(Response::SessionStarted { summary }) = opened else {
        panic!("{opened:?}")
    };
    assert_ne!(summary.state, SessionState::Running);
    lines_reach(&bin.join("interrupts"), 1).await;
    timeline_with(&daemon, session, interrupted).await;
    daemon.close();
}
