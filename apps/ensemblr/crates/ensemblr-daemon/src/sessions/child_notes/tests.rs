//! What a turn's brief says about Child worktrees: a root's line when its
//! live children changed, its note after a merge, a child Session's block.

use ensemblr_core::bundle::GitOid;
use ensemblr_core::control::{Delegation, Lineage, SpawnKind};
use ensemblr_core::events::WorkspaceEvent;
use ensemblr_core::modes::SessionModes;
use ensemblr_core::worktree::WorktreeEvent;

use super::{gather, merged_files};
use crate::control::ops::workspace::tests::fixture::Fixture;

fn manager() -> Lineage {
    Lineage {
        depth: 1,
        delegation: Delegation::Ensemblr,
        spawn: Some(SpawnKind::Child),
        ..Lineage::ROOT
    }
}

fn names(fixture: &Fixture, session: ensemblr_core::SessionId) -> Option<Vec<String>> {
    gather(&fixture.shared, session).live_children
}

#[tokio::test]
async fn a_root_hears_of_its_live_children_when_they_change() {
    let fixture = Fixture::new().await;
    let root = fixture.session(Lineage::ROOT, SessionModes::default());

    assert_eq!(names(&fixture, root), None, "no children, nothing to say");
    fixture.child("parser");
    assert_eq!(names(&fixture, root), Some(vec!["parser".to_owned()]));
    assert_eq!(names(&fixture, root), None, "told once");
    fixture.child("docs");
    let said = names(&fixture, root).unwrap();
    assert_eq!(said.len(), 2, "{said:?}");
}

#[tokio::test]
async fn a_root_with_children_at_its_first_turn_hears_of_them() {
    let fixture = Fixture::new().await;
    fixture.child("parser");
    let root = fixture.session(Lineage::ROOT, SessionModes::default());

    assert_eq!(names(&fixture, root), Some(vec!["parser".to_owned()]));
}

#[tokio::test]
async fn a_merge_is_told_once_with_its_files_and_old_merges_are_not_news() {
    let fixture = Fixture::new().await;
    let old = fixture.child("old");
    let merged = |worktree| {
        let event = WorkspaceEvent::Worktree(WorktreeEvent::Merged {
            worktree,
            commit: GitOid::parse(&"c".repeat(40)).unwrap(),
        });
        crate::workspaces::record(&fixture.shared, fixture.workspace, &event, |_| Ok(())).unwrap();
    };
    merged(old);
    let root = fixture.session(Lineage::ROOT, SessionModes::default());
    assert!(
        gather(&fixture.shared, root).merged.is_empty(),
        "a first turn is a baseline"
    );

    let parser = fixture.child("parser");
    merged(parser);
    merged_files(&fixture.shared, parser, vec!["src/a.rs".to_owned()]);
    let note = gather(&fixture.shared, root).merged;
    assert_eq!(
        note,
        vec![("parser".to_owned(), vec!["src/a.rs".to_owned()])]
    );
    assert!(gather(&fixture.shared, root).merged.is_empty(), "told once");
}

#[tokio::test]
async fn a_session_in_a_child_gets_the_childs_block_and_no_root_notes() {
    let fixture = Fixture::new().await;
    let parser = fixture.child("parser");
    let session = fixture.session_in(Lineage::ROOT, SessionModes::default(), Some(parser));

    let gathered = gather(&fixture.shared, session);
    let merged = gathered.merged_briefs();
    let brief = gathered.brief(&merged);

    let child = brief.child.expect("the child's block");
    assert_eq!(child.name, "parser");
    assert_eq!(child.branch, "control-tests--parser");
    assert!(
        child.folder.ends_with("parser"),
        "{}",
        child.folder.display()
    );
    assert_ne!(child.root_branch, "");
    assert_eq!(brief.live_children, None);
}

#[tokio::test]
async fn a_sub_agent_outside_a_child_hears_nothing() {
    let fixture = Fixture::new().await;
    fixture.child("parser");
    let leaf = fixture.session(manager(), SessionModes::default());

    let gathered = gather(&fixture.shared, leaf);

    assert!(gathered.child.is_none() && gathered.live_children.is_none());
    assert_eq!(gathered.merged.len(), 0);
}
