//! Continue's note reaches the next brief of each Session, and a worktree
//! that left the Workspace's branch is said so (ADR 0243).

use std::sync::Arc;

use ensemblr_core::control::Lineage;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::review::CommitId;
use ensemblr_core::{BranchName, SessionId, WorkspaceId};

use super::{Merged, tell_sessions};
use crate::control::ops::workspace::tests::fixture::Fixture;
use crate::sessions::modes::preamble;
use crate::workspaces::pause::{Pause, PauseAt};
use crate::{spawn, workspaces};

/// The branch the Workspace owns.
fn owned(fixture: &Fixture) -> BranchName {
    fixture
        .shared
        .state
        .records()
        .workspaces
        .get(&fixture.workspace)
        .map(|entry| entry.workspace.branch.clone())
        .unwrap()
}

/// What `session`'s next turn is told before the user's prompt, the turn
/// reaching the Harness: the Session is then marked told, as the actor does
/// once a send succeeds.
async fn said(fixture: &Fixture, session: SessionId) -> String {
    let turn = preamble(&fixture.shared, session, None).await;
    if let Some(workspace) = turn.continued {
        fixture.shared.agent.continued.told(workspace, session);
    }
    turn.text.unwrap_or_default()
}

/// What `session`'s next turn is told when the send fails: nothing is marked.
async fn said_undelivered(fixture: &Fixture, session: SessionId) -> String {
    preamble(&fixture.shared, session, None)
        .await
        .text
        .unwrap_or_default()
}

/// Runs `script` in the Workspace's worktree.
async fn in_worktree(fixture: &Fixture, script: &str) {
    let config = &fixture.shared.config;
    let status = spawn::script(config, script)
        .current_dir(&fixture.worktree)
        .envs(config.git_env.iter().map(|(name, value)| (name, value)))
        .status()
        .await
        .unwrap();
    assert!(status.success(), "{script}");
}

/// What Continue does once the Workspace sits on its successor: the daemon
/// leaves its Sessions the note.
fn continued(fixture: &Fixture, number: u64) {
    let repo = workspaces::git(&fixture.shared, fixture.workspace).unwrap();
    let merged = Merged {
        head: CommitId::from_bytes([7; 20]),
        number,
    };
    tell_sessions(
        &fixture.shared,
        fixture.workspace,
        &repo,
        &owned(fixture),
        &merged,
        false,
    );
}

/// A root Session of the Workspace, recorded with no Harness behind it.
fn root(fixture: &Fixture) -> SessionId {
    fixture.session(Lineage::ROOT, SessionModes::OFF)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_continued_workspaces_next_turn_carries_the_note_once_per_session() {
    let fixture = Fixture::new().await;
    let (first, second) = (root(&fixture), root(&fixture));
    assert_eq!(said(&fixture, first).await, "");

    continued(&fixture, 112);

    let told = said(&fixture, first).await;
    let branch = owned(&fixture);
    assert!(told.contains("its pull request #112 merged"), "{told}");
    assert!(
        told.contains(&format!("works on branch `{branch}`")),
        "{told}"
    );
    assert!(
        told.contains("open the next pull request from it"),
        "{told}"
    );
    assert_eq!(said(&fixture, first).await, "", "once per Session");
    assert!(
        said(&fixture, second).await.contains("#112"),
        "another Session is told too"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_that_fails_to_send_leaves_the_note_for_the_next_one() {
    let fixture = Fixture::new().await;
    let session = root(&fixture);
    continued(&fixture, 112);

    assert!(said_undelivered(&fixture, session).await.contains("#112"));
    assert!(said(&fixture, session).await.contains("#112"), "told again");
    assert_eq!(said(&fixture, session).await, "", "and then once");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sub_agent_and_a_session_in_a_child_worktree_are_not_told() {
    let fixture = Fixture::new().await;
    let leaf = fixture.session(
        Lineage {
            depth: 2,
            ..Lineage::ROOT
        },
        SessionModes::OFF,
    );
    let in_child = fixture.session_in(
        Lineage::ROOT,
        SessionModes::OFF,
        Some(fixture.child("parser")),
    );
    continued(&fixture, 3);
    assert_eq!(said(&fixture, leaf).await, "");
    assert!(
        !said(&fixture, in_child)
            .await
            .contains("continued this Workspace")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_branch_leaves_no_stale_note() {
    let fixture = Fixture::new().await;
    let session = root(&fixture);
    let repo = workspaces::git(&fixture.shared, fixture.workspace).unwrap();
    let elsewhere = BranchName::new("someone/else".to_owned()).unwrap();
    let merged = Merged {
        head: CommitId::from_bytes([7; 20]),
        number: 9,
    };
    tell_sessions(
        &fixture.shared,
        fixture.workspace,
        &repo,
        &elsewhere,
        &merged,
        true,
    );
    assert!(
        !said(&fixture, session)
            .await
            .contains("continued this Workspace")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_worktree_on_another_branch_is_told_every_turn_until_it_switches_back() {
    let fixture = Fixture::new().await;
    let session = root(&fixture);
    let branch = owned(&fixture);
    assert_eq!(said(&fixture, session).await, "");

    in_worktree(&fixture, "git switch -c fresh").await;

    for _ in 0..2 {
        let told = said(&fixture, session).await;
        assert!(told.contains("This worktree is on `fresh`"), "{told}");
        assert!(
            told.contains(&format!("this Workspace's branch is `{branch}`")),
            "{told}"
        );
        assert!(told.contains(&format!("`git switch {branch}`")), "{told}");
    }
    in_worktree(&fixture, &format!("git switch '{branch}'")).await;
    assert_eq!(said(&fixture, session).await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rename_git_has_and_the_record_lacks_is_no_mismatch() {
    let fixture = Fixture::new().await;
    let session = root(&fixture);
    let before = owned(&fixture);
    let pause = Pause {
        at: PauseAt::BranchRenamed,
        ..Pause::default()
    };
    *fixture.shared.creation_pause.lock().unwrap() = Some(pause.clone());
    let shared = Arc::clone(&fixture.shared);
    let workspace = fixture.workspace;
    let renaming = tokio::spawn(async move {
        workspaces::rename(&shared, workspace, None, Some("see-readme-md".to_owned())).await
    });
    tokio::time::timeout(crate::PATIENCE, pause.reached.notified())
        .await
        .unwrap();
    assert_eq!(owned(&fixture), before);
    assert_ne!(
        workspaces::checked_out_branch(&fixture.shared, workspace).as_deref(),
        Some(before.as_str())
    );

    assert_eq!(said(&fixture, session).await, "");

    pause.resume.notify_one();
    renaming.await.unwrap().unwrap();
    assert_ne!(owned(&fixture), before);
    assert_eq!(said(&fixture, session).await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detached_head_is_no_mismatch() {
    let fixture = Fixture::new().await;
    let session = root(&fixture);
    in_worktree(&fixture, "git checkout --quiet --detach").await;
    assert_eq!(said(&fixture, session).await, "");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_workspace_has_no_head_to_read() {
    let fixture = Fixture::new().await;
    let stranger = WorkspaceId::from_uuid(uuid::Uuid::now_v7());
    assert_eq!(
        workspaces::checked_out_branch(&fixture.shared, stranger),
        None
    );
}
