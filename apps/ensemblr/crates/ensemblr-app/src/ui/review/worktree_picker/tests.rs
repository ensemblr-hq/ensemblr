//! The worktree picker both All files and Changes share (ADR 0248): it shows
//! only while the Workspace has a live Child worktree, All files lists, follows
//! and reads in the one picked, and a child that ends sends it back to the
//! root.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_client::{DirEntry, DirEntryKind, DirListing, WorkspacesEvent, WorktreeSummary};
use ensemblr_core::bundle::GitOid;
use ensemblr_core::{RepoPath, WorktreeId, WorktreeState};
use gpui::{AppContext as _, Entity, TestAppContext};
use serde_json::{Value, json};

use super::{label, picker};
use crate::command::review::ReviewCommand;
use crate::model::review::PanelTab;
use crate::model::workspaces::testing::{child_worktree, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, wait_until};
use crate::state::review::code_doc::CodeDoc;
use crate::state::review::{Preview, ToChat};
use crate::strings::child_worktrees as words;
use crate::ui::review::commands::{on_file, on_root_file, run};
use crate::ui::review::file_search::FileSearch;
use crate::ui::review::fixtures;
use crate::ui::review::tests::{connected_with, offline, opened};

/// The id of Child worktree `n` of Workspace 1.
fn child_id(n: u128) -> WorktreeId {
    WorktreeId::from_uuid(uuid::Uuid::from_u128(
        0x0194_0000_0000_7000_8000_0000_0000_0c00 + n,
    ))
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
        cx.update(|cx| picker(button, &review, id, false, cx).is_some())
    };
    for tab in [PanelTab::Changes, PanelTab::AllFiles] {
        review.update(cx, |review, cx| {
            review.update_view(id, |view| view.tab = tab, cx);
        });
        assert!(!shown(cx, "changes-worktree"));
        assert!(!shown(cx, "files-worktree"));
    }

    change_children(
        &app,
        vec![child_worktree(
            child_id(1),
            "docs-pass",
            WorktreeState::Live,
        )],
        cx,
    );
    for tab in [PanelTab::Changes, PanelTab::AllFiles] {
        review.update(cx, |review, cx| {
            review.update_view(id, |view| view.tab = tab, cx);
        });
        assert!(shown(cx, "changes-worktree"));
        assert!(shown(cx, "files-worktree"));
    }

    let merged = merged();
    change_children(
        &app,
        vec![child_worktree(child_id(1), "docs-pass", merged)],
        cx,
    );
    assert!(!shown(cx, "files-worktree"), "a merged child has no picker");
}

#[gpui::test]
fn the_label_is_root_or_the_name_of_the_child_shown(cx: &mut TestAppContext) {
    let (app, review) = offline(cx);
    let id = workspace_id(1);
    change_children(
        &app,
        vec![child_worktree(
            child_id(1),
            "docs-pass",
            WorktreeState::Live,
        )],
        cx,
    );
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
    change_children(
        &app,
        vec![child_worktree(
            child_id(1),
            "docs-pass",
            WorktreeState::Live,
        )],
        cx,
    );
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
        with_children(vec![child_worktree(
            child_id(1),
            "docs-pass",
            WorktreeState::Live,
        )]),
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
    change_children(
        &app,
        vec![child_worktree(child_id(1), "docs-pass", merged)],
        cx,
    );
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
    change_children(
        &app,
        vec![child_worktree(
            child_id(1),
            "docs-pass",
            WorktreeState::Live,
        )],
        cx,
    );
    assert!(!review.read_with(cx, |review, _| review.read_only()));
    review.update(cx, |review, cx| {
        review.pick_worktree(id, Some(child_id(1)), cx);
    });
    assert!(review.read_with(cx, |review, _| review.read_only()));
}

#[gpui::test]
fn a_file_found_in_the_root_is_the_roots_whatever_the_picker_shows(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let (app, review) = offline(cx);
    change_children(
        &app,
        vec![child_worktree(child_id(1), "parser", WorktreeState::Live)],
        cx,
    );
    review.update(cx, |review, cx| {
        review.pick_worktree(workspace_id(1), Some(child_id(1)), cx);
    });
    let attached: Rc<RefCell<Vec<String>>> = Rc::default();
    let chat = Rc::clone(&attached);
    cx.update(|cx| {
        cx.subscribe(&review, move |_, event: &ToChat, _| {
            chat.borrow_mut().push(format!("{event:?}"));
        })
        .detach();
    });
    let seen = opened(&review, cx);
    let (_, window) = cx.add_window_view(|_, _| gpui::Empty);
    let search =
        window.update(|window, cx| cx.new(|cx| FileSearch::new(review.clone(), window, cx)));
    let found = ensemblr_client::FileMatch {
        path: "src/merge.rs".into(),
        dir: false,
        positions: Vec::new(),
    };
    search.update(window, |search, cx| {
        search.receive(vec![found], ensemblr_client::IndexState::Ready, cx);
    });
    for attach in [false, true] {
        search.update_in(window, |search, window, cx| {
            assert!(search.choose(attach, window, cx));
        });
        window.run_until_parked();
    }
    let path = RepoPath::parse("src/merge.rs").unwrap();
    window.update(|window, cx| {
        on_root_file(ReviewCommand::OpenDiff, &review, path.clone(), window, cx);
        on_file(ReviewCommand::OpenDiff, &review, path, window, cx);
    });
    assert!(
        matches!(
            seen.borrow().as_slice(),
            [
                Preview::File { worktree: None, .. },
                Preview::Diff { worktree: None, .. },
                Preview::Diff { worktree: Some(row), .. },
            ] if *row == child_id(1)
        ),
        "{:?}",
        seen.borrow()
    );
    assert!(
        matches!(attached.borrow().as_slice(), [one] if one.starts_with("Paths")),
        "{:?}",
        attached.borrow()
    );
}

#[gpui::test]
fn a_root_file_in_front_takes_nothing_from_the_childs_list(cx: &mut TestAppContext) {
    cx.update(gpui_component::init);
    let summary = with_children(vec![child_worktree(
        child_id(1),
        "parser",
        WorktreeState::Live,
    )]);
    let (fake, _runtime, review) =
        connected_with(cx, summary, |_| json!({"err": {"code": "unsupported"}}));
    wait_until(cx, |cx| {
        review.read_with(cx, |review, _| review.shown().workspace.is_some())
    });
    let path = RepoPath::parse("src/merge.rs").unwrap();
    let front = Preview::File {
        workspace: workspace_id(1),
        worktree: None,
        file: ensemblr_client::FileRef::Workspace { path: path.clone() },
    };
    let doc = cx.new(|cx| CodeDoc::offline(review.clone(), front, fixtures::notes_content(), cx));
    review.update(cx, |review, cx| {
        review.pick_worktree(workspace_id(1), Some(child_id(1)), cx);
        review.receive_changes(fixtures::changes(), cx);
        review.set_active(&doc);
    });
    let seen = opened(&review, cx);
    let (_, window) = cx.add_window_view(|window, cx| {
        let empty = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(empty, window, cx)
    });
    window.update(|window, cx| run(ReviewCommand::OpenDiff, &review, window, cx));
    assert!(
        matches!(
            seen.borrow().as_slice(),
            [Preview::Diff { worktree: None, .. }]
        ),
        "{:?}",
        seen.borrow()
    );

    window.update(|window, cx| {
        review.update(cx, |review, cx| {
            review.pick_worktree(workspace_id(1), None, cx);
        });
        run(ReviewCommand::ToggleViewed, &review, window, cx);
        let mut root = fixtures::changes();
        root.viewed = vec![path.clone()];
        review.update(cx, |review, cx| review.receive_changes(root, cx));
        run(ReviewCommand::ToggleViewed, &review, window, cx);
    });
    let marks = || {
        fake.requests("review")
            .iter()
            .filter(|request| request["review"] == "set_viewed")
            .map(|request| request["viewed"].as_bool())
            .collect::<Vec<_>>()
    };
    wait_until(window, |_| !marks().is_empty());
    assert_eq!(marks(), [Some(false)]);
}
