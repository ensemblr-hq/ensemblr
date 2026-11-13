//! Create from…'s layout in the dialog: the search field's ring shows
//! whole, and the list shows whole rows on its inset, at the smallest
//! window and a common one.

use ensemblr_client::WorkspacesEvent;
use ensemblr_client::integrations::TrackersEvent;
use ensemblr_ui::dialog::{BODY_FOOT, BODY_TOP, LIST_INSET, RING_ROOM};
use gpui::{AppContext as _, Bounds, Pixels, TestAppContext, VisualTestContext, px, size};

use super::{LIST, ROW, SEARCH, VISIBLE};
use crate::model::create_from::Tab;
use crate::model::workspaces::testing::{project, project_id};
use crate::state::app::{AppState, Feed};

/// Opens Create from… on the Issues tab of a Backlog twice as long as the
/// list, in a window `wide` by `high`, and draws it at rest.
fn issues_open(cx: &mut TestAppContext, wide: f32, high: f32) -> &mut VisualTestContext {
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.simulate_resize(size(px(wide), px(high)));
    window.run_until_parked();
    window.update(|window, cx| {
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.receive(
                Feed::Event(WorkspacesEvent::Resubscribed {
                    projects: vec![project(1, "concierge")],
                    workspaces: Vec::new(),
                    sessions: Vec::new(),
                    harnesses: Vec::new(),
                }),
                cx,
            );
            crate::state::trackers::receive(
                &mut app.trackers.backlog,
                TrackersEvent::Resubscribed {
                    issues: super::testing::long_backlog(),
                    freshness: Vec::new(),
                },
            );
        });
        let dialog = super::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| {
            dialog.receive(Tab::Issues, (Vec::new(), Vec::new()), 0, window, cx);
        });
    });
    window.run_until_parked();
    // One frame mounts the dialog's layer, the next paints it at rest.
    window.update(|window, cx| window.draw(cx).clear(cx));
    window.update(|window, cx| window.draw(cx).clear(cx));
    window
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} was not drawn"))
}

/// The list's last whole row: row [`VISIBLE`] less one.
const LAST_ROW: &str = "create-from-row-6";
const _: () = assert!(VISIBLE == 7, "LAST_ROW names row VISIBLE - 1");

/// The two windows every check runs in: the smallest and a common one.
const WINDOWS: [(f32, f32); 2] = [(960., 600.), (1440., 900.)];

#[gpui::test]
fn the_search_fields_ring_lies_inside_the_dialogs_clip(cx: &mut TestAppContext) {
    for (wide, high) in WINDOWS {
        let window = issues_open(cx, wide, high);
        let field = bounds(window, SEARCH);
        let ring = field.dilate(px(RING_ROOM));
        let body_top = bounds(window, BODY_TOP).top();
        let surface = bounds(window, "dialog-0");
        assert!(
            ring.top() >= body_top,
            "the ring's top {:?} is above the body's clip {body_top:?} at {wide}x{high}",
            ring.top(),
        );
        assert!(ring.left() > surface.left() && ring.right() < surface.right());
        // The room comes out of the inset: the field sits where it did.
        assert_eq!(
            field.top() - surface.top(),
            px(1. + ensemblr_ui::dialog::PADDING)
        );
    }
}

#[gpui::test]
fn the_issue_list_shows_whole_rows_on_its_inset(cx: &mut TestAppContext) {
    for (wide, high) in WINDOWS {
        let window = issues_open(cx, wide, high);
        let frame = bounds(window, LIST);
        let first = bounds(window, "create-from-row-0");
        let last = bounds(window, LAST_ROW);
        let foot = bounds(window, BODY_FOOT);
        let surface = bounds(window, "dialog-0");
        assert_eq!(
            first.top() - frame.top(),
            px(LIST_INSET),
            "at {wide}x{high}"
        );
        assert_eq!(first.size.height, px(ROW));
        // Seven whole rows, the last on the inset above the dialog's foot.
        assert_eq!(last.bottom() - first.top(), px(ROW * 7.));
        assert_eq!(foot.bottom() - last.bottom(), px(LIST_INSET));
        assert!(foot.bottom() <= surface.bottom(), "at {wide}x{high}");
    }
}

/// A daemon with Project 1, no Workspaces and the branch `feature/x`: it
/// makes each Workspace under the id asked for, unless `refuse`.
fn creating_daemon(refuse: bool) -> crate::state::fake_daemon::FakeDaemon {
    use crate::model::workspaces::testing::workspace;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed};
    use serde_json::json;
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(
            &json!([serde_json::to_value(project(1, "concierge")).unwrap()]),
            &json!([]),
        ),
        Some("list_branches") => json!({"ok": {"type": "branches", "branches": [{
            "name": "feature/x", "local": true, "remote": false, "default": false,
            "checked_out": false, "updated": 0,
        }]}}),
        Some("create_workspace") if refuse => json!({"err": {"code": "unsupported"}}),
        Some("create_workspace") => {
            let mut summary = serde_json::to_value(workspace(7, 1, "feature-x")).unwrap();
            summary["id"] = request["id"].clone();
            json!({"ok": {"type": "workspace", "summary": summary, "notices": []}})
        }
        _ => done(),
    })
}

/// Create from… on `fake`'s Project 1, on the Branches tab once its
/// branch came; the app, the dialog, its window and the client's runtime.
fn on_branches<'a>(
    fake: &crate::state::fake_daemon::FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    gpui::Entity<AppState>,
    gpui::Entity<super::CreateFrom>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    use crate::state::fake_daemon::{FakeDaemon, wait_until};
    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let dir = std::env::temp_dir().join("ensemblr-app-test-create-from");
    let places = ensemblr_core::paths::Places {
        root: dir.join("root"),
        config_dir: dir.join("config"),
        data_dir: dir.join("data"),
        socket: fake.socket().to_path_buf(),
    };
    let runtime = crate::runtime::start().expect("the runtime starts");
    let io = crate::runtime::Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places, cx));
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.store().project(project_id(1)).is_some())
    });
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.simulate_resize(size(px(1440.), px(900.)));
    let dialog = window.update(|window, cx| {
        let dialog = super::open(&app, project_id(1), window, cx);
        dialog.update(cx, |dialog, cx| dialog.show_tab(Tab::Branches, window, cx));
        dialog
    });
    crate::ui::chat::view::tests::settle(window, |cx| {
        cx.update(|_, cx| dialog.read(cx).rows.len() == 1)
    });
    (app, dialog, window, runtime)
}

#[gpui::test]
fn create_says_creating_on_its_row_at_once_and_closes_on_the_new_workspace(
    cx: &mut TestAppContext,
) {
    let fake = creating_daemon(false);
    let (app, dialog, window, _runtime) = on_branches(&fake, cx);
    let picked = window.update(|window, cx| {
        dialog.update(cx, |dialog, cx| {
            dialog.act(0, false, window, cx);
            // The same update shows the row's Workspace on its way, and a
            // second Enter makes nothing.
            let (key, picked) = dialog.creating.clone().expect("the row is creating");
            assert_eq!(key.as_ref(), "branch-feature/x");
            dialog.act(0, false, window, cx);
            picked
        })
    });
    crate::ui::chat::view::tests::settle(window, |cx| {
        !cx.update(gpui_component::WindowExt::has_active_dialog)
    });
    let asked = fake.requests("create_workspace");
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["id"], serde_json::to_value(picked).unwrap());
    // Enter continues on the branch itself.
    assert_eq!(
        asked[0]["source"],
        serde_json::json!({"kind": "branch", "name": "feature/x", "duplicate": false})
    );
    let selected = window.update(|_, cx| app.read(cx).selected());
    assert_eq!(selected, Some(picked));
}

#[gpui::test]
fn new_branch_on_a_free_branch_cuts_one_from_its_tip(cx: &mut TestAppContext) {
    let fake = creating_daemon(false);
    let (_app, dialog, window, _runtime) = on_branches(&fake, cx);
    window.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.act(0, true, window, cx)));
    crate::ui::chat::view::tests::settle(window, |_| fake.requests("create_workspace").len() == 1);
    assert_eq!(
        fake.requests("create_workspace")[0]["source"],
        serde_json::json!({"kind": "branch", "name": "feature/x", "duplicate": true})
    );
}

#[gpui::test]
fn a_refused_create_says_why_on_its_row_and_tries_again(cx: &mut TestAppContext) {
    let fake = creating_daemon(true);
    let (_app, dialog, window, _runtime) = on_branches(&fake, cx);
    window.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.act(0, false, window, cx)));
    crate::ui::chat::view::tests::settle(window, |cx| {
        cx.update(|_, cx| dialog.read(cx).failed.is_some())
    });
    window.update(|window, cx| window.draw(cx).clear(cx));
    assert!(window.debug_bounds("create-from-failed-0").is_some());
    let failed = window.update(|_, cx| dialog.read(cx).creating.is_none());
    assert!(failed, "the row takes a press again");
    // Try again asks once more.
    window.update(|window, cx| dialog.update(cx, |dialog, cx| dialog.act(0, false, window, cx)));
    crate::ui::chat::view::tests::settle(window, |_| fake.requests("create_workspace").len() == 2);
}
