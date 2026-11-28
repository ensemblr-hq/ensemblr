use std::collections::BTreeMap;
use std::path::PathBuf;

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent, WorktreeSummary};
use ensemblr_core::bundle::GitOid;
use ensemblr_core::worktree::MergeRefusal;
use ensemblr_core::{BranchName, HarnessId, SessionId, WorktreeId, WorktreeName, WorktreeState};

use super::{Act, Child, WorktreeMark, rows, unavailable};
use crate::model::agents::AgentRow;
use crate::model::chat::ChatTabs;
use crate::model::workspaces::Store;
use crate::model::workspaces::testing::{workspace, workspace_id};
use crate::strings::child_worktrees as words;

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
        path: None,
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

fn placed(store: &Store, refusals: &BTreeMap<WorktreeId, MergeRefusal>) -> Vec<AgentRow> {
    rows(store, &ChatTabs::default(), workspace_id(1), true, refusals)
}

fn none() -> BTreeMap<WorktreeId, MergeRefusal> {
    BTreeMap::new()
}

fn child_of(row: &AgentRow) -> &Child {
    row.child.as_ref().expect("the row carries a mark")
}

#[test]
fn a_session_in_the_root_carries_no_mark() {
    let with_child = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![session(1, 0, None, None, SessionState::Idle)],
    );
    assert_eq!(placed(&with_child, &none())[0].child, None);
    let plain = store(
        Vec::new(),
        vec![session(1, 0, None, Some(1), SessionState::Idle)],
    );
    assert_eq!(placed(&plain, &none())[0].child, None);
}

#[test]
fn a_session_in_a_child_carries_that_childs_name_and_branch() {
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
    let rows = placed(&store, &none());
    assert_eq!(rows.len(), 2, "no header rows");
    let mark = child_of(&rows[1]);
    assert_eq!(
        (mark.name.as_str(), mark.branch.as_str()),
        ("alpha-ui", "you/alpha--alpha-ui")
    );
}

#[test]
fn a_session_in_a_worktree_the_summary_lacks_carries_no_mark() {
    let store = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![session(1, 0, None, Some(9), SessionState::Idle)],
    );
    assert_eq!(placed(&store, &none())[0].child, None);
}

#[test]
fn a_merged_or_discarded_child_marks_only_the_closed_sessions_that_are_listed() {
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
    let rows = placed(&store, &none());
    assert_eq!(rows.len(), 2);
    assert_eq!(child_of(&rows[1]).mark, WorktreeMark::Discarded);
    let hidden = rows_hidden(&store);
    assert_eq!(
        hidden.len(),
        1,
        "hidden closed Sessions leave their mark out too"
    );
}

fn rows_hidden(store: &Store) -> Vec<AgentRow> {
    rows(store, &ChatTabs::default(), workspace_id(1), false, &none())
}

#[test]
fn a_mark_says_working_ready_conflicts_or_idle() {
    let mut busy = child(1, "busy", WorktreeState::Live);
    busy.working = 1;
    busy.ahead = Some(2);
    let mut ready = child(2, "ready", WorktreeState::Live);
    ready.ahead = Some(3);
    let idle = child(3, "idle", WorktreeState::Live);
    let mut conflicted = child(4, "conflicted", WorktreeState::Live);
    conflicted.ahead = Some(1);
    let refusals = BTreeMap::from([(
        wid(4),
        MergeRefusal::Conflicts {
            files: vec!["a.rs".to_owned()],
        },
    )]);
    let sessions = (1..=4)
        .map(|n| session(n, 0, None, Some(n), SessionState::Idle))
        .collect();
    let store = store(vec![busy, ready, idle, conflicted], sessions);
    let marks: Vec<_> = placed(&store, &refusals)
        .iter()
        .map(|row| child_of(row).mark)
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
}

#[test]
fn a_running_session_marks_its_child_working_before_the_count_arrives() {
    let store = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![session(1, 0, None, Some(1), SessionState::Running)],
    );
    assert_eq!(
        child_of(&placed(&store, &none())[0]).mark,
        WorktreeMark::Working
    );
}

#[test]
fn a_refusal_of_a_child_no_longer_live_is_not_kept() {
    let mut closed = session(1, 0, None, Some(1), SessionState::Closed);
    closed.closed_at = Some(500);
    let store = store(
        vec![child(1, "dropped", WorktreeState::Discarded)],
        vec![closed],
    );
    let refusals = BTreeMap::from([(wid(1), MergeRefusal::NotLive)]);
    assert_eq!(child_of(&placed(&store, &refusals)[0]).refusal, None);
}

#[test]
fn the_tooltip_holds_what_the_header_showed() {
    let mut api = child(1, "api", WorktreeState::Live);
    api.ahead = Some(3);
    api.behind = Some(1);
    api.dirty = Some(2);
    let store = store(
        vec![api],
        vec![session(1, 0, None, Some(1), SessionState::Idle)],
    );
    let refusals = BTreeMap::from([(
        wid(1),
        MergeRefusal::Conflicts {
            files: (1..=7).map(|n| format!("f{n}.rs")).collect(),
        },
    )]);
    let rows = placed(&store, &refusals);
    let tip = child_of(&rows[0]).tip();
    let lines: Vec<_> = tip.lines().collect();
    assert_eq!(lines[0], "api \u{b7} The last merge back conflicted");
    assert_eq!(lines[1], "you/alpha--api");
    assert_eq!(
        lines[2],
        "3 ahead \u{b7} 1 behind \u{b7} 2 uncommitted files"
    );
    assert!(lines[3].starts_with("Merging would conflict"));
    assert_eq!(lines[4], "f1.rs, f2.rs, f3.rs, f4.rs, f5.rs and 2 more");
    assert_eq!(lines.len(), 5);
}

#[test]
fn the_worst_tooltip_fits_the_eight_lines_a_tooltip_shows() {
    let child = Child {
        id: wid(1),
        name: "api".to_owned(),
        branch: "you/alpha--api".to_owned(),
        state: WorktreeState::Live,
        mark: WorktreeMark::Conflicts,
        ahead: Some(3),
        behind: Some(1),
        dirty: Some(2),
        refusal: Some(MergeRefusal::Conflicts {
            files: (1..=40).map(|n| format!("f{n}.rs")).collect(),
        }),
    };
    assert!(child.tip().lines().count() <= 8, "{}", child.tip());
}

#[test]
fn a_terminal_needs_a_folder_and_a_reveal_a_local_one() {
    let local = (PathBuf::from("/w"), true);
    let remote = (PathBuf::from("/w"), false);
    assert_eq!(
        unavailable(Act::Terminal, None),
        Some(words::NO_FOLDER.get())
    );
    assert_eq!(unavailable(Act::Reveal, None), Some(words::NO_FOLDER.get()));
    assert_eq!(
        unavailable(Act::Reveal, Some(&remote)),
        Some(words::FOLDER_ELSEWHERE.get())
    );
    assert_eq!(unavailable(Act::Terminal, Some(&remote)), None);
    assert_eq!(unavailable(Act::Reveal, Some(&local)), None);
    assert_eq!(unavailable(Act::Merge, None), None);
    assert_eq!(unavailable(Act::Discard, None), None);
}

#[test]
fn a_clean_tooltip_names_only_the_state_and_the_branch() {
    let store = store(
        vec![child(1, "api", WorktreeState::Live)],
        vec![session(1, 0, None, Some(1), SessionState::Idle)],
    );
    let rows = placed(&store, &none());
    let tip = child_of(&rows[0]).tip();
    assert_eq!(tip.lines().count(), 2, "{tip}");
}

#[test]
fn a_live_childs_menu_offers_four_acts_and_an_ended_childs_none() {
    let merged = WorktreeState::Merged {
        commit: GitOid::parse(&"a".repeat(40)).unwrap(),
    };
    let mut closed = session(2, 0, None, Some(2), SessionState::Closed);
    closed.closed_at = Some(500);
    let store = store(
        vec![
            child(1, "live", WorktreeState::Live),
            child(2, "gone", merged),
        ],
        vec![session(1, 0, None, Some(1), SessionState::Idle), closed],
    );
    let rows = placed(&store, &none());
    assert_eq!(
        child_of(&rows[0]).acts(),
        [Act::Merge, Act::Terminal, Act::Reveal, Act::Discard]
    );
    assert_eq!(child_of(&rows[1]).acts(), []);
    for act in rows_acts() {
        assert!(
            ensemblr_ui::menu::is_title_case(act.label()),
            "{}",
            act.label()
        );
    }
}

#[test]
fn a_tree_split_across_worktrees_stays_one_tree_with_each_row_marked() {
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
    let rows = placed(&store, &none());
    let depths: Vec<_> = rows.iter().map(|row| row.depth).collect();
    assert_eq!(depths, [0, 1, 2], "the tree keeps its nesting");
    let marked: Vec<_> = rows.iter().map(|row| row.child.is_some()).collect();
    assert_eq!(marked, [false, true, false]);
    assert!(
        rows.iter()
            .all(|row| row.hue == rows[0].hue && row.hue.is_some())
    );
}

fn rows_acts() -> [Act; 4] {
    [Act::Merge, Act::Discard, Act::Terminal, Act::Reveal]
}
