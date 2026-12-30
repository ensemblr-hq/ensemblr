//! The dispatcher for an automation run (ADR 0251) on a real daemon: the
//! Workspaces it lists and creates, without naming a Project, and its token's
//! life. What it may not call or name is `ensemblr-control`'s matrices'.

use std::sync::Arc;

use ensemblr_control::{Code, Op, Origin, Reply};
use ensemblr_core::{AutomationName, AutomationRunId, ProjectId};
use serde_json::{Value, json};

use super::dispatch;
use super::tests::{code, concierge_for, parsed};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::shared::Shared;

/// The Fixture's one Project.
///
/// It is read from `fixture`'s records.
pub(super) fn project(fixture: &Fixture) -> ProjectId {
    *fixture
        .shared
        .state
        .records()
        .projects
        .keys()
        .next()
        .unwrap()
}

/// A Project the Fixture doesn't have.
fn stranger() -> ProjectId {
    ProjectId::from_uuid(uuid::Uuid::from_u128(0xdead))
}

/// The origin of a run of `project`'s automation.
pub(crate) fn run_of(project: ProjectId) -> Origin {
    let automation = AutomationName::new("factory-dispatch").unwrap();
    let run = AutomationRunId::from_uuid(uuid::Uuid::from_u128(1));
    Origin::for_automation(project, automation, run)
}

/// Runs `script` in the folder of `fixture`'s Project, which must succeed.
async fn in_repo(fixture: &Fixture, script: &str) {
    let status = crate::spawn::script(&fixture.shared.config, script)
        .current_dir(fixture.temp.path().join("repo"))
        .envs(
            fixture
                .shared
                .config
                .git_env
                .iter()
                .map(|(name, value)| (name, value)),
        )
        .status()
        .await
        .unwrap();
    assert!(status.success(), "{script} failed");
}

/// Dispatches `op` with `arguments` for `origin`.
async fn ask(shared: &Arc<Shared>, origin: &Origin, op: Op, arguments: Value) -> Reply {
    dispatch(shared, origin, parsed(op, arguments.clone()), arguments).await
}

#[tokio::test]
async fn list_workspaces_lists_only_the_runs_project() {
    let fixture = Fixture::new().await;
    let own = ask(
        &fixture.shared,
        &run_of(project(&fixture)),
        Op::ListWorkspaces,
        json!({}),
    )
    .await;
    let strange = ask(
        &fixture.shared,
        &run_of(stranger()),
        Op::ListWorkspaces,
        json!({}),
    )
    .await;

    let own = own.unwrap();
    assert_eq!(own["workspaces"].as_array().unwrap().len(), 1, "{own}");
    assert_eq!(
        own["workspaces"][0]["workspaceId"],
        fixture.workspace.to_string()
    );
    assert_eq!(own["omittedWorkspaces"], 0);
    assert_eq!(strange.unwrap()["workspaces"], json!([]));
}

#[tokio::test]
async fn create_workspace_without_a_project_is_the_runs_own_and_every_base_source_creates() {
    let fixture = Fixture::new().await;
    let origin = run_of(project(&fixture));
    let sources = [
        json!({"kind": "base"}),
        json!({"kind": "base", "base": "main"}),
    ];
    for (index, source) in sources.into_iter().enumerate() {
        let reply = ask(
            &fixture.shared,
            &origin,
            Op::CreateWorkspace,
            json!({"name": format!("Item {index}"), "source": source}),
        )
        .await
        .unwrap();
        assert!(
            reply["workspaceId"].is_string() && reply["branch"].is_string(),
            "{reply}"
        );
    }
    let plain = ask(
        &fixture.shared,
        &origin,
        Op::CreateWorkspace,
        json!({"name": "Plain item"}),
    )
    .await
    .unwrap();
    assert!(plain["workspaceId"].is_string());
    assert_eq!(fixture.shared.state.records().workspaces.len(), 4);
}

#[tokio::test]
async fn create_workspace_adopts_a_branch_and_refuses_one_that_is_not_there() {
    let fixture = Fixture::new().await;
    in_repo(&fixture, "git branch feature").await;
    let origin = run_of(project(&fixture));

    let adopted = ask(
        &fixture.shared,
        &origin,
        Op::CreateWorkspace,
        json!({"name": "Adopt it", "source": {"kind": "branch", "branch": "feature"}}),
    )
    .await
    .unwrap();
    assert_eq!(adopted["branch"], "feature");
    let missing = ask(
        &fixture.shared,
        &origin,
        Op::CreateWorkspace,
        json!({"name": "Adopt none", "source": {"kind": "branch", "branch": "nope"}}),
    )
    .await;
    assert_eq!(code(&missing), Some(Code::NotFound), "{missing:?}");
}

#[tokio::test]
async fn create_workspace_on_a_branch_that_is_checked_out_is_a_conflict_naming_who_holds_it() {
    let fixture = Fixture::new().await;
    in_repo(&fixture, "git branch feature && git switch -c held").await;
    let origin = run_of(project(&fixture));
    let adopt = |name: &str, branch: &str| {
        ask(
            &fixture.shared,
            &origin,
            Op::CreateWorkspace,
            json!({"name": name, "source": {"kind": "branch", "branch": branch}}),
        )
    };
    let first = adopt("Adopt it", "feature").await.unwrap();

    let again = adopt("Adopt again", "feature").await.unwrap_err();
    let root = adopt("Adopt held", "held").await.unwrap_err();

    assert_eq!(again.code, Code::Conflict, "{}", again.error);
    let holder = first["name"].as_str().unwrap();
    assert!(again.error.contains(holder), "{}", again.error);
    assert_eq!(root.code, Code::Conflict, "{}", root.error);
    assert!(
        root.error.contains("Project's own folder"),
        "{}",
        root.error
    );
}

#[tokio::test]
async fn create_workspace_source_is_invalid_args_for_a_concierge() {
    let fixture = Fixture::new().await;
    let reply = ask(
        &fixture.shared,
        &concierge_for(&fixture, "task-1"),
        Op::CreateWorkspace,
        json!({
            "projectId": project(&fixture).to_string(),
            "name": "Adopt",
            "source": {"kind": "branch", "branch": "main"},
        }),
    )
    .await;
    assert_eq!(code(&reply), Some(Code::InvalidArgs), "{reply:?}");
}

#[tokio::test]
async fn a_concierge_still_names_its_project() {
    let fixture = Fixture::new().await;
    let origin = concierge_for(&fixture, "task-1");
    let reply = ask(
        &fixture.shared,
        &origin,
        Op::CreateWorkspace,
        json!({"name": "Fix login"}),
    )
    .await;
    assert_eq!(code(&reply), Some(Code::InvalidArgs), "{reply:?}");
}
