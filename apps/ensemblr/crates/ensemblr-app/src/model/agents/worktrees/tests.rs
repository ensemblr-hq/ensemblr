use std::collections::BTreeMap;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent, WorktreeSummary};
use ensemblr_core::bundle::GitOid;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_core::{BranchName, HarnessId, SessionId, WorktreeId, WorktreeName, WorktreeState};

use super::{Group, WorktreeMark, groups};
use crate::model::chat::ChatTabs;
use crate::model::workspaces::Store;
use crate::model::workspaces::testing::{workspace, workspace_id};

fn sid(n: u128) -> SessionId {
    SessionId::from_uuid(uuid::Uuid::from_u128(n))
}

fn wid(n: u128) -> WorktreeId {
    WorktreeId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

fn child(n: u128, name: &str, state: WorktreeState) -> WorktreeSummary {
    WorktreeSummary {
        id: wid(n),
        name: WorktreeName::new(name).unwrap(),
        branch: BranchName::new(format!("you/alpha--{name}")).unwrap(),
        state,
        ahead: None,
        behind: None,
        dirty: None,
        sessions: 0,
        working: 0,
    }
}

fn session(
    n: u128,
    depth: u8,
    parent: Option<u128>,
    worktree: Option<u128>,
    state: SessionState,
) -> SessionSummary {
    SessionSummary {
        depth,
        parent: parent.map(sid),
        worktree: worktree.map(wid),
        rank: format!("{n:04}"),
        ..SessionSummary::new(sid(n), workspace_id(1), HarnessId::ClaudeCode, None, state)
    }
}

fn store(children: Vec<WorktreeSummary>, sessions: Vec<SessionSummary>) -> Store {
    let mut store = Store::default();
    let mut alpha = workspace(1, 1, "alpha");
    alpha.children = children;
    store.apply(WorkspacesEvent::WorkspaceChanged(alpha));
    store.apply(WorkspacesEvent::SessionsChanged(sessions));
    store
}

fn grouped(store: &Store, refusals: &BTreeMap<WorktreeId, MergeRefusal>) -> Vec<Group> {
    groups(store, &ChatTabs::default(), workspace_id(1), true, refusals)
}

fn ids(group: &Group) -> Vec<u128> {
    group
        .rows
        .iter()
        .map(|row| row.session.uuid().as_u128())
        .collect()
}

fn none() -> BTreeMap<WorktreeId, MergeRefusal> {
    BTreeMap::new()
}

#[test]
fn a_workspace_without_children_keeps_its_one_plain_list() {
    let store = store(
        Vec::new(),
        vec![session(1, 0, None, None, SessionState::Idle)],
    );
    let groups = grouped(&store, &none());
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].header, None);
    assert_eq!(ids(&groups[0]), [1]);
    assert_eq!(grouped(&Store::default(), &none()), Vec::new());
}

#[test]
fn the_root_comes_first_with_its_branch_then_each_live_child_in_cut_order() {
    let store = store(
        vec![
            child(1, "alpha-api", WorktreeState::Live),
            child(2, "alpha-ui", WorktreeState::Live),
        ],
        vec![
            session(1, 0, None, None, SessionState::Idle),
            session(2, 0, None, Some(2), SessionState::Idle),
        ],
    );
    let groups = grouped(&store, &none());
    let names: Vec<_> = groups
        .iter()
        .map(|group| group.header.as_ref().unwrap().name.as_str())
        .collect();
    assert_eq!(names, ["Root", "alpha-api", "alpha-ui"]);
    assert_eq!(
        groups[0].header.as_ref().unwrap().branch,
        "you/alpha",
        "the root's branch"
    );
    assert_eq!(ids(&groups[0]), [1]);
    assert!(groups[1].rows.is_empty(), "a live child with no Session");
    assert_eq!(ids(&groups[2]), [2]);
}

#[test]
fn a_merged_or_discarded_child_shows_only_while_its_closed_sessions_are_listed() {
    let merged = WorktreeState::Merged {
        commit: GitOid::parse(&"a".repeat(40)).unwrap(),
    };
    let mut closed = session(3, 0, None, Some(2), SessionState::Closed);
    closed.closed_at = Some(500);
    let store = store(
        vec![
            child(1, "gone", merged),
            child(2, "dropped", WorktreeState::Discarded),
        ],
        vec![session(1, 0, None, None, SessionState::Idle), closed],
    );
    let groups = grouped(&store, &none());
    let marks: Vec<_> = groups
        .iter()
        .map(|group| group.header.as_ref().unwrap().mark)
        .collect();
    assert_eq!(marks, [None, Some(WorktreeMark::Discarded)]);
    // Hidden closed Sessions leave the discarded child out too.
    let hidden = groups_hidden(&store);
    assert_eq!(hidden.len(), 1);
}

fn groups_hidden(store: &Store) -> Vec<Group> {
    groups(store, &ChatTabs::default(), workspace_id(1), false, &none())
}

#[test]
fn a_header_marks_working_ready_conflicts_or_idle() {
    let mut busy = child(1, "busy", WorktreeState::Live);
    busy.working = 1;
    busy.ahead = Some(2);
    let mut ready = child(2, "ready", WorktreeState::Live);
    ready.ahead = Some(3);
    ready.behind = Some(1);
    ready.dirty = Some(4);
    let idle = child(3, "idle", WorktreeState::Live);
    let mut conflicted = child(4, "conflicted", WorktreeState::Live);
    conflicted.ahead = Some(1);
    let refusals = BTreeMap::from([(
        wid(4),
        MergeRefusal::Conflicts {
            files: vec!["a.rs".to_owned()],
        },
    )]);
    let store = store(vec![busy, ready, idle, conflicted], Vec::new());
    let groups = grouped(&store, &refusals);
    let marks: Vec<_> = groups[1..]
        .iter()
        .map(|group| group.header.as_ref().unwrap().mark.unwrap())
        .collect();
    assert_eq!(
        marks,
        [
            WorktreeMark::Working,
            WorktreeMark::Ready,
            WorktreeMark::Idle,
            WorktreeMark::Conflicts
        ]
    );
    let numbers = groups[2].header.as_ref().unwrap();
    assert_eq!(
        (numbers.ahead, numbers.behind, numbers.dirty),
        (Some(3), Some(1), Some(4))
    );
    assert!(groups[4].refusal.is_some());
    assert!(groups[1].refusal.is_none());
}

#[test]
fn a_running_session_marks_its_child_working_before_the_count_arrives() {
    let store = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![session(1, 0, None, Some(1), SessionState::Running)],
    );
    let groups = grouped(&store, &none());
    assert_eq!(
        groups[1].header.as_ref().unwrap().mark,
        Some(WorktreeMark::Working)
    );
}

#[test]
fn a_refusal_of_a_child_no_longer_live_is_not_shown() {
    let store = store(
        vec![child(1, "dropped", WorktreeState::Discarded)],
        Vec::new(),
    );
    let refusals = BTreeMap::from([(wid(1), MergeRefusal::NotLive)]);
    assert_eq!(grouped(&store, &refusals).len(), 1);
}

#[test]
fn a_tree_split_across_worktrees_shows_each_session_in_its_own_group() {
    // An Orchestrator (1) in the root with a Manager (2) in a child, whose
    // Leaf (3) works in the root again.
    let store = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![
            session(1, 0, None, None, SessionState::Running),
            session(2, 1, Some(1), Some(1), SessionState::Running),
            session(3, 2, Some(2), None, SessionState::Running),
        ],
    );
    let groups = grouped(&store, &none());
    assert_eq!(ids(&groups[0]), [1, 3]);
    assert_eq!(ids(&groups[1]), [2]);
    let depths = |group: &Group| group.rows.iter().map(|row| row.depth).collect::<Vec<_>>();
    assert_eq!(
        depths(&groups[0]),
        [0, 0],
        "the Leaf stands at its group's top"
    );
    assert_eq!(depths(&groups[1]), [0]);
    let hues: Vec<_> = groups
        .iter()
        .flat_map(|group| group.rows.iter().map(|row| row.hue))
        .collect();
    assert!(hues.iter().all(|hue| hue.is_some() && *hue == hues[0]));
}

#[test]
fn a_tree_inside_one_worktree_keeps_its_indent() {
    let store = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![
            session(1, 0, None, Some(1), SessionState::Idle),
            session(2, 1, Some(1), Some(1), SessionState::Idle),
        ],
    );
    let groups = grouped(&store, &none());
    let depths: Vec<_> = groups[1].rows.iter().map(|row| row.depth).collect();
    assert_eq!(depths, [0, 1]);
}

#[test]
fn a_session_in_a_worktree_the_summary_lacks_stands_in_the_root() {
    let store = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![session(1, 0, None, Some(9), SessionState::Idle)],
    );
    let groups = grouped(&store, &none());
    assert_eq!(ids(&groups[0]), [1]);
}

#[test]
fn a_childs_folder_follows_its_workspaces_and_its_branch() {
    use std::path::Path;
    let workspace = Path::new("/home/you/.ensemblr/workspaces/concierge/caccini");
    assert_eq!(
        super::folder(workspace, "you/alpha--api"),
        Some(Path::new("/home/you/.ensemblr/worktrees/concierge/caccini/api").to_path_buf())
    );
    assert_eq!(super::folder(workspace, "you/alpha"), None, "no child slug");
    assert_eq!(super::folder(workspace, "a--"), None);
    assert_eq!(
        super::folder(Path::new("/elsewhere/caccini"), "a--b"),
        None,
        "not under workspaces"
    );
}
