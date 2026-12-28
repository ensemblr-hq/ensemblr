//! A Concierge Task's calls at the confirmation (ADR 0304), on paused time:
//! the card with no Workspace, the deadline that covers only the asking, and
//! the card that goes with the Task's token. A token is minted for real, so
//! its lease is the registry's.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ensemblr_bridge::ops::CONCIERGE_LEASE_MS;
use ensemblr_control::{Code, Op, Origin, Reply};
use ensemblr_core::PermissionMode;
use ensemblr_core::control::Lineage;
use ensemblr_core::message::Message;
use ensemblr_core::modes::SessionModes;
use ensemblr_fake_harness::{FakeConfig, Script};
use ensemblr_protocol::{
    ConfirmationKind, ControlFailure, Failure, NewSession, PendingConfirmation, Request, Response,
};
use serde_json::json;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::automation_tests::project;
use super::tests::{call, code, concierge_for, waiting};
use crate::control::ops::workspace::tests::fixture::{Fixture, updates};
use crate::control::{feed, server};

/// A moment before a Task's card goes with the default dispatch timeout, which
/// is after 119 seconds.
const ALMOST: Duration = Duration::from_millis(118_999);

/// A fixture whose app default and Workspace ask before every write, on
/// paused time.
async fn asking() -> Fixture {
    let fixture = Fixture::new().await;
    let mut config = fixture.shared.state.user_config();
    config.permission_mode = Some(PermissionMode::ApprovalRequired);
    fixture.shared.state.set_user_config(config);
    fixture.mode(PermissionMode::ApprovalRequired);
    tokio::time::pause();
    fixture
}

/// `origin` asks to create a Workspace named `name` in the fixture's Project.
fn create(fixture: &Fixture, origin: &Origin, name: &str) -> JoinHandle<Reply> {
    let arguments = json!({ "projectId": project(fixture), "name": name });
    call(&fixture.shared, origin, Op::CreateWorkspace, arguments)
}

/// `origin` sends a follow-up to a Session of the fixture's Workspace.
fn follow_up(fixture: &Fixture, origin: &Origin) -> JoinHandle<Reply> {
    let target = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let arguments = json!({ "agentSessionId": target.to_string(), "prompt": "Go on." });
    call(&fixture.shared, origin, Op::SendFollowUp, arguments)
}

/// The one card waiting once the call raised it.
async fn card(fixture: &Fixture) -> PendingConfirmation {
    let mut pending = waiting(&fixture.shared).await;
    assert_eq!(pending.len(), 1, "one card waits");
    pending.remove(0)
}

/// The refusal's text, when `reply` is one.
fn refusal(reply: &Reply) -> &str {
    reply.as_ref().err().map_or("", |envelope| &envelope.error)
}

/// How many Workspaces the daemon records.
fn workspaces(fixture: &Fixture) -> usize {
    fixture.shared.state.records().workspaces.len()
}

#[tokio::test]
async fn allow_creates_once_and_deny_creates_nothing() {
    let fixture = asking().await;
    let origin = concierge_for(&fixture, "task-1");
    let before = workspaces(&fixture);

    let denied = create(&fixture, &origin, "  Fix the login  ");
    let asked = card(&fixture).await;
    assert_eq!(asked.workspace, None);
    assert_eq!(asked.session, None);
    assert_eq!(
        asked.kind,
        ConfirmationKind::CreateWorkspace {
            task: "Title task-1".to_owned(),
            project: "repo".to_owned(),
            name: "Fix the login".to_owned(),
        }
    );
    assert_eq!(feed::confirming_tasks(&fixture.shared), ["task-1"]);
    feed::answer(&fixture.shared, asked.id, false).unwrap();
    assert_eq!(code(&denied.await.unwrap()), Some(Code::DeniedPermission));
    assert_eq!(workspaces(&fixture), before);
    assert_eq!(
        feed::confirming_tasks(&fixture.shared),
        Vec::<String>::new()
    );

    let allowed = create(&fixture, &origin, "Fix the login");
    let asked = card(&fixture).await;
    feed::answer(&fixture.shared, asked.id, true).unwrap();
    let reply = allowed.await.unwrap().unwrap();
    assert_eq!(reply["name"], "Fix the login", "{reply}");
    assert_eq!(workspaces(&fixture), before + 1);
}

#[tokio::test]
async fn a_project_ensemblr_doesnt_have_asks_nobody() {
    let fixture = asking().await;
    let mut origin = concierge_for(&fixture, "task-1");
    let unknown = ensemblr_core::ProjectId::from_uuid(uuid::Uuid::now_v7());
    if let ensemblr_control::OriginKind::Concierge { projects, .. } = &mut origin.kind {
        projects.push(unknown);
    }
    let mut app = fixture.app();

    let arguments = json!({ "projectId": unknown, "name": "nowhere" });
    let reply = call(&fixture.shared, &origin, Op::CreateWorkspace, arguments)
        .await
        .unwrap();

    assert_eq!(code(&reply), Some(Code::NotFound), "{reply:?}");
    assert_eq!(updates(&mut app), Vec::new(), "no card was raised");
}

#[tokio::test]
async fn read_only_asks_nobody() {
    let fixture = asking().await;
    let mut config = fixture.shared.state.user_config();
    config.permission_mode = Some(PermissionMode::ReadOnly);
    fixture.shared.state.set_user_config(config);
    let origin = concierge_for(&fixture, "task-1");
    let mut app = fixture.app();
    let before = workspaces(&fixture);

    let reply = create(&fixture, &origin, "read only").await.unwrap();

    assert_eq!(code(&reply), Some(Code::DeniedPermission), "{reply:?}");
    assert_eq!(updates(&mut app), Vec::new(), "no card was raised");
    assert_eq!(workspaces(&fixture), before);
}

#[tokio::test]
async fn a_tasks_start_and_follow_up_expire_only_while_asking() {
    let fixture = asking().await;
    let origin = concierge_for(&fixture, "task-1");

    let sent = follow_up(&fixture, &origin);
    let asked = card(&fixture).await;
    tokio::time::advance(ALMOST).await;
    assert_eq!(feed::pending(&fixture.shared).len(), 1);
    tokio::time::advance(Duration::from_millis(1)).await;
    let reply = sent.await.unwrap();
    assert_eq!(code(&reply), Some(Code::DeniedPermission), "{reply:?}");
    assert!(refusal(&reply).contains("didn't answer"), "{reply:?}");
    assert_eq!(feed::pending(&fixture.shared), Vec::new());
    assert_eq!(
        feed::answer(&fixture.shared, asked.id, true).unwrap_err(),
        Failure::Control(ControlFailure::UnknownConfirmation {
            confirmation: asked.id
        }),
        "a late Allow has no card"
    );

    let origin = concierge_for(&fixture, "task-1");
    let workspace = json!({
        "workspaceId": fixture.workspace.to_string(),
        "prompt": "Start.",
        "wait": true,
    });
    let started = call(&fixture.shared, &origin, Op::StartConversation, workspace);
    card(&fixture).await;
    let reply = started.await.unwrap();
    assert!(refusal(&reply).contains("didn't answer"), "{reply:?}");
}

#[tokio::test]
async fn native_blocking_calls_keep_waiting() {
    let fixture = asking().await;
    let origin = fixture.root(SessionModes::OFF);

    let sent = follow_up(&fixture, &origin);
    let asked = card(&fixture).await;
    tokio::time::advance(Duration::from_secs(3_600)).await;

    assert_eq!(feed::pending(&fixture.shared).len(), 1, "still asked");
    feed::answer(&fixture.shared, asked.id, false).unwrap();
    assert_eq!(code(&sent.await.unwrap()), Some(Code::DeniedPermission));
}

#[tokio::test]
async fn a_released_lease_retracts_the_card() {
    let fixture = asking().await;
    let registry = server::registry(&fixture.shared);
    let token = registry
        .mint_concierge("task-1", "Title task-1", vec![project(&fixture)])
        .unwrap();
    let origin = Arc::unwrap_or_clone(registry.resolve(&token.hex()).unwrap());
    let before = workspaces(&fixture);
    let asked = create(&fixture, &origin, "stopped");
    card(&fixture).await;

    assert!(registry.release_concierge(&token.hex()));

    let reply = asked.await.unwrap();
    assert!(
        refusal(&reply).contains("access to Ensemblr ended"),
        "{reply:?}"
    );
    assert_eq!(feed::pending(&fixture.shared), Vec::new());
    assert_eq!(workspaces(&fixture), before);
}

#[tokio::test]
async fn a_late_allow_cannot_run_a_call_whose_lease_was_replaced() {
    let fixture = asking().await;
    let origin = concierge_for(&fixture, "task-1");
    let before = workspaces(&fixture);
    let asked = create(&fixture, &origin, "replaced");
    let card = card(&fixture).await;

    feed::answer(&fixture.shared, card.id, true).unwrap();
    let _replacement = concierge_for(&fixture, "task-1");

    let reply = asked.await.unwrap();
    assert!(
        refusal(&reply).contains("access to Ensemblr ended"),
        "{reply:?}"
    );
    assert_eq!(workspaces(&fixture), before);
}

#[tokio::test]
async fn a_lease_that_runs_out_retracts_the_card() {
    let fixture = asking().await;
    let origin = concierge_for(&fixture, "task-1");
    tokio::time::advance(Duration::from_millis(CONCIERGE_LEASE_MS / 2)).await;
    let asked = create(&fixture, &origin, "lapsed");
    card(&fixture).await;

    tokio::time::advance(Duration::from_millis(CONCIERGE_LEASE_MS / 2)).await;

    let reply = asked.await.unwrap();
    assert!(
        refusal(&reply).contains("access to Ensemblr ended"),
        "{reply:?}"
    );
    assert_eq!(feed::pending(&fixture.shared), Vec::new());
}

#[tokio::test]
async fn a_renewed_lease_keeps_the_card() {
    let fixture = asking().await;
    let registry = server::registry(&fixture.shared);
    let token = registry
        .mint_concierge("task-1", "Title task-1", vec![project(&fixture)])
        .unwrap();
    let origin = Arc::unwrap_or_clone(registry.resolve(&token.hex()).unwrap());
    tokio::time::advance(Duration::from_millis(CONCIERGE_LEASE_MS / 2)).await;
    let asked = create(&fixture, &origin, "renewed");
    let card = card(&fixture).await;

    tokio::time::advance(Duration::from_secs(30)).await;
    assert!(registry.renew_concierge(&token.hex()));
    tokio::time::advance(Duration::from_secs(40)).await;

    assert_eq!(feed::pending(&fixture.shared).len(), 1, "still asked");
    feed::answer(&fixture.shared, card.id, false).unwrap();
    assert!(refusal(&asked.await.unwrap()).contains("declined"));
}

/// A fake turn that outlasts every wait here.
const LONG: &str =
    "{\"step\":\"text\",\"literal\":\"Working.\"}\n{\"step\":\"pause\",\"ms\":600000}";

#[tokio::test]
async fn after_an_allow_a_waiting_follow_up_waits_as_long_as_before() {
    let fixture = Fixture::with_config(|config| {
        let script = Script::parse(Path::new("long.jsonl"), LONG).unwrap();
        config.fake = Some(FakeConfig::new([("long".to_owned(), script)].into()));
    })
    .await;
    let new = NewSession {
        prompt_id: None,
        id: None,
        workspace: fixture.workspace,
        model: Some("fake/long".to_owned()),
        thinking: None,
        prompt: Some(Message::text("Work.")),
        modes: None,
        linked: Vec::new(),
        worktree: None,
    };
    let started = crate::ops::handle(&fixture.shared, Request::StartSession(new)).await;
    let Ok(Response::SessionStarted { summary }) = started else {
        panic!("{started:?}");
    };
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = concierge_for(&fixture, "task-1");
    tokio::time::pause();
    let arguments =
        json!({ "agentSessionId": summary.id.to_string(), "prompt": "And me.", "wait": true });

    let sent = call(&fixture.shared, &origin, Op::SendFollowUp, arguments);
    let asked = card(&fixture).await;
    tokio::time::advance(ALMOST).await;
    let allowed = Instant::now();
    feed::answer(&fixture.shared, asked.id, true).unwrap();
    let reply = sent.await.unwrap();

    assert!(reply.is_ok(), "{reply:?}");
    assert!(
        allowed.elapsed() > Duration::from_secs(120),
        "waited past the card's deadline: {:?}",
        allowed.elapsed()
    );
}
