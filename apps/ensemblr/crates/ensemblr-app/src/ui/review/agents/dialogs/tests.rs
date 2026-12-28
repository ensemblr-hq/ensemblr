//! Merge Back waits for its confirm, from a row's menu and from the picker.

use ensemblr_client::WorktreeSummary;
use ensemblr_core::worktree::{WorktreeName, child_branch};
use ensemblr_core::{BranchName, WorktreeId, WorktreeState};
use ensemblr_ui::dialog::{self, Size};
use gpui::base::Root;
use gpui::{AppContext as _, TestAppContext, VisualTestContext};
use serde_json::{Value, json};

use super::{Choice, Pick, PickChild, act};
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::runtime::{self, Io};
use crate::state::app::AppState;
use crate::state::fake_daemon::{FakeDaemon, done, wait_until};
use crate::state::review::ReviewState;
use crate::ui::chat::view::tests::settle;

/// The one live child of the test's Workspace.
///
/// Returns its summary.
fn child() -> WorktreeSummary {
    let base = BranchName::new("you/fix".to_owned()).unwrap();
    WorktreeSummary {
        id: WorktreeId::from_uuid(uuid::Uuid::from_u128(
            0x0198_0000_0000_7000_8000_0000_0000_0001,
        )),
        name: WorktreeName::new("Docs").unwrap(),
        branch: child_branch(&base, "docs").unwrap(),
        state: WorktreeState::Live,
        ahead: Some(1),
        behind: Some(0),
        dirty: Some(0),
        sessions: 0,
        working: 0,
        path: None,
    }
}

/// The merges `fake` was asked for.
///
/// `fake` is the daemon. Returns the requests.
fn merges(fake: &FakeDaemon) -> Vec<Value> {
    fake.requests("merge_worktree")
}

/// Waits until the confirm is up in `cx`'s window.
fn asking(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    assert!(cx.update(gpui_component::WindowExt::has_active_dialog));
}

#[gpui::test]
fn merge_from_row_and_picker_waits_for_confirmation(cx: &mut TestAppContext) {
    FakeDaemon::allow(cx);
    let mut summary = workspace(1, 1, "One");
    summary.children = vec![child()];
    let subscribed = json!({"ok": {
        "type": "workspaces_subscribed",
        "projects": [serde_json::to_value(project(1, "ensemblr")).unwrap()],
        "workspaces": [serde_json::to_value(summary).unwrap()],
        "sessions": [],
        "harnesses": [],
    }});
    let fake = FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed.clone(),
        _ => done(),
    });
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app =
        cx.new(|cx| AppState::connect(&io, crate::state::app::tests::places(fake.socket()), cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| {
            app.store().workspace(workspace_id(1)).is_some()
        })
    });
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    let review = cx.new(|cx| ReviewState::new(app.clone(), cx));
    let (_, cx) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        Root::new(body, window, cx)
    });
    let docs = Pick {
        id: child().id,
        name: "Docs".to_owned(),
        branch: child().branch.to_string(),
    };

    let row = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            act(
                Choice::Merge,
                (&app, &review),
                workspace_id(1),
                &docs,
                window,
                cx,
            );
        });
        asking(cx);
    };
    row(cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(
        merges(&fake),
        Vec::<Value>::new(),
        "a cancel merges nothing"
    );

    row(cx);
    cx.simulate_keystrokes("enter");
    settle(cx, |_| !merges(&fake).is_empty());

    let picker = cx.update(|_, cx| {
        cx.new(|_| PickChild {
            app: app.clone(),
            review: review.clone(),
            workspace: workspace_id(1),
            choice: Choice::Merge,
            children: vec![docs.clone()],
            chosen: None,
        })
    });
    cx.update(|window, cx| dialog::open(Size::Small, &picker, window, cx));
    cx.run_until_parked();
    picker.update(cx, |picker, _| picker.chosen = Some(docs.clone()));
    cx.update(dialog::submit);
    asking(cx);
    assert_eq!(
        merges(&fake).len(),
        1,
        "the picker waits for the confirm too"
    );
    cx.simulate_keystrokes("enter");
    settle(cx, |_| merges(&fake).len() == 2);
    for merge in merges(&fake) {
        assert_eq!(merge["worktree"], json!(docs.id.to_string()));
    }
}
