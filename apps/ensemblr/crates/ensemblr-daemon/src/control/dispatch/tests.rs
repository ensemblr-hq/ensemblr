//! The dispatcher on a real daemon in a temporary directory (phase 12's
//! §8 test 6, the confirmation half, and the scope and spend through it):
//! Approval required raises one confirmation and the answer runs the call;
//! AFK approves it; a peer and a settings change under AFK are refused; a
//! frontier model asks once per Workspace; a hang-up withdraws the question
//! and refunds the spend; a write may not name another Workspace; a
//! sub-agent's withheld op.

use std::sync::Arc;
use std::time::Duration;

use ensemblr_control::{Code, ConfirmKind, LeaseId, Moment, Op, OpArgs, Origin, OriginKind, Reply};
use ensemblr_core::control::{Lineage, SpawnKind};
use ensemblr_core::modes::SessionModes;
use ensemblr_core::{BoardColumn, PermissionMode};
use ensemblr_policy::Spelling;
use ensemblr_protocol::{ConfirmationKind, ControlUpdate, PendingConfirmation};
use serde_json::{Value, json};

use super::confirm::confirm;
use super::dispatch;
use crate::control::feed;
use crate::control::ops::workspace::tests::fixture::{Fixture, updates};
use crate::shared::Shared;

const AFK: SessionModes = SessionModes {
    plan: false,
    afk: true,
};

fn parsed(op: Op, arguments: Value) -> OpArgs {
    ensemblr_control::args::parse(op, arguments).unwrap()
}

/// Starts `op` for `origin` on its own task.
fn call(
    shared: &Arc<Shared>,
    origin: &Origin,
    op: Op,
    arguments: Value,
) -> tokio::task::JoinHandle<Reply> {
    let (shared, origin, args) = (Arc::clone(shared), origin.clone(), parsed(op, arguments));
    tokio::spawn(async move { dispatch(&shared, &origin, args).await })
}

/// The confirmations waiting once one does, or none after a while.
async fn waiting(shared: &Shared) -> Vec<PendingConfirmation> {
    for _ in 0..200 {
        let pending = feed::pending(shared);
        if !pending.is_empty() {
            return pending;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    Vec::new()
}

fn column(fixture: &Fixture) -> BoardColumn {
    fixture.shared.state.records().workspaces[&fixture.workspace]
        .workspace
        .column
}

fn code(reply: &Reply) -> Option<Code> {
    reply.as_ref().err().map(|envelope| envelope.code)
}

#[tokio::test]
async fn concierge_create_workspace_fails_closed_when_the_app_default_requires_approval() {
    let fixture = Fixture::new().await;
    let mut config = fixture.shared.state.user_config();
    config.permission_mode = Some(PermissionMode::ApprovalRequired);
    fixture.shared.state.set_user_config(config);
    let project = *fixture
        .shared
        .state
        .records()
        .projects
        .keys()
        .next()
        .unwrap();
    let origin = Origin {
        kind: OriginKind::Concierge {
            task: "task-1".to_owned(),
            title: "Concierge task".to_owned(),
            lease: LeaseId::from_bytes([1; 16]),
            projects: vec![project],
        },
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    };

    let before = fixture.shared.state.records().workspaces.len();
    let reply = dispatch(
        &fixture.shared,
        &origin,
        parsed(
            Op::CreateWorkspace,
            json!({"projectId": project, "name": "from-concierge"}),
        ),
    )
    .await;
    assert_eq!(code(&reply), Some(Code::DeniedPermission));
    assert!(
        feed::pending(&fixture.shared).is_empty(),
        "a Concierge has no Workspace in which the app could ask"
    );
    assert_eq!(fixture.shared.state.records().workspaces.len(), before);
}

#[tokio::test]
async fn approval_required_raises_one_confirmation_and_the_answer_runs_the_call() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = fixture.root(SessionModes::OFF);
    let mut app = fixture.app();

    let asked = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "done"}),
    );
    let pending = waiting(&fixture.shared).await;
    assert_eq!(pending.len(), 1);
    let confirmation = &pending[0];
    assert_eq!(confirmation.session, origin.session());
    assert_eq!(
        confirmation.kind,
        ConfirmationKind::ControlWrite {
            op: "setWorkspaceStatus".to_owned()
        }
    );
    assert_eq!(column(&fixture), BoardColumn::InProgress, "nothing ran yet");

    feed::answer(&fixture.shared, confirmation.id, true).unwrap();
    let reply = asked.await.unwrap();
    assert_eq!(reply.unwrap()["status"], "done");
    assert_eq!(column(&fixture), BoardColumn::Done);
    let seen = updates(&mut app);
    assert!(
        matches!(
            seen.as_slice(),
            [
                ControlUpdate::ConfirmationPending { .. },
                ControlUpdate::ConfirmationResolved { .. },
            ]
        ),
        "{seen:#?}"
    );

    let declined = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "backlog"}),
    );
    let pending = waiting(&fixture.shared).await;
    feed::answer(&fixture.shared, pending[0].id, false).unwrap();
    assert_eq!(code(&declined.await.unwrap()), Some(Code::DeniedPermission));
    assert_eq!(
        column(&fixture),
        BoardColumn::Done,
        "a decline changes nothing"
    );
}

#[tokio::test]
async fn afk_approves_a_control_write_and_refuses_a_peer() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = fixture.root(AFK);

    let reply = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "in-review"}),
    )
    .await
    .unwrap();
    assert!(reply.is_ok(), "{reply:?}");
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "nobody was asked"
    );

    let peer = call(
        &fixture.shared,
        &origin,
        Op::StartConversation,
        json!({"prompt": "Review it", "peer": true, "title": "Second opinion"}),
    )
    .await
    .unwrap();
    assert_eq!(code(&peer), Some(Code::DeniedPermission));
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new()
    );
}

#[tokio::test]
async fn afk_refuses_a_settings_change_without_asking() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(AFK);

    // `update_app_settings` is the Concierge's alone, so a Session's call
    // never reaches the confirmation through `dispatch`: ask it directly.
    let moment = Moment {
        plan: false,
        afk: true,
        mode: PermissionMode::ApprovalRequired,
    };
    let reply = confirm(
        &fixture.shared,
        &origin,
        origin.workspace,
        &moment,
        ConfirmKind::AppSettings,
        &parsed(
            Op::UpdateAppSettings,
            json!({"git": {"setUpstreamOnPush": false}}),
        ),
    )
    .await
    .map(|()| Value::Null);

    assert_eq!(code(&reply), Some(Code::DeniedPermission));
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "nobody was asked"
    );
}

#[tokio::test]
async fn a_frontier_model_asks_once_per_workspace() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let start = json!({"prompt": "Think hard", "model": "gpt-6-pro"});

    let first = call(
        &fixture.shared,
        &origin,
        Op::StartConversation,
        start.clone(),
    );
    let pending = waiting(&fixture.shared).await;
    assert_eq!(
        pending[0].kind,
        ConfirmationKind::Frontier {
            model: "gpt-6-pro".to_owned()
        }
    );
    feed::answer(&fixture.shared, pending[0].id, true).unwrap();
    // Past the confirmation, C's handler refuses a model the caller's
    // Harness doesn't run (`invalid-args`), which refunds the spawn.
    assert_eq!(code(&first.await.unwrap()), Some(Code::InvalidArgs));

    let again = call(&fixture.shared, &origin, Op::StartConversation, start)
        .await
        .unwrap();
    assert_eq!(code(&again), Some(Code::InvalidArgs));
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "not asked twice"
    );

    let peer = call(
        &fixture.shared,
        &origin,
        Op::StartConversation,
        json!({"prompt": "x", "peer": true, "title": "Peer", "model": "other-ultra"}),
    );
    let pending = waiting(&fixture.shared).await;
    assert_eq!(
        pending[0].kind,
        ConfirmationKind::Peer {
            title: Some("Peer".to_owned())
        }
    );
    feed::answer(&fixture.shared, pending[0].id, true).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let pending = waiting(&fixture.shared).await;
    assert!(
        matches!(&pending[0].kind, ConfirmationKind::Frontier { model } if model == "other-ultra")
    );
    feed::answer(&fixture.shared, pending[0].id, false).unwrap();
    assert_eq!(code(&peer.await.unwrap()), Some(Code::DeniedPermission));
}

#[tokio::test]
async fn a_confirmation_nobody_answers_ends_with_the_calls_deadline() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let mut config = fixture.shared.state.user_config();
    config.control.dispatch_timeout_ms = 50;
    fixture.shared.state.set_user_config(config);
    let origin = fixture.root(SessionModes::OFF);

    let asked = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "done"}),
    );
    let reply = tokio::time::timeout(Duration::from_secs(5), asked)
        .await
        .expect("the confirmation outlived the call's deadline")
        .unwrap();

    assert_eq!(code(&reply), Some(Code::DeniedPermission), "{reply:?}");
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new(),
        "a late approval has no card to run"
    );
    assert_eq!(column(&fixture), BoardColumn::InProgress);
}

#[tokio::test]
async fn a_caller_that_hangs_up_withdraws_its_question_and_spends_nothing() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let origin = fixture.root(SessionModes::OFF);
    let mut app = fixture.app();
    let tab = json!({"variant": "file", "filePath": "README.md"});

    let asked = call(&fixture.shared, &origin, Op::OpenTab, tab.clone());
    assert_eq!(waiting(&fixture.shared).await.len(), 1);
    asked.abort();
    let _ = asked.await;
    assert_eq!(
        feed::pending(&fixture.shared),
        Vec::<PendingConfirmation>::new()
    );
    let seen = updates(&mut app);
    assert!(
        matches!(
            seen.last(),
            Some(ControlUpdate::ConfirmationResolved { .. })
        ),
        "{seen:#?}"
    );

    // Ten tabs in a minute is the tree's rate; the one dropped didn't count.
    fixture.mode(PermissionMode::WorkspaceTrusted);
    for _ in 0..10 {
        let reply = call(&fixture.shared, &origin, Op::OpenTab, tab.clone())
            .await
            .unwrap();
        assert!(reply.is_ok(), "{reply:?}");
    }
    let eleventh = call(&fixture.shared, &origin, Op::OpenTab, tab)
        .await
        .unwrap();
    assert_eq!(code(&eleventh), Some(Code::DeniedRate));
}

#[tokio::test]
async fn a_write_names_only_its_own_workspace_and_a_read_may_name_another() {
    let fixture = Fixture::new().await;
    let origin = fixture.root(SessionModes::OFF);
    let other = "0190f0e2-6c1e-7b1a-9f00-0000000000ff";

    let write = call(
        &fixture.shared,
        &origin,
        Op::SetWorkspaceStatus,
        json!({"status": "done", "workspaceId": other}),
    )
    .await
    .unwrap();
    assert_eq!(code(&write), Some(Code::DeniedScope));
    let read = call(
        &fixture.shared,
        &origin,
        Op::GetWorkspaceStatus,
        json!({"workspaceId": other}),
    )
    .await
    .unwrap();
    assert_eq!(code(&read), Some(Code::NotFound), "a read passes the scope");
}

#[tokio::test]
async fn a_sub_agent_is_refused_what_is_withheld_from_it() {
    let fixture = Fixture::new().await;
    let root = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let lineage = Lineage::spawned(root, Some(&Lineage::ROOT), true, SpawnKind::Child);
    let manager = fixture.session(lineage, SessionModes::OFF);
    let origin = fixture.origin(manager, lineage);

    for (op, arguments) in [
        (
            Op::LinearCreateComment,
            json!({"issueId": "ENG-1", "commentBody": "x"}),
        ),
        (Op::SetWorkspaceStatus, json!({"status": "done"})),
        (Op::MergePullRequest, json!({})),
    ] {
        let reply = call(&fixture.shared, &origin, op, arguments).await.unwrap();
        assert_eq!(code(&reply), Some(Code::DeniedScope), "{op:?}");
    }
    let read = call(&fixture.shared, &origin, Op::GetWorkspaceStatus, json!({}))
        .await
        .unwrap();
    assert!(read.is_ok());
}

/// A Concierge Task token for `task` linking the fixture's Project.
fn concierge_for(fixture: &Fixture, task: &str) -> Origin {
    let project = *fixture
        .shared
        .state
        .records()
        .projects
        .keys()
        .next()
        .unwrap();
    Origin {
        kind: OriginKind::Concierge {
            task: task.to_owned(),
            title: format!("Title {task}"),
            lease: LeaseId::from_bytes([1; 16]),
            projects: vec![project],
        },
        workspace: None,
        lineage: Lineage::ROOT,
        has_chat_tab: false,
        spelling: Spelling::Mcp,
    }
}

#[tokio::test]
async fn a_concierge_follow_up_asks_in_the_target_workspace_when_it_requires_approval() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let target = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let origin = concierge_for(&fixture, "task-1");

    let asked = call(
        &fixture.shared,
        &origin,
        Op::SendFollowUp,
        json!({"agentSessionId": target.to_string(), "prompt": "Go on."}),
    );
    let pending = waiting(&fixture.shared).await;

    assert_eq!(pending.len(), 1, "the Workspace's app is asked");
    feed::answer(&fixture.shared, pending[0].id, false).unwrap();
    assert_eq!(code(&asked.await.unwrap()), Some(Code::DeniedPermission));
}

#[tokio::test]
async fn a_concierge_follow_up_is_refused_in_a_read_only_target_workspace() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ReadOnly);
    let target = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let origin = concierge_for(&fixture, "task-1");

    let reply = dispatch(
        &fixture.shared,
        &origin,
        parsed(
            Op::SendFollowUp,
            json!({"agentSessionId": target.to_string(), "prompt": "Go on."}),
        ),
    )
    .await;

    assert_eq!(code(&reply), Some(Code::DeniedPermission));
    assert!(
        feed::pending(&fixture.shared).is_empty(),
        "a read only Workspace asks nobody"
    );
}

#[tokio::test]
async fn a_concierge_close_tab_is_refused_in_a_read_only_target_workspace() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ReadOnly);
    let target = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let origin = concierge_for(&fixture, "task-1");

    let reply = dispatch(
        &fixture.shared,
        &origin,
        parsed(Op::CloseTab, json!({"chatTabId": target.to_string()})),
    )
    .await;

    assert_eq!(code(&reply), Some(Code::DeniedPermission));
    assert!(
        feed::pending(&fixture.shared).is_empty(),
        "a read only Workspace asks nobody"
    );
}

#[tokio::test]
async fn a_concierge_close_tab_asks_in_the_target_workspace_when_it_requires_approval() {
    let fixture = Fixture::new().await;
    fixture.mode(PermissionMode::ApprovalRequired);
    let target = fixture.session(Lineage::ROOT, SessionModes::OFF);
    let origin = concierge_for(&fixture, "task-1");

    let asked = call(
        &fixture.shared,
        &origin,
        Op::CloseTab,
        json!({"chatTabId": target.to_string()}),
    );
    let pending = waiting(&fixture.shared).await;

    assert_eq!(pending.len(), 1, "the Workspace's app is asked");
    feed::answer(&fixture.shared, pending[0].id, false).unwrap();
    assert_eq!(code(&asked.await.unwrap()), Some(Code::DeniedPermission));
}
