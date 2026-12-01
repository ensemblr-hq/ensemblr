//! Naming (spec 11; plan §5.1 #15): a Session's chat tab takes its first
//! message's first line, and the Workspace's first message names the
//! Workspace provisionally, once. An agent names the branch until the user
//! renames the Workspace.

#[allow(
    dead_code,
    reason = "each test binary uses a different part of the support module"
)]
mod support;

use ensemblr_client::{ClientError, Failure, NewWorkspace, SourceRequest};
use support::sessions::{World, eventually, fake};

#[tokio::test(flavor = "multi_thread")]
async fn the_first_message_names_the_session_and_the_workspace_once() {
    let world = World::new(fake(50.0), None).await;
    let placeholder = world.client.list_workspaces(None, false).await.unwrap()[0]
        .name
        .clone();

    let first = world
        .open("hello", "Fix the parser\nIt drops the last token.")
        .await;
    let named = eventually(async || {
        let workspace = world
            .client
            .list_workspaces(None, false)
            .await
            .unwrap()
            .remove(0);
        workspace.naming.provisional.then_some(workspace)
    })
    .await;
    let second = world.open("hello", "Something else entirely").await;

    assert_eq!(first.name.as_deref(), Some("Fix the parser"));
    assert_eq!(second.name.as_deref(), Some("Something else entirely"));
    assert_ne!(named.name, placeholder);
    assert!(
        named.branch.as_str().ends_with("fix-parser"),
        "{}",
        named.branch
    );
    let after = world
        .client
        .list_workspaces(None, false)
        .await
        .unwrap()
        .remove(0);
    assert_eq!((after.name, after.branch), (named.name, named.branch));
    world.shutdown().await;
}

/// Checks the agent’s display name, branch, and one-time naming rule.
#[tokio::test(flavor = "multi_thread")]
async fn set_branch_name_renames_until_the_user_does() {
    let world = World::new(fake(50.0), None).await;

    let named = world
        .client
        .set_branch_name(world.workspace, "octocat/fix-login")
        .await
        .unwrap()
        .summary;
    let again = world
        .client
        .set_branch_name(world.workspace, "octocat/twice")
        .await;
    let project = named.project;
    let other = world
        .client
        .create_workspace(NewWorkspace {
            id: None,
            project,
            source: SourceRequest::DefaultBranch,
            base: None,
            name: None,
            prompt: None,
        })
        .await
        .unwrap()
        .summary
        .id;
    world
        .client
        .rename_workspace(other, Some("Mine".to_owned()), None)
        .await
        .unwrap();
    let refused = world.client.set_branch_name(other, "octocat/agent").await;

    assert_eq!(named.name.as_str(), "Fix login");
    assert_eq!(named.branch.as_str(), "octocat/fix-login");
    assert!(named.naming.named);
    assert!(support::git_ok(
        &world.fixture.root,
        &["rev-parse", "--verify", "refs/heads/octocat/fix-login"]
    ));
    for refused in [again, refused] {
        assert!(
            matches!(refused, Err(ClientError::Daemon(Failure::NotNameable))),
            "{refused:?}"
        );
    }
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn agent_branch_name_uses_configured_prefix() {
    let world = World::new(fake(50.0), Some(r#"{"schemaVersion":1,"app":{"git":{"branchPrefixSource":"custom","branchPrefixCustom":"team/"}}}"#)).await;
    let named = world
        .client
        .set_branch_name(world.workspace, "feature/nested")
        .await
        .unwrap()
        .summary;
    assert_eq!(named.branch.as_str(), "team/feature/nested");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn agent_branch_name_keeps_existing_prefix() {
    let world = World::new(fake(50.0), Some(r#"{"schemaVersion":1,"app":{"git":{"branchPrefixSource":"custom","branchPrefixCustom":"team/"}}}"#)).await;
    let named = world
        .client
        .set_branch_name(world.workspace, "team/feature/nested")
        .await
        .unwrap()
        .summary;
    assert_eq!(named.branch.as_str(), "team/feature/nested");
    world.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn agent_branch_name_uses_github_username() {
    let world = World::new(
        fake(50.0),
        Some(r#"{"schemaVersion":1,"app":{"git":{"branchPrefixSource":"github-username"}}}"#),
    )
    .await;
    let named = world
        .client
        .set_branch_name(world.workspace, "feature")
        .await
        .unwrap()
        .summary;
    assert_eq!(named.branch.as_str(), "octocat/feature");
    world.shutdown().await;
}
