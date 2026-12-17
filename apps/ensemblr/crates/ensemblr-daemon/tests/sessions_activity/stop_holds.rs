//! One Stop holds: what Claude Code does by itself after it, and a Stop
//! that lands while the Session is still starting.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_core::SessionId;
use ensemblr_core::followup::SendHow;
use ensemblr_core::message::{Message, PromptId};
use ensemblr_core::permission::ApprovalAnswer;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TurnFailure};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{Failure, NewSession, Request, Response, SessionState};

use super::{Fixture, entries, marked, start, world};

/// A `claude` whose turn runs until it is interrupted. The marker files
/// beside it choose what it does then:
///
/// - `late-run` starts a run of its own after the stopped turn's Result.
/// - `early` starts the turn only after the first interrupt.
/// - `hold-init` waits for `release-init` before the handshake's answer.
/// - `hold-stopped` ends the stopped turn only once `release-stopped` exists.
/// - `hold-late` ends the run of its own only once `release-late` exists. A
///   message it reads before then is answered inside that run.
/// - `approval` asks to write outside the worktree as its turn starts.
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
answer='{"type":"assistant","message":{"id":"next","content":[{"type":"text","text":"answered again"}]},"session_id":"s","parent_tool_use_id":null}'
done_line='{"type":"result","subtype":"success","is_error":false,"session_id":"s","duration_ms":1,"num_turns":1,"usage":{},"result":"answered again"}'
ask='{"type":"control_request","request_id":"%s","request":{"subtype":"can_use_tool","tool_name":"Write","input":{"file_path":"/private/var/outside.txt","content":"x"},"tool_use_id":"%s"}}\n'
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
            elif [ -f "$here/hold-stopped" ] && [ "$interrupts" -eq 1 ]; then
                (
                    while [ ! -f "$here/release-stopped" ]; do sleep 0.02; done
                    printf '%s\n' "$stopped"
                ) &
            elif [ -f "$here/hold-late" ] && [ "$interrupts" -eq 2 ]; then
                touch "$here/pending"
                (
                    while [ ! -f "$here/release-late" ]; do sleep 0.02; done
                    if [ -f "$here/pending" ]; then
                        rm "$here/pending"
                        printf '%s\n' "$stopped"
                    fi
                ) &
            else
                printf '%s\n' "$stopped"
                if [ -f "$here/late-run" ] && [ "$interrupts" -eq 1 ]; then
                    printf '%s\n' "$init"
                    printf '%s\n' '{"type":"assistant","message":{"id":"late","content":[{"type":"text","text":"carrying on"}]},"session_id":"s","parent_tool_use_id":null}'
                    printf "$ask" late-tool late-tool
                fi
            fi
            continue ;;
        *'"type":"user"'*)
            messages=$((messages + 1))
            if [ -f "$here/early" ]; then continue; fi
            if [ -f "$here/pending" ]; then
                rm "$here/pending"
                printf '%s\n' "$answer" "$done_line"
                continue
            fi
            printf '%s\n' "$init"
            if [ "$messages" -gt 1 ]; then
                printf '%s\n' "$answer" "$done_line"
            elif [ -f "$here/approval" ]; then
                printf "$ask" held-tool held-tool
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

/// Sends `text` to `session` under `prompt_id`, delivered as `how` says.
async fn send(
    daemon: &InProcess,
    session: SessionId,
    text: &str,
    how: SendHow,
    prompt_id: Option<PromptId>,
) {
    let response = daemon
        .request(Request::SendMessage {
            session,
            message: Message::text(text),
            how,
            prompt_id,
        })
        .await
        .unwrap();
    assert!(matches!(response, Response::Sent { .. }), "{response:?}");
}

/// A Session on the fixture with the `markers` files beside it, its first
/// turn running.
async fn running(markers: &[&str]) -> (Fixture, InProcess, PathBuf, SessionId) {
    let (fixture, daemon, workspace) = world("claude", CLAUDE).await;
    let bin = fixture.temp.path().join("bin");
    for marker in markers {
        fs::write(bin.join(marker), "").unwrap();
    }
    let session = start(&daemon, workspace, "claude-code/opus", "work")
        .await
        .id;
    (fixture, daemon, bin, session)
}

/// Whether `entries` record a prompt that says `said`.
fn prompted(entries: &[TimelineEntry], said: &str) -> bool {
    entries
        .iter()
        .any(|entry| matches!(&entry.kind, EntryKind::UserPrompt { text, .. } if text == said))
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

    send(&daemon, session, "again", SendHow::Auto, None).await;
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

#[tokio::test]
async fn a_message_sent_while_the_stopped_turn_ends_goes_ahead_of_what_the_stop_held() {
    let (_fixture, daemon, bin, session) = running(&["hold-stopped"]).await;
    send(&daemon, session, "later", SendHow::Queue, None).await;
    stop(&daemon, session).await;

    send(&daemon, session, "again", SendHow::Auto, None).await;
    fs::write(bin.join("release-stopped"), "").unwrap();

    let recorded = timeline_with(&daemon, session, |kind| says(kind, "answered again")).await;
    assert!(prompted(&recorded, "again"), "{recorded:#?}");
    assert!(!prompted(&recorded, "later"), "{recorded:#?}");
    daemon.close();
}

#[tokio::test]
async fn a_message_sent_while_an_unasked_run_ends_is_sent_once_it_has() {
    let (_fixture, daemon, bin, session) = running(&["late-run", "hold-late"]).await;
    stop(&daemon, session).await;
    lines_reach(&bin.join("interrupts"), 2).await;

    send(&daemon, session, "again", SendHow::Auto, None).await;
    fs::write(bin.join("release-late"), "").unwrap();

    let recorded = timeline_with(&daemon, session, |kind| says(kind, "answered again")).await;
    assert!(prompted(&recorded, "again"), "{recorded:#?}");
    daemon.close();
}

#[tokio::test]
async fn a_queued_message_sent_now_while_the_stopped_turn_ends_is_sent_once_it_has() {
    let (_fixture, daemon, bin, session) = running(&["hold-stopped"]).await;
    let chosen = PromptId::from_uuid(uuid::Uuid::now_v7());
    send(&daemon, session, "first queued", SendHow::Queue, None).await;
    send(&daemon, session, "chosen", SendHow::Queue, Some(chosen)).await;
    stop(&daemon, session).await;

    daemon
        .request(Request::SendQueued {
            session,
            prompt_id: chosen,
        })
        .await
        .unwrap();
    fs::write(bin.join("release-stopped"), "").unwrap();

    let recorded = timeline_with(&daemon, session, |kind| says(kind, "answered again")).await;
    assert!(prompted(&recorded, "chosen"), "{recorded:#?}");
    assert!(!prompted(&recorded, "first queued"), "{recorded:#?}");
    daemon.close();
}

#[tokio::test]
async fn an_approval_waiting_at_a_stop_cant_be_allowed_afterwards() {
    let (_fixture, daemon, bin, session) = running(&["approval", "hold-stopped"]).await;
    let asked = timeline_with(&daemon, session, |kind| {
        matches!(kind, EntryKind::ApprovalRequested { .. })
    })
    .await;
    let request = asked
        .iter()
        .find_map(|entry| match &entry.kind {
            EntryKind::ApprovalRequested { request, .. } => Some(request.clone()),
            _ => None,
        })
        .unwrap();
    stop(&daemon, session).await;

    let allowed = daemon
        .request(Request::AnswerApproval {
            session,
            request,
            answer: ApprovalAnswer::Allow,
        })
        .await;

    assert!(
        matches!(allowed, Err(Failure::UnknownPrompt { .. })),
        "{allowed:?}"
    );
    lines_reach(&bin.join("answers"), 1).await;
    let answers = fs::read_to_string(bin.join("answers")).unwrap();
    assert!(answers.contains(r#""behavior":"deny""#), "{answers}");
    assert!(!answers.contains(r#""behavior":"allow""#), "{answers}");
    fs::write(bin.join("release-stopped"), "").unwrap();
    daemon.close();
}
