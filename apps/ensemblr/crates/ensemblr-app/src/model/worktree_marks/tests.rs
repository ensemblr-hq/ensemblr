use ensemblr_client::{SessionState, SessionSummary, WorktreeSummary};
use ensemblr_core::{BranchName, HarnessId, SessionId, WorktreeId, WorktreeName, WorktreeState};

use super::{CHIP_BRANCH, chip, count, cut_middle, of_session};
use crate::model::workspaces::testing::{workspace, workspace_id};

fn session(n: u128) -> SessionSummary {
    SessionSummary::new(
        SessionId::from_uuid(uuid::Uuid::from_u128(n)),
        workspace_id(1),
        HarnessId::ClaudeCode,
        None,
        SessionState::Idle,
    )
}

fn child(n: u128, name: &str, state: WorktreeState, working: u32) -> WorktreeSummary {
    WorktreeSummary {
        id: WorktreeId::from_uuid(uuid::Uuid::from_u128(n)),
        name: WorktreeName::new(name).unwrap(),
        branch: BranchName::new(format!("you/main--{}", name.to_lowercase())).unwrap(),
        path: None,
        state,
        ahead: None,
        behind: None,
        dirty: None,
        sessions: working,
        working,
    }
}

#[test]
fn a_workspace_without_live_children_counts_nothing() {
    let mut summary = workspace(1, 1, "Main");
    assert_eq!(count(&summary), None);
    summary
        .children
        .push(child(1, "Gone", WorktreeState::Discarded, 2));
    assert_eq!(count(&summary), None);
}

#[test]
fn live_children_count_and_a_working_session_in_one_shows() {
    let mut summary = workspace(1, 1, "Main");
    summary
        .children
        .push(child(1, "Auth", WorktreeState::Live, 0));
    summary
        .children
        .push(child(2, "Docs", WorktreeState::Live, 0));
    let idle = count(&summary).unwrap();
    assert_eq!((idle.live, idle.working), (2, false));
    summary
        .children
        .push(child(3, "Ui", WorktreeState::Live, 1));
    let busy = count(&summary).unwrap();
    assert_eq!((busy.live, busy.working), (3, true));
}

#[test]
fn a_session_finds_its_own_child_and_a_root_session_none() {
    let mut summary = workspace(1, 1, "Main");
    summary
        .children
        .push(child(1, "Auth", WorktreeState::Live, 0));
    let mut inside: SessionSummary = session(1);
    inside.worktree = Some(summary.children[0].id);
    assert_eq!(of_session(&summary, &inside).unwrap().name.as_str(), "Auth");
    assert!(of_session(&summary, &session(2)).is_none());
}

#[test]
fn the_chip_names_the_child_branch_then_the_root_s() {
    let mut summary = workspace(1, 1, "Main");
    summary
        .children
        .push(child(1, "Auth", WorktreeState::Live, 0));
    assert_eq!(
        chip(&summary.children[0], &summary),
        "you/main--auth \u{2192} you/main"
    );
}

#[test]
fn a_long_branch_loses_its_middle_in_the_chip() {
    let shown = cut_middle(
        "you/fix-the-status-marks-in-the-sidebar-and-the-board",
        CHIP_BRANCH,
    );
    assert_eq!(shown.chars().count(), CHIP_BRANCH);
    assert!(
        shown.starts_with("you/fix") && shown.ends_with("the-board"),
        "{shown}"
    );
}
