use std::collections::BTreeMap;

use super::{
    ChildWorktree, MIN_GIT_MERGE_TREE, MergeFacts, MergeRefusal, WorktreeEvent, WorktreeName,
    WorktreeState, child_branch, child_slug, fold, precheck, supports_merge_tree,
};
use crate::bundle::GitOid;
use crate::id::{SessionId, WorktreeId};
use crate::{BranchName, NameProblem};

fn wid(n: u8) -> WorktreeId {
    format!("0192f2a0-7c1e-7d3a-9b4e-1f2a3b4c5d{n:02x}")
        .parse()
        .unwrap()
}

fn sid(n: u8) -> SessionId {
    format!("0192f2a0-7c1e-7d3a-9b4e-2f2a3b4c5d{n:02x}")
        .parse()
        .unwrap()
}

fn oid(c: char) -> GitOid {
    GitOid::parse(&c.to_string().repeat(40)).unwrap()
}

fn cut(id: WorktreeId, name: &str) -> WorktreeEvent {
    WorktreeEvent::Cut {
        worktree: id,
        name: WorktreeName::new(name).unwrap(),
        slug: "slug".to_owned(),
        branch: BranchName::new("ws--slug").unwrap(),
        fork: oid('a'),
        cut_by: None,
    }
}

fn live() -> (WorktreeId, BTreeMap<WorktreeId, ChildWorktree>) {
    let id = wid(1);
    (id, fold(BTreeMap::new(), &cut(id, "First")))
}

#[test]
fn a_cut_adds_a_live_child() {
    let (id, children) = live();
    let child = children.get(&id).unwrap();
    assert_eq!(child.state, WorktreeState::Live);
    assert_eq!(child.name.as_str(), "First");
}

#[test]
fn a_second_cut_of_the_same_id_keeps_the_first() {
    let (id, children) = live();
    let children = fold(children, &cut(id, "Second"));
    assert_eq!(children.len(), 1);
    assert_eq!(children.get(&id).unwrap().name.as_str(), "First");
}

#[test]
fn merged_and_discarded_keep_the_record_with_its_state() {
    let (id, children) = live();
    let merged = fold(
        children.clone(),
        &WorktreeEvent::Merged {
            worktree: id,
            commit: oid('b'),
        },
    );
    assert_eq!(
        merged.get(&id).unwrap().state,
        WorktreeState::Merged { commit: oid('b') }
    );
    let discarded = fold(children, &WorktreeEvent::Discarded { worktree: id });
    assert_eq!(discarded.get(&id).unwrap().state, WorktreeState::Discarded);
}

#[test]
fn the_first_ending_wins() {
    let (id, children) = live();
    let merged = fold(
        children,
        &WorktreeEvent::Merged {
            worktree: id,
            commit: oid('b'),
        },
    );
    let after = fold(merged.clone(), &WorktreeEvent::Discarded { worktree: id });
    assert_eq!(after, merged);
}

#[test]
fn an_ending_of_an_unknown_id_changes_nothing() {
    let (_, children) = live();
    let other = wid(2);
    for event in [
        WorktreeEvent::Merged {
            worktree: other,
            commit: oid('b'),
        },
        WorktreeEvent::Discarded { worktree: other },
    ] {
        assert_eq!(fold(children.clone(), &event), children);
    }
}

#[test]
fn a_name_follows_the_workspace_rule() {
    assert_eq!(WorktreeName::new(""), Err(NameProblem::Empty));
    assert_eq!(WorktreeName::new(".x"), Err(NameProblem::LeadingDot));
    assert_eq!(WorktreeName::new("a/b"), Err(NameProblem::Disallowed));
    assert!(WorktreeName::new("Fix parser").is_ok());
}

#[test]
fn a_slug_is_made_unique_against_the_taken_ones() {
    let name = WorktreeName::new("Fix Parser").unwrap();
    assert_eq!(child_slug(&name, &[]), "fix-parser");
    assert_eq!(child_slug(&name, &["fix-parser"]), "fix-parser-2");
    assert_eq!(
        child_slug(&name, &["fix-parser", "fix-parser-2"]),
        "fix-parser-3"
    );
}

#[test]
fn a_name_with_no_letters_gets_the_fallback_slug() {
    let name = WorktreeName::new("---").unwrap();
    assert_eq!(child_slug(&name, &[]), "worktree");
}

#[test]
fn a_branch_is_the_root_branch_and_the_slug() {
    let root = BranchName::new("octocat/bach").unwrap();
    assert_eq!(
        child_branch(&root, "fix-parser").unwrap().as_str(),
        "octocat/bach--fix-parser"
    );
}

#[test]
fn git_2_38_is_the_first_with_merge_tree() {
    assert_eq!(MIN_GIT_MERGE_TREE, (2, 38));
    for ok in [
        "2.38.0",
        "2.47.1",
        "3.0.0",
        "git version 2.39.3 (Apple Git-146)",
    ] {
        assert!(supports_merge_tree(ok), "{ok}");
    }
    for old in ["2.37.9", "1.99.0", "", "git", "2", "x.y.z"] {
        assert!(!supports_merge_tree(old), "{old}");
    }
}

fn facts() -> MergeFacts {
    MergeFacts {
        busy: vec![sid(1)],
        child_dirty: vec!["a.rs".to_owned()],
        merge_tree_supported: false,
        root_detached: true,
        child_ahead: 0,
    }
}

#[test]
fn precheck_refuses_in_order() {
    let mut facts = facts();
    assert_eq!(precheck(&facts), Err(MergeRefusal::GitTooOld));
    facts.merge_tree_supported = true;
    assert_eq!(precheck(&facts), Err(MergeRefusal::RootDetached));
    facts.root_detached = false;
    assert!(matches!(
        precheck(&facts),
        Err(MergeRefusal::ChildBusy { .. })
    ));
    facts.busy.clear();
    assert!(matches!(
        precheck(&facts),
        Err(MergeRefusal::ChildDirty { .. })
    ));
    facts.child_dirty.clear();
    assert_eq!(precheck(&facts), Err(MergeRefusal::NothingToMerge));
    facts.child_ahead = 2;
    assert_eq!(precheck(&facts), Ok(()));
}

#[test]
fn a_refusal_is_written_as_a_code() {
    let json = serde_json::to_value(MergeRefusal::Conflicts {
        files: vec!["a.rs".to_owned()],
    })
    .unwrap();
    assert_eq!(
        json,
        serde_json::json!({"code": "conflicts", "files": ["a.rs"]})
    );
    let back: MergeRefusal = serde_json::from_value(json).unwrap();
    assert!(matches!(back, MergeRefusal::Conflicts { .. }));
}

#[test]
fn a_worktree_event_survives_the_workspace_event_around_it_through_json() {
    use crate::events::WorkspaceEvent;

    let event = WorkspaceEvent::Worktree(cut(wid(1), "Parser"));

    let json = serde_json::to_string(&event).unwrap();
    let back: WorkspaceEvent = serde_json::from_str(&json).unwrap();

    assert_eq!(back, event);
}
