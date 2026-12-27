//! Tests of the parent module.

use ensemblr_client::WorkspacesEvent;
use ensemblr_core::Lifecycle;

use ensemblr_client::FileRef;
use ensemblr_core::RepoPath;
use ensemblr_core::review::DiffSource;
use ensemblr_core::review::anchor::Side;

use gpui::{AppContext as _, TestAppContext};

use super::{MergeFailure, Preview, ReviewState, still_kept};
use crate::model::View;
use crate::model::workspaces::Store;
use crate::model::workspaces::testing::{workspace, workspace_id};
use crate::state::app::Feed;
use crate::state::fake_daemon::{FakeDaemon, wait_until};

/// Checks that leaving a preview discards its reveal before a document can consume it.
#[gpui::test]
fn changing_the_front_preview_clears_an_unconsumed_reveal(cx: &mut TestAppContext) {
    let app = cx.new(|_| crate::state::app::AppState::offline());
    let review = cx.new(|cx| ReviewState::new(app, cx));
    let preview = Preview::File {
        worktree: None,
        workspace: workspace_id(1),
        file: FileRef::External {
            path: "/example.rs".into(),
        },
    };
    review.update(cx, |review, cx| {
        review.open_at(preview.clone(), 2, cx);
        review.set_front(Some(preview.clone()), cx);
        assert!(review.has_reveal(&preview));
        review.set_front(None, cx);
        assert_eq!(review.take_reveal(&preview), None);
    });
}

#[gpui::test]
fn a_merge_failure_stays_on_the_workspace_it_happened_in(cx: &mut TestAppContext) {
    let app = crate::ui::chat::view::tests::offline(Vec::new(), cx);
    let review = cx.new(|cx| ReviewState::new(app.clone(), cx));
    review.update(cx, |review, cx| {
        let why = MergeFailure {
            why: "not signed in".into(),
            command: None,
        };
        review.set_merge_failure(Some(why), cx);
    });
    let dialog = cx.new(|cx| crate::ui::review::dialogs::MergeDialog::new(review.clone(), cx));
    app.update(cx, |app, cx| app.select(workspace_id(2), cx));
    cx.run_until_parked();

    assert!(review.read_with(cx, |review, _| review.merge_failure().is_none()));
    assert!(matches!(
        dialog.read_with(cx, |dialog, _| format!("{:?}", dialog.step())),
        step if step.starts_with("Failed")
    ));
}

/// Checks that switching to the Board before this Machine's daemon has a
/// client still tells the Environment left behind, and that coming back
/// tells it again.
#[gpui::test]
fn an_environment_left_behind_is_told_without_an_own_client(cx: &mut TestAppContext) {
    let remote = crate::state::app::tests::remote(cx);
    let _review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    let told = |none: bool| {
        remote
            .other
            .requests("review")
            .iter()
            .map(ToString::to_string)
            .filter(|request| request.contains("app_visibility"))
            .filter(|request| request.contains("\"workspace\":null") == none)
            .count()
    };
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    wait_until(cx, |_| told(false) == 1);

    remote.app.update(cx, |app, cx| {
        app.drop_own_client();
        app.show(View::Board, cx);
    });
    wait_until(cx, |_| told(true) == 1);

    remote
        .app
        .update(cx, |app, cx| app.show(View::Workspace, cx));
    wait_until(cx, |_| told(false) == 2);
}

/// Checks that a shown Workspace whose live row reaches this Machine
/// before the source archives it is hidden there and shown here.
#[gpui::test]
fn a_workspace_moved_under_the_same_id_moves_the_visibility_hint(cx: &mut TestAppContext) {
    let remote = crate::state::app::tests::remote(cx);
    let _review = cx.new(|cx| ReviewState::new(remote.app.clone(), cx));
    let shown = serde_json::json!(workspace_id(2)).to_string();
    let told = |daemon: &FakeDaemon, what: &str| {
        daemon
            .requests("review")
            .iter()
            .map(ToString::to_string)
            .filter(|request| request.contains("app_visibility"))
            .filter(|request| request.contains(&format!("\"workspace\":{what}")))
            .count()
    };
    wait_until(cx, |cx| {
        remote.app.read_with(cx, |app, _| {
            app.environments
                .own
                .store
                .workspace(workspace_id(1))
                .is_some()
        })
    });
    remote
        .app
        .update(cx, |app, cx| app.select(workspace_id(2), cx));
    wait_until(cx, |_| told(&remote.other, &shown) == 1);

    remote.app.update(cx, |app, cx| {
        let moved = workspace(2, 1, "moved");
        app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(moved)));
        cx.notify();
    });
    wait_until(cx, |_| {
        told(&remote.other, "null") == 1 && told(&remote.own, &shown) == 1
    });
}

#[test]
fn review_state_is_kept_only_for_live_or_shown_workspaces() {
    let mut store = Store::default();
    store
        .workspaces
        .insert(workspace_id(1), workspace(1, 1, "live"));
    let mut archived = workspace(2, 1, "archived");
    archived.lifecycle = Lifecycle::Archived;
    store.workspaces.insert(workspace_id(2), archived);
    store
        .workspaces
        .insert(workspace_id(3), workspace(3, 1, "removed"));
    let _ = store.apply(WorkspacesEvent::WorkspaceRemoved(workspace_id(3)));

    assert!(still_kept(&store, None, workspace_id(1)));
    assert!(!still_kept(&store, None, workspace_id(2)));
    assert!(!still_kept(&store, None, workspace_id(3)));
    assert!(still_kept(&store, Some(workspace_id(3)), workspace_id(3)));
}

#[test]
fn comments_go_only_on_the_sides_the_daemon_anchors_to() {
    let (workspace, path) = (workspace_id(1), RepoPath::parse("x.rs").unwrap());
    let diff = |source| Preview::Diff {
        worktree: None,
        workspace,
        source,
        path: path.clone(),
    };
    let all = diff(DiffSource::AllChanges);
    assert!(all.anchors(Side::Old) && all.anchors(Side::New));
    let uncommitted = diff(DiffSource::Uncommitted);
    assert!(!uncommitted.anchors(Side::Old) && uncommitted.anchors(Side::New));
    let commit = diff(DiffSource::Commit {
        commit: ensemblr_core::review::CommitId::from_bytes([1; 20]),
    });
    assert!(!commit.anchors(Side::Old) && !commit.anchors(Side::New));
    let conflict = Preview::Conflict {
        workspace,
        path: path.clone(),
    };
    assert!(!conflict.anchors(Side::New));
    let file = Preview::File {
        worktree: None,
        workspace,
        file: FileRef::Workspace { path },
    };
    assert!(file.anchors(Side::New) && !file.anchors(Side::Old));
}
