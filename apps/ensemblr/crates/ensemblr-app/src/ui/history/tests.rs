use ensemblr_client::{WorkState, WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::{Lifecycle, WorkspaceId};
use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use serde_json::json;

use super::{HistoryView, rows};
use crate::command::{Availability, CommandId, Ctx, DisabledReason, LockWorkspace, availability};
use crate::model::View;
use crate::model::workspaces::Store;
use crate::model::workspaces::testing::{project, project_id, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::fake_daemon::{FakeDaemon, done, subscribed, wait_until};
use crate::state::layout::SavedLayout;
use crate::ui::main_window::MainWindow;

#[test]
fn archived_workspaces_are_listed_newest_first_and_live_ones_not() {
    let mut store = Store::default();
    for (n, lifecycle) in [
        (1, Lifecycle::Archived),
        (2, Lifecycle::Live),
        (3, Lifecycle::Archived),
    ] {
        store.workspaces.insert(
            workspace_id(n),
            WorkspaceSummary {
                lifecycle,
                ..workspace(n, 1, "fix-the-login-redirect")
            },
        );
    }
    let listed: Vec<WorkspaceId> = rows(&store, None).iter().map(|row| row.id).collect();
    assert_eq!(listed, [workspace_id(3), workspace_id(1)]);
    assert_eq!(rows(&Store::default(), None), Vec::new());
}

#[test]
fn a_project_s_archive_lists_its_workspaces_alone() {
    let mut store = Store::default();
    for (n, project) in [(1, 1), (2, 2), (3, 1)] {
        store.workspaces.insert(
            workspace_id(n),
            WorkspaceSummary {
                lifecycle: Lifecycle::Archived,
                ..workspace(n, project, "fix-the-login-redirect")
            },
        );
    }
    let of = |project| -> Vec<WorkspaceId> {
        rows(&store, Some(project_id(project)))
            .iter()
            .map(|row| row.id)
            .collect()
    };
    assert_eq!(of(1), [workspace_id(3), workspace_id(1)]);
    assert_eq!(of(2), [workspace_id(2)]);
    assert_eq!(of(3), Vec::<WorkspaceId>::new());
}

/// No row ticked.
const NONE: [WorkspaceId; 0] = [];

/// Workspace `n`, archived in the first Project.
fn archived(n: u128) -> WorkspaceSummary {
    WorkspaceSummary {
        lifecycle: Lifecycle::Archived,
        ..workspace(n, 1, "Old work")
    }
}

/// History over three archived Workspaces, drawn in a window.
fn history(
    cx: &mut TestAppContext,
) -> (
    Entity<AppState>,
    Entity<HistoryView>,
    &mut VisualTestContext,
) {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![archived(1), archived(2), archived(3)],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let view = cx.new(|cx| HistoryView::new(app.clone(), cx));
    let shown = view.clone();
    let (_, window) = cx.add_window_view(move |window, cx| {
        let host = cx.new(|_| Host(shown));
        gpui::base::Root::new(host, window, cx)
    });
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    (app, view, window)
}

/// Clicks the middle of what `selector` names, then draws again.
fn click(window: &mut VisualTestContext, selector: String) {
    let selector: &'static str = selector.leak();
    let at = window
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} draws"))
        .center();
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// The ticked rows' Workspaces, by number.
fn ticked(view: &Entity<HistoryView>, window: &mut VisualTestContext) -> Vec<WorkspaceId> {
    view.read_with(window, |view, _| view.selection.ids().collect())
}

/// `summary` as the daemon says it changed.
fn changed(app: &Entity<AppState>, summary: WorkspaceSummary, window: &mut VisualTestContext) {
    app.update(window, |app, cx| {
        app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)), cx);
    });
    window.run_until_parked();
}

#[gpui::test]
fn a_click_on_a_row_ticks_it_and_a_second_unticks_it(cx: &mut TestAppContext) {
    let (_, view, window) = history(cx);
    let id = workspace_id(2);
    click(window, format!("history-row-{id}"));
    assert_eq!(ticked(&view, window), [id]);
    click(window, format!("history-row-{id}"));
    assert_eq!(ticked(&view, window), NONE);
}

#[gpui::test]
fn a_click_on_a_rows_box_ticks_it_once(cx: &mut TestAppContext) {
    let (_, view, window) = history(cx);
    let id = workspace_id(1);
    click(window, format!("history-tick-{id}"));
    assert_eq!(ticked(&view, window), [id]);
}

#[gpui::test]
fn a_click_on_a_rows_actions_leaves_it_unticked(cx: &mut TestAppContext) {
    let (_, view, window) = history(cx);
    click(window, format!("history-actions-{}", workspace_id(3)));
    assert_eq!(ticked(&view, window), NONE);
}

#[gpui::test]
fn select_all_ticks_every_row_that_can_be_then_none(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    let deleting = WorkspaceSummary {
        state: WorkState::Deleting,
        ..archived(3)
    };
    changed(&app, deleting, window);
    click(window, "history-select-all".to_owned());
    assert_eq!(ticked(&view, window), [workspace_id(1), workspace_id(2)]);
    click(window, "history-select-all".to_owned());
    assert_eq!(ticked(&view, window), NONE);
}

#[gpui::test]
fn a_row_that_turns_busy_or_is_restored_drops_its_tick(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    click(window, "history-select-all".to_owned());
    let restoring = WorkspaceSummary {
        state: WorkState::Restoring,
        ..archived(1)
    };
    changed(&app, restoring, window);
    assert_eq!(ticked(&view, window), [workspace_id(2), workspace_id(3)]);
    let restored = WorkspaceSummary {
        lifecycle: Lifecycle::Live,
        ..archived(2)
    };
    changed(&app, restored, window);
    assert_eq!(ticked(&view, window), [workspace_id(3)]);
}

#[gpui::test]
fn narrowing_history_to_a_project_unticks_every_row(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    click(window, "history-select-all".to_owned());
    app.update(window, |app, cx| app.show_history(Some(project_id(1)), cx));
    window.run_until_parked();
    assert_eq!(ticked(&view, window), NONE);
}

/// `archived(n)`, locked against bulk deletion.
fn locked(n: u128) -> WorkspaceSummary {
    WorkspaceSummary {
        locked: true,
        ..archived(n)
    }
}

#[gpui::test]
fn a_locked_row_cannot_be_ticked_and_select_all_skips_it(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    changed(&app, locked(2), window);
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let id = workspace_id(2);
    click(window, format!("history-row-{id}"));
    click(window, format!("history-tick-{id}"));
    assert_eq!(ticked(&view, window), NONE);
    click(window, "history-select-all".to_owned());
    assert_eq!(ticked(&view, window), [workspace_id(1), workspace_id(3)]);
}

#[gpui::test]
fn locking_a_ticked_row_unticks_it(cx: &mut TestAppContext) {
    let (app, view, window) = history(cx);
    click(window, "history-select-all".to_owned());
    changed(&app, locked(2), window);
    assert_eq!(ticked(&view, window), [workspace_id(1), workspace_id(3)]);
}

#[gpui::test]
fn a_click_on_a_rows_lock_leaves_it_unticked(cx: &mut TestAppContext) {
    let (_, view, window) = history(cx);
    click(window, format!("history-lock-{}", workspace_id(3)));
    assert_eq!(ticked(&view, window), NONE);
}

/// A daemon holding one Project with archived Workspaces 1 to 3, those
/// numbered in `locked` locked. It answers every other request as done.
fn daemon(locked: &'static [u128]) -> FakeDaemon {
    FakeDaemon::start(move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => {
            let workspaces: Vec<WorkspaceSummary> = (1..=3)
                .map(|n| WorkspaceSummary {
                    locked: locked.contains(&n),
                    ..archived(n)
                })
                .collect();
            subscribed(&json!([project(1, "ensemblr")]), &json!(workspaces))
        }
        _ => done(),
    })
}

/// The app following `fake`'s three Workspaces, and the client's runtime.
/// `cx` gets what drawing it needs.
fn app_on(
    fake: &FakeDaemon,
    cx: &mut TestAppContext,
) -> (Entity<AppState>, tokio::runtime::Runtime) {
    FakeDaemon::allow(cx);
    cx.update(|cx| {
        gpui_component::init(cx);
        ensemblr_ui::theme::init(cx);
        cx.set_reduce_motion(true);
    });
    let dir = std::env::temp_dir().join("ensemblr-app-test-history");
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
        app.read_with(cx, |app, _| app.store().workspaces().count() == 3)
    });
    (app, runtime)
}

/// History on `fake`'s Workspaces, in a window dialogs open in; the app,
/// the window and the client's runtime.
fn connected<'a>(
    fake: &FakeDaemon,
    cx: &'a mut TestAppContext,
) -> (
    Entity<AppState>,
    &'a mut VisualTestContext,
    tokio::runtime::Runtime,
) {
    let (app, runtime) = app_on(fake, cx);
    let shown = app.clone();
    let (_, window) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|cx| HistoryView::new(shown, cx));
        let host = cx.new(|_| Host(view));
        gpui::base::Root::new(host, window, cx)
    });
    window.simulate_resize(size(px(1200.), px(800.)));
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    (app, window, runtime)
}

#[gpui::test]
fn a_rows_lock_asks_the_daemon_to_lock_it_and_a_closed_one_to_unlock_it(cx: &mut TestAppContext) {
    let fake = daemon(&[2]);
    let (_, window, _runtime) = connected(&fake, cx);
    click(window, format!("history-lock-{}", workspace_id(1)));
    click(window, format!("history-lock-{}", workspace_id(2)));
    wait_until(window, |_| fake.requests("set_locked").len() == 2);
    let asked: Vec<bool> = fake
        .requests("set_locked")
        .iter()
        .filter_map(|request| request["locked"].as_bool())
        .collect();
    assert!(asked.contains(&true) && asked.contains(&false), "{asked:?}");
}

#[gpui::test]
fn the_bar_deletes_one_ticked_row_as_a_lock_would_refuse(cx: &mut TestAppContext) {
    let fake = daemon(&[]);
    let (_, window, _runtime) = connected(&fake, cx);
    click(window, format!("history-row-{}", workspace_id(2)));
    click(window, "history-delete-selected".to_owned());
    crate::ui::chat::view::tests::press_danger(window);
    wait_until(window, |_| {
        fake.requests("delete_unlocked_workspace").len() == 1
    });
    assert_eq!(fake.requests("delete_workspace").len(), 0);
}

#[gpui::test]
fn the_bar_deletes_many_as_a_lock_would_refuse_and_never_a_locked_one(cx: &mut TestAppContext) {
    let fake = daemon(&[2]);
    let (_, window, _runtime) = connected(&fake, cx);
    click(window, "history-select-all".to_owned());
    click(window, "history-delete-selected".to_owned());
    crate::ui::chat::view::tests::press_danger(window);
    wait_until(window, |_| {
        fake.requests("delete_unlocked_workspace").len() == 2
    });
    assert_eq!(fake.requests("delete_workspace").len(), 0);
}

/// The lock clicked after the removal reaches the daemon after it would
/// have, so once the lock arrives the removals are all in.
#[gpui::test]
fn a_repository_with_a_locked_workspace_offers_no_delete(cx: &mut TestAppContext) {
    for (locked, removals) in [(&[2][..], 0), (&[][..], 1)] {
        let fake = daemon(locked);
        let (app, window, _runtime) = connected(&fake, cx);
        window.update(|window, cx| {
            crate::ui::sidebar::dialogs::delete_project(app, project_id(1), window, cx);
        });
        window.run_until_parked();
        if locked.is_empty() {
            crate::ui::chat::view::tests::press_danger(window);
        } else {
            window.simulate_keystrokes("enter");
            window.run_until_parked();
            assert!(window.update(gpui_component::WindowExt::has_active_dialog));
            assert_eq!(fake.requests("remove_project").len(), 0);
            window.simulate_keystrokes("escape");
            window.run_until_parked();
        }
        click(window, format!("history-lock-{}", workspace_id(1)));
        wait_until(window, |_| fake.requests("set_locked").len() == 1);
        assert_eq!(fake.requests("remove_project").len(), removals);
    }
}

#[gpui::test]
fn the_lock_command_waits_for_a_ticked_row_and_locks_each(cx: &mut TestAppContext) {
    let fake = daemon(&[]);
    let (app, _runtime) = app_on(&fake, cx);
    cx.update(|cx| crate::state::prefs::Prefs::offline(&app, cx));
    let layout = cx.new(|_| crate::state::layout::Layout::in_memory());
    let mut main = None;
    let (_, window) = cx.add_window_view(|window, cx| {
        let chrome = ensemblr_ui::title_bar::Chrome::of(window);
        let view = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
        main = Some(view.clone());
        gpui::base::Root::new(view, window, cx)
    });
    let main = main.expect("the Main window is made");
    app.update(window, |app, cx| app.show(View::History, cx));
    window.simulate_resize(size(px(1200.), px(800.)));
    window.run_until_parked();
    let lock = |window: &mut VisualTestContext| {
        window.update(|_, cx| {
            let ctx = Ctx::of(app.read(cx), &SavedLayout::default(), true, cx);
            availability(CommandId::LockWorkspace, &ctx)
        })
    };
    assert_eq!(
        lock(window),
        Availability::Disabled(DisabledReason::NothingSelected)
    );

    let history = main.read_with(window, |main, _| main.history().clone());
    history.update(window, |history, cx| history.tick_rows(&[0, 2], cx));
    window.run_until_parked();
    assert_eq!(lock(window), Availability::Live);
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    window.dispatch_action(LockWorkspace);
    wait_until(window, |_| fake.requests("set_locked").len() == 2);
    let asked: Vec<bool> = fake
        .requests("set_locked")
        .iter()
        .filter_map(|request| request["locked"].as_bool())
        .collect();
    assert_eq!(asked, [true, true]);

    app.update(window, |app, cx| app.show(View::Board, cx));
    window.run_until_parked();
    assert_eq!(
        lock(window),
        Availability::Disabled(DisabledReason::NothingSelected)
    );
}

/// History filling a window, as the Main window's centre holds it.
struct Host(Entity<HistoryView>);

impl gpui::Render for Host {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        use gpui::Styled as _;
        gpui::ParentElement::child(gpui::div().size_full(), self.0.clone())
    }
}
