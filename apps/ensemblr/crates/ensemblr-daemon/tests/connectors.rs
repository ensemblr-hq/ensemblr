//! A Session's Connector settings, enforced by the gate (ADR 0145): Off
//! refuses the Connector's tools, Ask first asks the user once even when
//! both Claude Code's hook and its permission request reach the daemon,
//! and Allowed lets the call run, on the same Session, turn after turn.
//! A call held on the hook that nobody answers is refused before the
//! hook's timeout would let it run.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside #[test] functions fail the test on a broken fixture"
)]

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::{ClientError, Failure, SessionState};
use ensemblr_core::SessionId;
use ensemblr_core::connector::ConnectorSetting;
use ensemblr_core::permission::{ApprovalAnswer, AskReason, RefuseReason};
use ensemblr_core::timeline::EntryKind;
use support::sessions::{Follow, World, fake};

/// What became of the newest turn's call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Ran,
    Refused(RefuseReason),
    Asked(AskReason),
}

/// Waits for the turn to ask or end, and says what became of its call;
/// an asked call is allowed, and must then run without a second ask.
async fn outcome(world: &World, follow: &mut Follow, session: SessionId, seen: usize) -> Outcome {
    follow
        .until(|view| {
            view.summary.state == SessionState::AwaitingApproval
                || view.entries.iter().skip(seen).any(|entry| {
                    matches!(
                        entry.kind,
                        EntryKind::ToolRefused { .. } | EntryKind::ToolResult { .. }
                    )
                })
        })
        .await;
    if let Some(asked) = follow.view.detail.approvals.first().cloned() {
        world
            .client
            .answer_approval(session, &asked.request, ApprovalAnswer::Allow)
            .await
            .unwrap();
        follow.until_idle().await;
        assert!(
            follow.view.detail.approvals.is_empty(),
            "an Ask first call asked twice"
        );
        assert_eq!(last_call(follow, seen), Some(Outcome::Ran));
        return Outcome::Asked(asked.reason);
    }
    follow.until_idle().await;
    last_call(follow, seen).unwrap()
}

/// What the entries after `seen` say of the call.
fn last_call(follow: &Follow, seen: usize) -> Option<Outcome> {
    follow
        .kinds()
        .into_iter()
        .skip(seen)
        .find_map(|kind| match kind {
            EntryKind::ToolRefused { reason, .. } => Some(Outcome::Refused(*reason)),
            EntryKind::ToolResult {
                is_error: false, ..
            } => Some(Outcome::Ran),
            _ => None,
        })
}

#[tokio::test(flavor = "multi_thread")]
async fn each_setting_decides_the_connectors_calls_on_both_paths() {
    let world = World::new(fake(50.0), None).await;
    // "mcp" reaches only the hook; "ask-mcp" reaches the hook, then the
    // permission request.
    for script in ["mcp", "ask-mcp"] {
        let session = world.open(script, "go").await.id;
        let mut follow = world.follow(session).await;
        follow.until_idle().await;
        assert_eq!(last_call(&follow, 0), Some(Outcome::Ran), "{script}");
        for (setting, expected) in [
            (
                ConnectorSetting::Off,
                Outcome::Refused(RefuseReason::ConnectorOff),
            ),
            (
                ConnectorSetting::AskFirst,
                Outcome::Asked(AskReason::ConnectorAskFirst),
            ),
            (ConnectorSetting::Allowed, Outcome::Ran),
        ] {
            world
                .client
                .set_session_connector(session, "notes".to_owned(), setting)
                .await
                .unwrap();
            let seen = follow.kinds().len();
            world.client.send_message(session, "again").await.unwrap();
            let got = outcome(&world, &mut follow, session, seen).await;
            assert_eq!(got, expected, "{script} with {setting}");
        }
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn ensemblrs_own_server_cant_be_set() {
    let world = World::new(fake(50.0), None).await;
    let session = world.open("hello", "go").await.id;
    let refused = world
        .client
        .set_session_connector(session, "ensemblr".to_owned(), ConnectorSetting::Off)
        .await;
    assert!(
        matches!(
            refused,
            Err(ClientError::Daemon(Failure::Agent(
                ensemblr_client::AgentFailure::ConnectorLocked { .. }
            )))
        ),
        "{refused:?}"
    );
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ask_first_call_nobody_answers_is_refused_never_run() {
    let world = World::tweaked(fake(50.0), None, |config| {
        config.tool_gate_hold = std::time::Duration::from_millis(300);
    })
    .await;
    let session = world.open("mcp", "go").await.id;
    let mut follow = world.follow(session).await;
    follow.until_idle().await;
    world
        .client
        .set_session_connector(session, "notes".to_owned(), ConnectorSetting::AskFirst)
        .await
        .unwrap();
    let seen = follow.kinds().len();
    world.client.send_message(session, "again").await.unwrap();

    follow
        .until(|view| view.summary.state == SessionState::AwaitingApproval)
        .await;
    let asked = follow.view.detail.approvals[0].request.clone();
    follow.until_idle().await;

    assert!(follow.view.detail.approvals.is_empty(), "the card stayed");
    let after: Vec<&EntryKind> = follow.kinds().into_iter().skip(seen).collect();
    assert!(
        after.iter().any(|kind| matches!(
            kind,
            EntryKind::ApprovalWithdrawn { request } if *request == asked
        )),
        "{after:?}"
    );
    assert_eq!(
        last_call(&follow, seen),
        Some(Outcome::Refused(RefuseReason::Unanswered))
    );
    assert!(
        !after.iter().any(|kind| matches!(
            kind,
            EntryKind::ToolResult {
                is_error: false,
                ..
            }
        )),
        "the held call ran: {after:?}"
    );
    world.shutdown().await;
}
