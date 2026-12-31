//! Ensemblr's daemon against the installed, signed-in `muse` (phase 37):
//! `just ensemblr-test-live-muse`. It uses the user's Meta account, so each
//! test is ignored and skips unless `ENSEMBLR_LIVE_MUSE=1`; CI never runs it.
//! The model is `ENSEMBLR_LIVE_MUSE_MODEL`, else Muse's cheapest, and every
//! Session starts with Contributor mode off. A subscription allows few
//! prompts, so the three tests send six together, plus a title for each
//! Session when only Muse is ready.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers outside the #[test] functions fail the test when muse misbehaves"
)]

use crate::support;
use crate::support::Fixture;
use crate::support::live;
use ensemblr_client::{Client, NewSession, SessionState};
use ensemblr_core::config::patch::ConfigChange;
use ensemblr_core::config::spec::SettingId;
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::permission::PermissionMode;
use ensemblr_core::timeline::{EntryKind, TimelineEntry, TurnFailure};
use ensemblr_core::{HarnessId, SessionId, ThinkingLevel, WorkspaceId};
use ensemblr_daemon::{Config, Daemon};

/// Muse's cheapest model on Meta's price page.
const CHEAPEST: &str = "muse-ember-1.1";

/// A daemon on `fixture` with Contributor mode off, and its client.
async fn start(fixture: &Fixture) -> (Daemon, Client) {
    let daemon = Daemon::start(Config {
        harnesses: true,
        ..fixture.config()
    })
    .await
    .unwrap();
    let client = Client::connect(daemon.socket(), "live test").await.unwrap();
    client
        .patch_config(vec![ConfigChange {
            id: SettingId::MuseContributorMode,
            value: Some(serde_json::json!("off")),
        }])
        .await
        .unwrap();
    live::ready(&client, HarnessId::Muse).await;
    (daemon, client)
}

/// Opens a Muse Session at Low thinking with `prompt` as its first message.
async fn open(
    client: &Client,
    workspace: WorkspaceId,
    modes: Option<SessionModes>,
    prompt: &str,
) -> SessionId {
    let id = std::env::var("ENSEMBLR_LIVE_MUSE_MODEL").unwrap_or_else(|_| CHEAPEST.to_owned());
    let summary = client
        .open_session(NewSession {
            prompt_id: None,
            id: None,
            workspace,
            model: Some(format!("{}/{id}", HarnessId::Muse.word())),
            thinking: Some(ThinkingLevel::Low),
            prompt: Some(Message::text(prompt)),
            modes,
            linked: Vec::new(),
            worktree: None,
        })
        .await
        .unwrap();
    assert_eq!(summary.harness, HarnessId::Muse);
    summary.id
}

/// Says on stderr what the real model sent that the fake one can't show: how
/// many of `entries` are thinking.
fn record_thinking(entries: &[TimelineEntry]) {
    let thinking = entries
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::Thinking { .. }))
        .count();
    eprintln!(
        "muse live: {thinking} thinking entries of {}",
        entries.len()
    );
}

#[tokio::test]
#[ignore = "spends the user's Meta account: just ensemblr-test-live-muse"]
async fn a_muse_session_answers_resumes_asks_refuses_and_branches() {
    if !live::enabled("ENSEMBLR_LIVE_MUSE") {
        return;
    }
    let fixture = Fixture::new();
    let (daemon, client) = start(&fixture).await;
    let workspace = live::workspace(&client, &fixture).await;
    let session = open(&client, workspace, None, "Reply with exactly: pong").await;
    let first = live::settle(&client, session).await;
    assert!(
        live::said(&first).to_lowercase().contains("pong"),
        "{first:#?}"
    );
    daemon.shutdown().await;

    let (daemon, client) = start(&fixture).await;
    client
        .set_permission_mode(workspace, Some(PermissionMode::ApprovalRequired))
        .await
        .unwrap();
    let code_word = uuid::Uuid::now_v7().simple().to_string();
    let subscription = client.subscribe_session(session).await.unwrap();
    client
        .send_message(
            session,
            &format!(
                "First say what you replied last time, and repeat this code word: {code_word}. \
                 Don't save it to any memory. Then create a file named approved.txt containing hi."
            ),
        )
        .await
        .unwrap();
    let approvals = live::wait_for_turn(
        &client,
        subscription,
        true,
        "resume and approved write",
        live::APPROVAL_LIMIT,
    )
    .await;
    assert!(approvals > 0, "the write never asked for approval");
    let resumed = client
        .read_timeline(session, None, 500)
        .await
        .unwrap()
        .entries;
    let answer = live::said(&resumed).to_lowercase();
    assert!(
        answer.matches("pong").count() >= 2,
        "the resumed Session forgot its first reply: {resumed:#?}"
    );
    let worktree = fixture.worktree(&live::summary_of(&client, workspace).await);
    assert!(worktree.join("approved.txt").exists(), "{resumed:#?}");

    live::refuses_a_write(&client, &fixture, workspace, session).await;
    live::branches(&client, session, &resumed, &code_word).await;
    record_thinking(&resumed);
    daemon.shutdown().await;
}

#[tokio::test]
#[ignore = "spends the user's Meta account: just ensemblr-test-live-muse"]
async fn muse_submits_its_plan_through_the_control_tool() {
    if !live::enabled("ENSEMBLR_LIVE_MUSE") {
        return;
    }
    let fixture = Fixture::new();
    let (daemon, client) = start(&fixture).await;
    let workspace = live::workspace(&client, &fixture).await;
    let session = open(
        &client,
        workspace,
        Some(SessionModes {
            plan: true,
            afk: false,
        }),
        "This is a Plan Mode smoke test. Don't read or run anything. Call the \
         ensemblr_exit_plan_mode tool of the ensemblr MCP server with a short title and a \
         one-step Markdown plan to add a CHANGELOG.",
    )
    .await;
    let subscription = client.subscribe_session(session).await.unwrap();
    live::wait_for_turn(&client, subscription, false, "plan", 0).await;
    let entries = client
        .read_timeline(session, None, 500)
        .await
        .unwrap()
        .entries;
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry.kind, EntryKind::Plan { .. })),
        "{entries:#?}"
    );
    let state = client
        .subscribe_session(session)
        .await
        .unwrap()
        .view()
        .summary
        .state;
    assert_eq!(state, SessionState::AwaitingPlanReview, "{entries:#?}");
    record_thinking(&entries);
    daemon.shutdown().await;
}

#[tokio::test]
#[ignore = "spends the user's Meta account: just ensemblr-test-live-muse"]
async fn stopping_a_muse_turn_interrupts_it() {
    if !live::enabled("ENSEMBLR_LIVE_MUSE") {
        return;
    }
    let fixture = Fixture::new();
    let (daemon, client) = start(&fixture).await;
    let workspace = live::workspace(&client, &fixture).await;
    let session = open(
        &client,
        workspace,
        None,
        "Count from 1 to 3000, one number per line, with no other text. Use no tool.",
    )
    .await;
    let mut subscription = client.subscribe_session(session).await.unwrap();
    let mut view = subscription.view().clone();
    tokio::time::timeout(support::PATIENCE, async {
        while view.summary.state != SessionState::Running {
            match subscription.next().await.unwrap() {
                ensemblr_client::SessionEvent::Changes(changes) => {
                    for change in changes {
                        support::sessions::fold(&mut view, change);
                    }
                }
                ensemblr_client::SessionEvent::Resync(current)
                | ensemblr_client::SessionEvent::Resubscribed(current) => view = *current,
                ensemblr_client::SessionEvent::Disconnected => {}
            }
        }
    })
    .await
    .unwrap();
    client.interrupt_session(session).await.unwrap();
    live::wait_for_turn(&client, subscription, false, "stop", 0).await;
    let entries = client
        .read_timeline(session, None, 500)
        .await
        .unwrap()
        .entries;
    assert!(
        entries.iter().any(|entry| matches!(
            entry.kind,
            EntryKind::Failure {
                failure: TurnFailure::Interrupted,
                ..
            }
        )),
        "{entries:#?}"
    );
    daemon.shutdown().await;
}
