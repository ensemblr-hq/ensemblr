//! The worktree picker both All files and Changes share (ADR 0248): it shows
//! only while the Workspace has a live Child worktree, All files lists, follows
//! and reads in the one picked, and a child that ends sends it back to the
//! root.

use ensemblr_client::{DirEntry, DirEntryKind, DirListing, WorkspacesEvent, WorktreeSummary};
use ensemblr_core::bundle::GitOid;
use ensemblr_core::{BranchName, RepoPath, WorktreeId, WorktreeName, WorktreeState};
use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};

use super::{label, picker};
use crate::model::review::PanelTab;
use crate::model::workspaces::testing::{workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, wait_until};
use crate::strings::child_worktrees as words;
use crate::ui::review::tests::{connected_with, offline};

/// The id of Child worktree `n` of Workspace 1.
fn child_id(n: u128) -> WorktreeId {
    WorktreeId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0c00 + n,
    ))
}

/// Child worktree `n`, named `name`, in `state`.
fn child(n: u128, name: &str, state: WorktreeState) -> WorktreeSummary {
    WorktreeSummary {
        id: child_id(n),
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

/// Workspace 1 holding `children`.
fn with_children(children: Vec<WorktreeSummary>) -> ensemblr_client::WorkspaceSummary {
    let mut summary = workspace(1, 1, "Review the diff");
    summary.children = children;
    summary
}

/// Tells the app Workspace 1 now holds `children`.
fn change_children(
    app: &Entity<AppState>,
    children: Vec<WorktreeSummary>,
    cx: &mut TestAppContext,
) {
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(with_children(children))),
            cx,
        );
    });
}

/// The state of a child merged back.
fn merged() -> WorktreeState {
    WorktreeState::Merged {
        commit: GitOid::parse(&"b".repeat(40)).unwrap(),
    }
}

/// A root listing of one file, `name`.
fn listing(name: &str) -> DirListing {
    DirListing {
        dir: None,
        entries: vec![DirEntry {
            path: RepoPath::parse(name).unwrap(),
            kind: DirEntryKind::File,
            ignored: false,
            large: false,
        }],
        more: 0,
    }
}

/// The worktree each request of `kind` of the review asked for, oldest
/// first, `None` for the root.
fn asked(fake: &FakeDaemon, kind: &str) -> Vec<Option<String>> {
    fake.requests("review")
        .iter()
        .filter(|request| request["review"] == kind)
        .map(|request| request["worktree"].as_str().map(str::to_owned))
        .collect()
}

#[gpui::test]
fn the_picker_shows_on_both_tabs_only_while_a_child_is_live(cx: &mut TestAppContext) {
    let (app, review) = offline(cx);
    let id = workspace_id(1);
    let shown = |cx: &mut TestAppContext, button: &'static str| {
        cx.update(|cx| picker(button, &review, id, cx).is_some())
    };
    for tab in [PanelTab::Changes, PanelTab::AllFiles] {
        review.update(cx, |review, cx| {
            review.update_view(id, |view| view.tab = tab, cx);
        });
        assert!(!shown(cx, "changes-worktree"));
        assert!(!shown(cx, "files-worktree"));
    }

    change_children(&app, vec![child(1, "docs-pass", WorktreeState::Live)], cx);
    for tab in [PanelTab::Changes, PanelTab::AllFiles] {
        review.update(cx, |review, cx| {
            review.update_view(id, |view| view.tab = tab, cx);
        });
        assert!(shown(cx, "changes-worktree"));
        assert!(shown(cx, "files-worktree"));
    }

    let merged = merged();
    change_children(&app, vec![child(1, "docs-pass", merged)], cx);
    assert!(!shown(cx, "files-worktree"), "a merged child has no picker");
}

#[gpui::test]
fn the_label_is_root_or_the_name_of_the_child_shown(cx: &mut TestAppContext) {
    let (app, review) = offline(cx);
    let id = workspace_id(1);
    change_children(&app, vec![child(1, "docs-pass", WorktreeState::Live)], cx);
    let said = |cx: &mut TestAppContext| {
        review.read_with(cx, |review, cx| {
            label(review, id, cx).map(|label| label.to_string())
        })
    };

    assert_eq!(said(cx).as_deref(), Some(words::PICKER_ROOT.get()));
    review.update(cx, |review, cx| {
        review.pick_worktree(id, Some(child_id(1)), cx);
    });
    assert_eq!(said(cx).as_deref(), Some("docs-pass"));
    review.update(cx, |review, cx| review.pick_worktree(id, None, cx));
    assert_eq!(said(cx).as_deref(), Some(words::PICKER_ROOT.get()));
}

#[gpui::test]
fn a_pick_starts_the_files_tree_again(cx: &mut TestAppContext) {
    let (app, review) = offline(cx);
    let id = workspace_id(1);
    change_children(&app, vec![child(1, "docs-pass", WorktreeState::Live)], cx);
    let listed =
        |cx: &mut TestAppContext| review.read_with(cx, |review, _| review.view().tree.listed(None));
    review.update(cx, |review, cx| {
        review.receive_listing(id, listing("README.md"), 0, cx);
    });
    assert_eq!(listed(cx), 1);

    review.update(cx, |review, cx| {
        review.pick_worktree(id, Some(child_id(1)), cx);
    });
    assert_eq!(listed(cx), 0, "the root's files aren't the child's");

    review.update(cx, |review, cx| {
        review.receive_listing(id, listing("child-only.md"), 0, cx);
        review.pick_worktree(id, None, cx);
    });
    assert_eq!(listed(cx), 0, "the child's files aren't the root's");
}

#[gpui::test]
fn all_files_follows_and_lists_the_picked_worktree_and_the_root_again_when_it_ends(
    cx: &mut TestAppContext,
) {
    let (fake, _runtime, review) = connected_with(
        cx,
        with_children(vec![child(1, "docs-pass", WorktreeState::Live)]),
        |request: &Value| match request["review"].as_str() {
            Some("subscribe_files") => {
                json!({"ok": {"type": "review", "review": "files_subscribed"}})
            }
            Some("list_directory") => json!({"ok": {"type": "review", "review": "directory",
                "listing": {"dir": null, "entries": [], "more": 0}}}),
            _ => json!({"err": {"code": "unsupported"}}),
        },
    );
    let id = workspace_id(1);
    let in_child = Some(child_id(1).to_string());
    review.update(cx, |review, cx| {
        review.update_view(id, |view| view.tab = PanelTab::AllFiles, cx);
    });
    wait_until(cx, |_| {
        asked(&fake, "subscribe_files") == [None] && !asked(&fake, "list_directory").is_empty()
    });
    assert!(asked(&fake, "list_directory").iter().all(Option::is_none));

    review.update(cx, |review, cx| {
        review.pick_worktree(id, Some(child_id(1)), cx);
    });
    wait_until(cx, |_| {
        asked(&fake, "subscribe_files").last() == Some(&in_child)
            && asked(&fake, "list_directory").last() == Some(&in_child)
    });

    let app = review.read_with(cx, |review, _| review.app().clone());
    let merged = merged();
    let listed_before = asked(&fake, "list_directory").len();
    change_children(&app, vec![child(1, "docs-pass", merged)], cx);
    wait_until(cx, |_| {
        asked(&fake, "subscribe_files").last() == Some(&None)
            && asked(&fake, "list_directory").len() > listed_before
            && asked(&fake, "list_directory").last() == Some(&None)
    });
    assert_eq!(
        review.read_with(cx, |review, _| review.view().worktree),
        None
    );
}

#[gpui::test]
fn a_child_files_view_is_read_only(cx: &mut TestAppContext) {
    let (app, review) = offline(cx);
    let id = workspace_id(1);
    change_children(&app, vec![child(1, "docs-pass", WorktreeState::Live)], cx);
    assert!(!review.read_with(cx, |review, _| review.read_only()));
    review.update(cx, |review, cx| {
        review.pick_worktree(id, Some(child_id(1)), cx);
    });
    assert!(review.read_with(cx, |review, _| review.read_only()));
}
