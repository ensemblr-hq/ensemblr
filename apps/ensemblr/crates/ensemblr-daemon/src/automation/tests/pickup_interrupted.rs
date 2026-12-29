//! Starts that were interrupted or lost their ask: what a Workspace left
//! without a Session blocks, and that a short hold never ends a pickup.

use std::sync::Arc;

use ensemblr_core::fleet::MachineKey;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_protocol::{AutomationRequest, LeftOutReason, PickedUpState, RunOutcome};

use super::fixture::{Fixture, name};
use super::pickup::{PICKUP, ended, from_issues, open_silent, pause_at, picking, ready, run};
use super::pickup_publications::join;
use crate::PATIENCE;
use crate::automation::store;
use crate::fleet::runner;
use crate::workspaces::pause::PauseAt;

/// Joins `fixture`'s Machine to a Fleet of its own, selects it there and lets
/// it ask, returning its key.
pub(super) async fn alone(fixture: &Fixture) -> MachineKey {
    let me = join(&fixture.shared).await;
    fixture
        .request(AutomationRequest::SelectMachine {
            repositories: Vec::new(),
            key: Some(me),
            shown: None,
        })
        .await
        .unwrap();
    runner::up_for(&fixture.shared, std::time::Duration::from_secs(31));
    runner::ask(&fixture.shared).await;
    me
}

/// Turns `fixture`'s pickup off between its Workspace and its Session, and
/// returns the Workspace that is left.
async fn interrupted(fixture: &Fixture) -> WorkspaceId {
    fixture.enable_declared("build").await;
    let held = pause_at(fixture, PauseAt::AfterRecord);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;
    store::disable(
        &mut fixture.shared.state.store(),
        fixture.project,
        name("build"),
    )
    .unwrap();
    held.resume.notify_one();
    ended(fixture).await.1.started[0].workspace
}

#[tokio::test]
async fn an_interrupted_workspace_the_user_works_in_blocks_its_issue() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    let workspace = interrupted(&fixture).await;
    open_silent(
        &fixture,
        workspace,
        SessionId::from_uuid(uuid::Uuid::now_v7()),
    )
    .await;

    let (_, report) = run(&fixture).await;

    assert_eq!(report.started, []);
    assert_eq!(
        report.left_out[0].reason,
        LeftOutReason::Taken { workspace }
    );
}

#[tokio::test]
async fn an_empty_interrupted_workspace_frees_its_issue_once_its_report_is_gone() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    let workspace = interrupted(&fixture).await;
    fixture
        .shared
        .state
        .store()
        .local(|sql| Ok(sql.execute("DELETE FROM automation_pickup_runs", [])?))
        .unwrap();

    let (run, report) = run(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started[0].state, PickedUpState::Started);
    assert_ne!(report.started[0].workspace, workspace);
}

#[tokio::test]
async fn an_ask_lost_while_the_workspace_is_made_is_waited_for() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    alone(&fixture).await;
    let held = pause_at(&fixture, PauseAt::AfterMake);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    runner::sources_grew(&fixture.shared);
    held.resume.notify_one();
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started.len(), 1);
    assert_eq!(report.started[0].state, PickedUpState::Started);
    assert_eq!(from_issues(&fixture).len(), 1);
}

#[tokio::test]
async fn the_projects_gate_is_free_while_a_pickup_asks_its_fleet() {
    let fixture = picking(PICKUP).await;
    ready(&fixture, &[(1, "One")]);
    fixture.enable_declared("build").await;
    alone(&fixture).await;
    let held = pause_at(&fixture, PauseAt::AfterRecord);
    fixture.run_now("build").await.unwrap();
    held.reached.notified().await;

    let shared = Arc::clone(&fixture.shared);
    let change = runner::still(&shared, runner::membership(&shared))
        .await
        .unwrap();
    runner::sources_grew(&shared);
    held.resume.notify_one();
    let gate = shared.automations.gate(fixture.project);
    let free = tokio::time::timeout(PATIENCE, gate.lock()).await;
    assert!(free.is_ok(), "the ask held the Project's gate");
    drop(free);
    drop(change);
    let (run, report) = ended(&fixture).await;

    assert_eq!(run.outcome, RunOutcome::Succeeded, "{:?}", run.reason);
    assert_eq!(report.started[0].state, PickedUpState::Started);
}
