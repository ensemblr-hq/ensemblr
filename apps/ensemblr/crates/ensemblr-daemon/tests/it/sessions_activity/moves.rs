//! The user's move of a running command to the background (ADR 0329).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ensemblr_core::SessionId;
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::{BackgroundPhase, EntryKind};
use ensemblr_daemon::testing::InProcess;
use ensemblr_protocol::{Failure, NewSession, Request, Response, SessionActivity, SessionState};
use serde_json::Value;

use super::{CLAUDE, PATIENCE, entries, interrupts, world};
use crate::support::Fixture;

/// The call whose command holds the turn.
const CALL: &str = "toolu_render";

/// A command that starts in the foreground, as Claude Code 2.1.358 reports it.
const STARTED: &str = r#"{"type":"system","subtype":"task_started","task_id":"render","run_id":"r1","tool_use_id":"toolu_render","task_type":"local_bash","description":"Render the video","is_backgrounded":false}"#;

/// What Claude Code 2.1.358 writes before it answers that it moved the command.
const MOVED: &str = concat!(
    r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"shell","run_id":"1","task_type":"local_bash","description":"Shell"},{"task_id":"render","run_id":"r1","task_type":"local_bash","description":"Render the video"}]}"#,
    "\n",
    r#"{"type":"system","subtype":"task_updated","task_id":"render","run_id":"r1","patch":{"is_backgrounded":true}}"#,
    "\n",
);

/// A Session on Claude Code `version` in `modes`, whose turn waits on [`CALL`].
/// Returns the fixture, its daemon, the program's folder and the Session.
async fn waiting(
    version: &str,
    (permission, plan): (PermissionMode, bool),
) -> (Fixture, InProcess, PathBuf, SessionId) {
    let script = CLAUDE.replace("2.1.332", version);
    let (fixture, daemon, workspace) = world("claude", &script).await;
    let bin = fixture.temp.path().join("bin");
    fs::write(bin.join("activity-test"), "").unwrap();
    fs::write(bin.join("activity-events"), STARTED).unwrap();
    daemon
        .request(Request::SetPermissionMode {
            workspace,
            mode: Some(permission),
        })
        .await
        .unwrap();
    let response = daemon
        .request(Request::StartSession(NewSession {
            id: None,
            workspace,
            model: Some("claude-code/opus".to_owned()),
            thinking: None,
            prompt: Some(Message::text("render it")),
            prompt_id: None,
            modes: Some(SessionModes {
                plan,
                ..SessionModes::OFF
            }),
            linked: Vec::new(),
            worktree: None,
        }))
        .await
        .unwrap();
    let Response::SessionStarted { summary } = response else {
        panic!("{response:?}")
    };
    (fixture, daemon, bin, summary.id)
}

/// Waits until `session`'s activity passes `check`, and returns it.
async fn activity(
    daemon: &InProcess,
    session: SessionId,
    check: impl Fn(&SessionActivity) -> bool,
) -> SessionActivity {
    tokio::time::timeout(PATIENCE, async {
        loop {
            if let Some(activity) = daemon.session_activity(session).filter(|now| check(now)) {
                return activity;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap()
}

/// Asks for the move of `call` in `session`.
async fn move_call(
    daemon: &InProcess,
    session: SessionId,
    call: &str,
) -> Result<Response, Failure> {
    daemon
        .request(Request::MoveToBackground {
            session,
            call: call.to_owned(),
        })
        .await
}

/// The calls the fixture in `bin` was asked to move.
fn moves(bin: &Path) -> Vec<String> {
    fs::read_to_string(bin.join("moves"))
        .unwrap_or_default()
        .lines()
        .map(|line| {
            let line: Value = serde_json::from_str(line).unwrap();
            line["request"]["tool_use_id"].as_str().unwrap().to_owned()
        })
        .collect()
}

/// Whether `session`'s turn still runs.
async fn runs(daemon: &InProcess, session: SessionId) -> bool {
    let response = daemon
        .request(Request::ReopenSession { session })
        .await
        .unwrap();
    matches!(response, Response::Session { summary } if summary.state == SessionState::Running)
}

/// The command joins the background and the turn goes on, whatever the modes:
/// the move is the user's own action.
#[tokio::test]
async fn a_move_sends_the_call_and_leaves_the_turn_running_in_every_mode() {
    for modes in [
        (PermissionMode::WorkspaceTrusted, false),
        (PermissionMode::WorkspaceTrusted, true),
        (PermissionMode::ReadOnly, false),
    ] {
        let (_fixture, daemon, bin, session) = waiting("2.1.358", modes).await;
        fs::write(bin.join("moved-events"), MOVED).unwrap();
        activity(&daemon, session, |now| now.foreground_calls == [CALL]).await;

        assert_eq!(move_call(&daemon, session, CALL).await, Ok(Response::Done));

        let after = activity(&daemon, session, |now| now.foreground_calls.is_empty()).await;
        let moved = after
            .background
            .iter()
            .find(|row| row.task.id == "render")
            .unwrap();
        assert_eq!(moved.task.call.as_deref(), Some(CALL));
        assert_eq!(moves(&bin), [CALL]);
        assert_eq!(interrupts(&bin), 0);
        assert!(runs(&daemon, session).await);
        assert!(entries(&daemon, session).await.iter().any(|entry| matches!(
            &entry.kind,
            EntryKind::Background { id, phase: BackgroundPhase::Started, .. } if id == "render"
        )));
        daemon.close();
    }
}

/// A miss is done and a refusal is reported, and neither touches the turn. A
/// call that isn't in the foreground never reaches Claude Code.
#[tokio::test]
async fn a_miss_or_a_refusal_leaves_the_turn_alone() {
    let modes = (PermissionMode::WorkspaceTrusted, false);
    let (_fixture, daemon, bin, session) = waiting("2.1.358", modes).await;
    activity(&daemon, session, |now| now.foreground_calls == [CALL]).await;

    assert_eq!(
        move_call(&daemon, session, "toolu_gone").await,
        Ok(Response::Done)
    );
    assert_eq!(moves(&bin), Vec::<String>::new());

    assert_eq!(move_call(&daemon, session, CALL).await, Ok(Response::Done));
    fs::write(bin.join("refuse-move"), "").unwrap();
    assert!(matches!(
        move_call(&daemon, session, CALL).await,
        Err(Failure::Refused)
    ));

    assert_eq!(moves(&bin), [CALL, CALL]);
    assert_eq!(interrupts(&bin), 0);
    assert!(runs(&daemon, session).await);
    let after = daemon.session_activity(session).unwrap();
    assert_eq!(after.foreground_calls, [CALL]);
    assert!(!after.stale);
    daemon.close();
}

/// A Claude Code not known to support the move offers none and refuses one.
#[tokio::test]
async fn an_older_claude_code_offers_no_move() {
    let modes = (PermissionMode::WorkspaceTrusted, false);
    let (_fixture, daemon, bin, session) = waiting("2.1.357", modes).await;
    let before = activity(&daemon, session, |now| !now.background.is_empty()).await;
    assert!(!before.capabilities.move_to_background);
    assert_eq!(before.foreground_calls, Vec::<String>::new());
    assert_eq!(
        move_call(&daemon, session, CALL).await,
        Err(Failure::Unsupported)
    );
    assert_eq!(moves(&bin), Vec::<String>::new());
    daemon.close();
}
