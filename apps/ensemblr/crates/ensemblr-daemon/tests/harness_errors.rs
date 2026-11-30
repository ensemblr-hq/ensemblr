//! Phase 23 Harness errors through the daemon and its client.

#![expect(clippy::unwrap_used, reason = "a broken fixture fails the test")]

#[expect(dead_code, reason = "test binaries use different support helpers")]
mod support;

use std::path::Path;
use std::time::Duration;

use ensemblr_client::{
    ClientError, Failure, LiveStatus, NewSession, ProblemKind, ResumeProblem, SessionChange,
    SessionEvent, SessionSetting, SessionState, SessionSubscription, WorkspacesEvent,
    WorkspacesSubscription,
};
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::timeline::{EntryKind, SessionNotice, TurnFailure};
use ensemblr_core::{
    CancelledBy, ConnectorTrouble, ContinueBy, DetailSource, HarnessId, Limit, SessionId,
    StartCause, WarningSource,
};
use ensemblr_fake_harness::{FakeConfig, load_dir};
use support::sessions::{PATIENCE, World};
use tokio::time::timeout;

/// Starts a daemon with the phase 23 scripts at their written pace.
async fn world() -> World {
    World::tweaked(fake(), None, |config| {
        config.continue_margin = CONTINUE_MARGIN;
    })
    .await
}

/// How long the fixture waits after the reset before sending Continue.
const CONTINUE_MARGIN: Duration = Duration::from_millis(250);

/// Loads all phase 23 scripts at their written pace.
fn fake() -> FakeConfig {
    let scripts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scripts/errors");
    FakeConfig::new(load_dir(&scripts).unwrap())
}

/// Builds the request for `script`, pinning its id and optional first `prompt`.
fn request(world: &World, script: &str, prompt: Option<&str>) -> NewSession {
    NewSession {
        id: Some(SessionId::from_uuid(uuid::Uuid::now_v7())),
        workspace: world.workspace,
        model: Some(format!("fake/{script}")),
        prompt: prompt.map(Message::text),
        thinking: None,
        prompt_id: None,
        modes: None,
        linked: Vec::new(),
        worktree: None,
    }
}

/// Each driver failure keeps its independent code, text and HTTP status.
#[tokio::test(flavor = "multi_thread")]
async fn failures_keep_the_code_and_detail() {
    use TurnFailure::{
        AccountBlocked, Billing, Cancelled, ContextFull, Crash, Disconnected, InvalidRequest,
        LimitReached, ModelUnavailable, NotSignedIn, Other, ProviderUnavailable, RateLimit,
        Refusal,
    };
    let world = world().await;
    for (script, code, text, http) in [
        ("not-signed-in", NotSignedIn, "Sign-in expired.", Some(401)),
        (
            "account-blocked",
            AccountBlocked,
            "This account is on hold.",
            Some(403),
        ),
        (
            "billing",
            Billing,
            "The spend limit was reached.",
            Some(402),
        ),
        (
            "rate-limit",
            RateLimit { resets_at: None },
            "Too many requests.",
            Some(429),
        ),
        (
            "provider-unavailable",
            ProviderUnavailable,
            "The provider could not serve the request.",
            Some(529),
        ),
        (
            "disconnected",
            Disconnected,
            "The connection dropped.",
            None,
        ),
        (
            "invalid-request",
            InvalidRequest,
            "The request is invalid.",
            Some(400),
        ),
        (
            "model-unavailable",
            ModelUnavailable,
            "The model is unavailable.",
            Some(404),
        ),
        (
            "context-full",
            ContextFull,
            "The context window is full.",
            None,
        ),
        (
            "limit-reached",
            LimitReached {
                limit: Limit::Output,
            },
            "Output limit reached.",
            None,
        ),
        ("refusal", Refusal, "The model refused the prompt.", None),
        (
            "cancelled",
            Cancelled {
                by: CancelledBy::Hook,
            },
            "A hook stopped the turn.",
            None,
        ),
        (
            "other",
            Other,
            "The request failed for an unknown reason.",
            None,
        ),
        (
            "crash",
            Crash { exit: Some(17) },
            "The process exited unexpectedly.",
            None,
        ),
    ] {
        check_failure(&world, script, code, text, http).await;
    }
    world.shutdown().await;
}

/// Checks `script`'s failure row against the expected `code`, `text` and `http`.
async fn check_failure(
    world: &World,
    script: &str,
    code: TurnFailure,
    text: &str,
    http: Option<u16>,
) {
    let session = world.open(script, "go").await.id;
    let mut follow = world.follow(session).await;
    follow
        .until(|view| matches!(view.summary.state, SessionState::Failed { .. }))
        .await;
    assert_eq!(
        follow.view.summary.state,
        SessionState::Failed { failure: code },
        "{script}"
    );
    let page = world
        .client
        .read_timeline(session, None, 100)
        .await
        .unwrap();
    let Some(EntryKind::Failure {
        failure,
        detail: Some(detail),
    }) = page.entries.last().map(|row| &row.kind)
    else {
        panic!("{script}: {:?}", page.entries);
    };
    assert_eq!(
        (*failure, detail.text.as_str(), detail.http_status),
        (code, text, http),
        "{script}"
    );
    let source = if matches!(code, TurnFailure::Crash { .. }) {
        DetailSource::Stderr
    } else {
        DetailSource::Provider
    };
    assert_eq!(detail.source, source, "{script}");
    assert!(!detail.cut, "{script}");
    if matches!(code, TurnFailure::RateLimit { resets_at: None }) {
        assert!(matches!(
            world.client.continue_at_reset(session, true).await,
            Err(ClientError::Daemon(Failure::NoResetWaiting { session: waiting })) if waiting == session
        ));
    }
}

/// The user's Stop ends the scripted turn without a provider detail.
#[tokio::test(flavor = "multi_thread")]
async fn a_user_interrupt_has_no_driver_detail() {
    let world = world().await;
    let session = world.open("interrupted", "go").await.id;
    world.client.interrupt_session(session).await.unwrap();
    let mut follow = world.follow(session).await;
    follow
        .until(|view| {
            view.entries.iter().any(|entry| {
                matches!(
                    entry.kind,
                    EntryKind::Failure {
                        failure: TurnFailure::Interrupted,
                        detail: None
                    }
                )
            })
        })
        .await;
    world.shutdown().await;
}

/// The request error and the Session's problem share the start cause and detail.
#[tokio::test(flavor = "multi_thread")]
async fn start_problems_are_returned_and_kept_on_the_session() {
    let world = world().await;
    for (script, cause, stderr) in [
        ("start-unknown", StartCause::Unknown, None),
        ("start-not-signed-in", StartCause::NotSignedIn, None),
        (
            "start-directory",
            StartCause::Directory,
            Some("The directory is unavailable."),
        ),
        (
            "start-program",
            StartCause::Program,
            Some("The program is unavailable."),
        ),
        (
            "start-unready",
            StartCause::Unready { exit: Some(9) },
            Some("Could not finish starting."),
        ),
        (
            "start-handshake",
            StartCause::Unready { exit: None },
            Some("The handshake was refused."),
        ),
    ] {
        let new = request(&world, script, Some("go"));
        let id = new.id.unwrap();
        let Err(ClientError::Daemon(Failure::HarnessStartFailed {
            harness: HarnessId::Fake,
            cause: sent,
            detail,
        })) = world.client.open_session(new).await
        else {
            panic!("{script} did not report a start failure");
        };
        assert_eq!(sent, cause, "{script}");
        assert_eq!(detail.as_ref().is_some(), stderr.is_some(), "{script}");
        if let Some(stderr) = stderr {
            assert!(detail.as_ref().unwrap().text.contains(stderr), "{script}");
        }
        let view = world.follow(id).await.view;
        assert!(
            !view
                .entries
                .iter()
                .any(|entry| matches!(entry.kind, EntryKind::UserPrompt { .. }))
        );
        let problem = view.summary.problem.unwrap();
        assert_eq!(problem.kind, ProblemKind::StartFailed { cause });
        assert_eq!(problem.detail, detail);
    }
    world.shutdown().await;
}

/// A refused resume keeps the old Session and the cause of the refusal.
#[tokio::test(flavor = "multi_thread")]
async fn resume_problems_are_returned_and_kept_on_the_session() {
    let world = world().await;
    for (script, reason) in [
        ("resume-not-found", ResumeProblem::NotFound),
        ("resume-refused", ResumeProblem::Refused),
    ] {
        let session = world.open(script, "go").await.id;
        world.follow(session).await.until_idle().await;
        world.client.restart_harness(session).await.unwrap();
        let Err(ClientError::Daemon(Failure::ResumeFailed {
            harness: HarnessId::Fake,
            reason: sent,
            detail,
        })) = world.client.send_message(session, "again").await
        else {
            panic!("{script} did not report a resume failure");
        };
        assert_eq!(sent, reason, "{script}");
        assert!(
            detail
                .as_ref()
                .unwrap()
                .text
                .contains("The saved conversation could not be opened.")
        );
        let problem = world.follow(session).await.view.summary.problem.unwrap();
        assert_eq!(problem.kind, ProblemKind::ResumeFailed { reason });
        assert_eq!(problem.detail, detail);
    }
    world.shutdown().await;
}

/// Refusing a model or timing out sends the right request failure to the client.
#[tokio::test(flavor = "multi_thread")]
async fn setting_requests_distinguish_refusal_from_timeout() {
    let world = world().await;
    for script in ["change-refused", "harness-timed-out"] {
        let session = world.open(script, "go").await.id;
        world.follow(session).await.until_idle().await;
        let result = world
            .client
            .set_session_model(session, Some("fake/retrying".into()))
            .await;
        match (script, result) {
            (
                "change-refused",
                Err(ClientError::Daemon(Failure::ChangeRefused {
                    harness: HarnessId::Fake,
                    setting: SessionSetting::Model,
                    detail: Some(detail),
                })),
            ) => assert_eq!(detail.text, "The model is unavailable."),
            (
                "harness-timed-out",
                Err(ClientError::Daemon(Failure::HarnessTimedOut {
                    harness: HarnessId::Fake,
                })),
            ) => {}
            (_, actual) => panic!("{script}: {actual:?}"),
        }
        assert_eq!(
            world.follow(session).await.view.summary.model,
            Some(format!("fake/{script}"))
        );
    }
    world.shutdown().await;
}

/// Reads `feed` until its activity status satisfies `wanted`.
async fn status_until(
    feed: &mut SessionSubscription,
    wanted: impl Fn(Option<&LiveStatus>) -> bool,
) {
    timeout(PATIENCE, async {
        loop {
            match feed.next().await.unwrap() {
                SessionEvent::Changes(changes) => {
                    if changes.iter().any(|change| {
                        matches!(change,
                            SessionChange::Activity(activity) if wanted(activity.status.as_ref())
                        )
                    }) {
                        return;
                    }
                }
                SessionEvent::Resync(view) | SessionEvent::Resubscribed(view)
                    if wanted(view.detail.activity.status.as_ref()) =>
                {
                    return;
                }
                SessionEvent::Disconnected => panic!("the Session feed disconnected"),
                _ => {}
            }
        }
    })
    .await
    .unwrap();
}

/// Retrying and compacting are live updates that clear when the Harness continues.
#[tokio::test(flavor = "multi_thread")]
async fn retrying_and_compacting_clear_without_a_failure_row() {
    let world = world().await;
    for script in ["retrying", "compacting"] {
        let summary = world
            .client
            .open_session(request(&world, script, None))
            .await
            .unwrap();
        let mut feed = world.client.subscribe_session(summary.id).await.unwrap();
        world.client.send_message(summary.id, "go").await.unwrap();
        status_until(&mut feed, |status| match (script, status) {
            (
                "retrying",
                Some(LiveStatus::Retrying {
                    attempt: Some(2),
                    max_attempts: Some(10),
                    next_at: Some(_),
                    detail: Some(detail),
                }),
            ) => detail.text == "The provider is busy." && detail.http_status == Some(529),
            ("compacting", Some(LiveStatus::Compacting)) => true,
            _ => false,
        })
        .await;
        assert_recovers(&world, summary.id).await;
    }
    world.shutdown().await;
}

/// Confirms `session` answered, cleared its live status, and has no failure row.
async fn assert_recovers(world: &World, session: SessionId) {
    let mut follow = world.follow(session).await;
    follow
        .until(|view| {
            view.summary.state == SessionState::Idle
                && view
                    .entries
                    .iter()
                    .any(|entry| matches!(entry.kind, EntryKind::Text { .. }))
        })
        .await;
    let snapshot = world.client.subscribe_session(session).await.unwrap();
    assert!(snapshot.view().detail.activity.status.is_none());
    assert!(
        !follow
            .view
            .entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Failure { .. }))
    );
}

/// A quiet Harness reports the same silence through activity and summaries, then clears both.
#[tokio::test]
async fn silence_reports_not_responding_until_the_harness_speaks() {
    let world = world().await;
    let summary = world
        .client
        .open_session(request(&world, "unresponsive", None))
        .await
        .unwrap();
    let mut summaries = world.client.subscribe_workspaces().await.unwrap();
    let mut feed = world.client.subscribe_session(summary.id).await.unwrap();
    world.client.send_message(summary.id, "go").await.unwrap();
    world
        .follow(summary.id)
        .await
        .until(|view| {
            view.entries.iter().any(|entry| {
                matches!(&entry.kind,
                    EntryKind::Text { text, .. } if text == "Working."
                )
            })
        })
        .await;
    jump(Duration::from_secs(181)).await;
    status_until(
        &mut feed,
        |status| matches!(status, Some(LiveStatus::Unresponsive { since }) if *since > 0),
    )
    .await;
    let view = world.client.subscribe_session(summary.id).await.unwrap();
    let Some(LiveStatus::Unresponsive { since }) = view.view().detail.activity.status else {
        panic!("the Harness is still silent");
    };
    silence_summary_until(&mut summaries, summary.id, Some(since)).await;
    jump(Duration::from_secs(10)).await;
    silence_summary_until(&mut summaries, summary.id, None).await;
    assert_recovers(&world, summary.id).await;
    world.shutdown().await;
}

/// Waits for the summaries feed to report `since` for `session`.
async fn silence_summary_until(
    summaries: &mut WorkspacesSubscription,
    session: SessionId,
    since: Option<i64>,
) {
    timeout(PATIENCE, async {
        loop {
            if let WorkspacesEvent::SessionsChanged(changed) = summaries.next().await.unwrap()
                && changed
                    .iter()
                    .any(|summary| summary.id == session && summary.unresponsive_since == since)
            {
                return;
            }
        }
    })
    .await
    .unwrap();
}

/// Advances the daemon's monotonic clock by `elapsed`, then lets it run
/// normally while the client waits on socket events.
async fn jump(elapsed: Duration) {
    tokio::time::pause();
    tokio::time::advance(elapsed).await;
    tokio::time::resume();
}

/// Notices retain details and suppress repeated warnings and Connector failures.
#[tokio::test(flavor = "multi_thread")]
async fn notices_keep_details_once() {
    let world = world().await;
    for (script, notice, text) in [
        (
            "compaction-failed",
            SessionNotice::CompactionFailed,
            "Compaction ran out of context.",
        ),
        (
            "connector-down",
            SessionNotice::ConnectorDown {
                name: "notes".into(),
                trouble: ConnectorTrouble::Failed,
            },
            "Connection refused.",
        ),
        (
            "connector-needs-sign-in",
            SessionNotice::ConnectorDown {
                name: "notes".into(),
                trouble: ConnectorTrouble::NeedsSignIn,
            },
            "The Connector needs sign-in.",
        ),
        (
            "harness-warning",
            SessionNotice::HarnessWarning {
                source: WarningSource::Extension,
                name: Some("notes".into()),
            },
            "The notes extension was skipped.",
        ),
    ] {
        let session = world.open(script, "go").await.id;
        assert_recovers(&world, session).await;
        let page = world
            .client
            .read_timeline(session, None, 100)
            .await
            .unwrap();
        let details: Vec<_> = page
            .entries
            .iter()
            .filter_map(|entry| match &entry.kind {
                EntryKind::Notice {
                    notice: actual,
                    detail,
                } if *actual == notice => Some(detail.as_ref().map(|detail| detail.text.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(details, [Some(text)], "{script}");
    }
    world.shutdown().await;
}

/// AFK arms the next Continue at reset without a row interaction.
#[tokio::test]
async fn afk_continues_at_the_rejected_windows_reset() {
    check_continue(ContinueBy::Afk).await;
}

/// The row switch arms a Continue at reset when AFK is off.
#[tokio::test]
async fn the_users_switch_continues_at_the_rejected_windows_reset() {
    check_continue(ContinueBy::User).await;
}

/// Checks that the rejected window arms, sends once, and records who armed it.
async fn check_continue(by: ContinueBy) {
    let world = world().await;
    let new = NewSession {
        modes: Some(SessionModes {
            afk: by == ContinueBy::Afk,
            plan: false,
        }),
        ..request(&world, "continue-at-reset", None)
    };
    let summary = world.client.open_session(new).await.unwrap();
    let mut follow = world.follow(summary.id).await;
    world.client.send_message(summary.id, "go").await.unwrap();
    follow
        .until(|view| {
            matches!(
                view.summary.state,
                SessionState::Failed {
                    failure: TurnFailure::RateLimit { .. }
                }
            )
        })
        .await;
    let SessionState::Failed {
        failure: TurnFailure::RateLimit {
            resets_at: Some(reset),
        },
    } = follow.view.summary.state
    else {
        panic!("the rate limit had no reset");
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap();
    assert!(reset < i64::try_from(now.as_millis()).unwrap() + 5_000);
    if by == ContinueBy::User {
        assert!(follow.view.summary.continue_at.is_none());
        let armed = world
            .client
            .continue_at_reset(summary.id, true)
            .await
            .unwrap();
        assert_eq!(armed.continue_at.unwrap().by, by);
    }
    follow
        .until(|view| view.summary.continue_at.is_some())
        .await;
    let armed = follow.view.summary.continue_at.unwrap();
    assert_eq!(armed.by, by);
    assert!(armed.at >= reset + i64::try_from(CONTINUE_MARGIN.as_millis()).unwrap());
    follow
        .until(|view| {
            view.summary.state == SessionState::Idle && view.entries.iter().any(|entry|
        matches!(&entry.kind, EntryKind::Text { text, .. } if text == "Continued at the reset.")
    )
        })
        .await;
    assert!(follow.view.summary.continue_at.is_none());
    let page = world
        .client
        .read_timeline(summary.id, None, 100)
        .await
        .unwrap();
    let continued: Vec<_> = page
        .entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::UserPrompt {
                text,
                continued_by: Some(sender),
                ..
            } => Some((text.as_str(), *sender, entry.at)),
            _ => None,
        })
        .collect();
    let [(text, sender, sent_at)] = continued.as_slice() else {
        panic!("expected a single Continue at reset, got {continued:?}");
    };
    assert_eq!((*text, *sender), ("Continue", by));
    assert!(
        *sent_at >= armed.at,
        "sent at {sent_at} before {}",
        armed.at
    );
    world.shutdown().await;
}
