mod removal;

use ensemblr_client::WorkspacesEvent;
use gpui::{AppContext as _, Entity, TestAppContext};

use super::{OpenPopover, Sidebar};
use crate::model::sidebar::Row;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;

fn sidebar(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<Sidebar>) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![workspace(1, 1, "One"), workspace(2, 1, "Two")],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    let sidebar = cx.new(|cx| Sidebar::new(app.clone(), layout, cx));
    (app, sidebar)
}

#[gpui::test]
fn the_list_follows_the_store(cx: &mut TestAppContext) {
    let (app, sidebar) = sidebar(cx);
    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(sidebar.rows.len(), 3);
        assert_eq!(sidebar.list.item_count(), 3);
    });

    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(3, 1, "Three"))),
            cx,
        );
    });

    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(sidebar.list.item_count(), 4);
        assert_eq!(
            sidebar.rows.last(),
            Some(&Row::Workspace {
                id: workspace_id(3),
                pinned: false
            })
        );
    });
}

/// A window with gpui-component's root, so dialogs open in it.
fn dialog_window(cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    cx.update(gpui_component::init);
    cx.update(ensemblr_ui::theme::init);
    let (_, window) = cx.add_window_view(|window, cx| {
        let body = cx.new(|_| gpui::Empty);
        gpui::base::Root::new(body, window, cx)
    });
    window.run_until_parked();
    window
}

#[gpui::test]
fn rename_opens_with_the_name_ready_to_type_over(cx: &mut TestAppContext) {
    let window = dialog_window(cx);
    let app = window.update(|_, cx| cx.new(|_| AppState::offline()));
    let input = window
        .update(|window, cx| super::dialogs::rename(app, &workspace(1, 1, "One"), window, cx));
    window.run_until_parked();
    window.simulate_input("Two");
    window.run_until_parked();
    assert_eq!(
        window.update(|_, cx| input.read(cx).value().to_string()),
        "Two"
    );

    window.simulate_keystrokes("escape");
    window.run_until_parked();
    assert!(
        !window.update(gpui_component::WindowExt::has_active_dialog),
        "Escape in the field cancels"
    );
}

/// Board, History and the Workspace rows take the shared nav row's frame,
/// gap and fills, as Settings' nav does; the Workspace rows' gap is a
/// notch more than it.
#[test]
fn sidebar_rows_draw_the_shared_nav_row() {
    let nav = include_str!("nav.rs");
    assert!(nav.contains("nav_row::frame("));
    assert!(nav.contains("nav_row::list()"));
    let rows = include_str!("rows.rs");
    for part in [
        "nav_row::GAP",
        "nav_row::INSET",
        "nav_row::hover_bg(",
        "nav_row::selected_bg(",
    ] {
        assert!(rows.contains(part), "rows.rs misses {part}");
    }
    let settings = include_str!("../settings/nav.rs");
    assert!(settings.contains("ensemblr_ui::settings_parts::nav"));
}

/// The Main window on the crowded fixtures, its sidebar open, at `width`
/// by `height`, drawn.
fn crowded_window(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
) -> &mut gpui::VisualTestContext {
    crowded_app_window(cx, width, height).1
}

/// [`crowded_window`] and the app it shows.
fn crowded_app_window(
    cx: &mut TestAppContext,
    width: f32,
    height: f32,
) -> (Entity<AppState>, &mut gpui::VisualTestContext) {
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let app = cx.new(|_| crate::ui::snapshots::fixtures::crowded());
    let shown = app.clone();
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.open.sidebar = true, cx);
    });
    let chrome = crate::ui::testing::linux();
    let (_, window) = cx.add_window_view(|window, cx| {
        let main =
            cx.new(|cx| crate::ui::main_window::MainWindow::new(app, layout, chrome, window, cx));
        gpui::base::Root::new(main, window, cx)
    });
    window.update(|window, _| {
        window.resize(gpui::size(gpui::px(width), gpui::px(height)));
        window.activate_window();
    });
    ensemblr_ui::probe::clear();
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    (shown, window)
}

/// A click at a row's top right, where its change stats sit and the pin
/// and menu cover them under the pointer, selects the row: only the two
/// buttons keep a press to themselves.
#[gpui::test]
fn a_click_beside_the_row_actions_selects_the_row(cx: &mut TestAppContext) {
    let (app, window) = crowded_app_window(cx, 1440., 900.);
    let selected = window.update(|_, cx| app.read(cx).selected().map(|id| id.to_string()));
    let (id, at) = ensemblr_ui::probe::names()
        .iter()
        .find_map(|name| {
            let id = name.strip_prefix("workspace-")?;
            let row = ensemblr_ui::probe::bounds(name)?;
            let pin = ensemblr_ui::probe::bounds(&format!("pin-{id}"))?;
            // A row in full view that isn't selected yet.
            let on_screen = row.top() > gpui::px(0.) && row.bottom() < gpui::px(700.);
            (on_screen && selected.as_deref() != Some(id)).then(|| {
                (
                    id.to_owned(),
                    gpui::point(pin.left() - gpui::px(4.), row.top() + gpui::px(4.)),
                )
            })
        })
        .expect("an unselected Workspace row drew");

    window.simulate_click(at, gpui::Modifiers::none());
    window.run_until_parked();

    let now = window.update(|_, cx| app.read(cx).selected().map(|id| id.to_string()));
    assert_eq!(now, Some(id));
}

/// A row whose dock runs something (the crowded fixture's fourth runs
/// `bun` in a Shell) shows a glyph on the line under its name, inside the
/// row; a row whose dock runs nothing shows none.
#[gpui::test]
fn a_row_shows_what_runs_in_its_dock_under_its_name(cx: &mut TestAppContext) {
    let _window = crowded_window(cx, 1440., 900.);
    let busy = workspace_id(4);
    let row = ensemblr_ui::probe::bounds(&format!("workspace-{busy}")).expect("its row draws");
    let glyph = ensemblr_ui::probe::bounds(&format!("running-{busy}")).expect("its glyph draws");
    assert!(inside(glyph, row), "{glyph:?} in {row:?}");
    assert!(
        glyph.top() >= row.center().y - gpui::px(1.),
        "under the name"
    );
    let idle = workspace_id(1);
    assert!(ensemblr_ui::probe::bounds(&format!("workspace-{idle}")).is_some());
    assert!(ensemblr_ui::probe::bounds(&format!("running-{idle}")).is_none());
}

/// A pinned row (the crowded fixture pins its second and twelfth) says
/// which Project it belongs to on the line under its name: the Project's
/// avatar in the mark's column, then its name. A row under its Project's
/// header shows its branch instead.
#[gpui::test]
fn a_pinned_row_shows_its_project_under_its_name(cx: &mut TestAppContext) {
    let _window = crowded_window(cx, 1440., 900.);
    for pinned in [workspace_id(2), workspace_id(12)] {
        let bounds = |part: &str| {
            let name = format!("{part}-{pinned}");
            ensemblr_ui::probe::bounds(&name).unwrap_or_else(|| panic!("{name} draws"))
        };
        let row = bounds("workspace");
        let (avatar, name) = (bounds("row-project-avatar"), bounds("row-project"));
        for part in [avatar, name] {
            assert!(inside(part, row), "{part:?} in {row:?}");
            assert!(part.center().y > row.center().y, "under the name");
        }
        assert!(avatar.right() <= name.left(), "{avatar:?} before {name:?}");
        assert!(
            (avatar.left() - row.left() - gpui::px(ensemblr_ui::nav_row::INSET)).abs()
                < gpui::px(0.5),
            "{avatar:?} sits in the mark's column of {row:?}"
        );
    }
    let listed = workspace_id(1);
    assert!(ensemblr_ui::probe::bounds(&format!("workspace-{listed}")).is_some());
    for part in ["row-project-avatar", "row-project"] {
        assert!(ensemblr_ui::probe::bounds(&format!("{part}-{listed}")).is_none());
    }
}

/// A pinned row whose worktree is gone still names its Project before the
/// error: two Projects of one GitHub owner share an avatar, and the
/// worktree can stay missing.
#[gpui::test]
fn a_pinned_row_with_a_missing_worktree_keeps_its_projects_name(cx: &mut TestAppContext) {
    let (app, window) = crowded_app_window(cx, 1440., 900.);
    let pinned = workspace_id(2);
    ensemblr_ui::probe::clear();
    window.update(|_, cx| {
        app.update(cx, |app, cx| {
            let mut gone = app
                .store()
                .workspace(pinned)
                .cloned()
                .expect("it is pinned");
            gone.state = ensemblr_client::WorkState::Missing;
            app.receive(Feed::Event(WorkspacesEvent::WorkspaceChanged(gone)), cx);
        });
    });
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });

    let row = ensemblr_ui::probe::bounds(&format!("workspace-{pinned}")).expect("its row draws");
    for part in ["row-project-avatar", "row-project"] {
        let bounds = ensemblr_ui::probe::bounds(&format!("{part}-{pinned}"))
            .unwrap_or_else(|| panic!("{part} draws"));
        assert!(inside(bounds, row), "{part} {bounds:?} in {row:?}");
        assert!(bounds.size.width > gpui::px(0.), "{part} has room");
    }
}

/// Whether `inner` lies wholly inside `outer`, to a hair.
fn inside(inner: gpui::Bounds<gpui::Pixels>, outer: gpui::Bounds<gpui::Pixels>) -> bool {
    let hair = gpui::px(0.01);
    inner.left() >= outer.left() - hair
        && inner.top() >= outer.top() - hair
        && inner.right() <= outer.right() + hair
        && inner.bottom() <= outer.bottom() + hair
}

/// A row's pin and menu, and a Project header's +, sit inside the row's
/// fill, so their own hover and pressed fills never poke past its edge;
/// a Workspace row's sit as far from its right edge as from its bottom.
#[gpui::test]
fn row_actions_sit_inside_their_rows(cx: &mut TestAppContext) {
    for (width, height) in [(960., 600.), (1440., 900.)] {
        let window = crowded_window(cx, width, height);
        let names = ensemblr_ui::probe::names();
        let mut rows = 0;
        for name in &names {
            let Some(id) = name.strip_prefix("workspace-") else {
                continue;
            };
            let (Some(row), Some(pin), Some(menu)) = (
                ensemblr_ui::probe::bounds(name),
                ensemblr_ui::probe::bounds(&format!("pin-{id}")),
                ensemblr_ui::probe::bounds(&format!("menu-{id}")),
            ) else {
                continue;
            };
            rows += 1;
            for (what, action) in [("pin", pin), ("menu", menu)] {
                assert!(
                    inside(action, row),
                    "at {width}x{height}, row {id}'s {what} {action:?} leaves its row {row:?}"
                );
            }
            let (right, bottom) = (row.right() - menu.right(), row.bottom() - menu.bottom());
            assert!(
                (right - bottom).abs() < gpui::px(0.5),
                "at {width}x{height}, row {id}'s menu is {right:?} from the right, {bottom:?} from the bottom"
            );
        }
        assert!(
            rows >= 3,
            "at {width}x{height} only {rows} Workspace rows drew"
        );
        let mut headers = 0;
        for name in &names {
            let Some(id) = name.strip_prefix("project-add-") else {
                continue;
            };
            let (Some(header), Some(add)) = (
                ensemblr_ui::probe::bounds(&format!("project-{id}")),
                ensemblr_ui::probe::bounds(name),
            ) else {
                continue;
            };
            headers += 1;
            assert!(
                inside(add, header),
                "at {width}x{height}, Project {id}'s + {add:?} leaves its header {header:?}"
            );
            for what in ["settings", "create-from"] {
                let action = ensemblr_ui::probe::bounds(&format!("project-{what}-{id}"))
                    .unwrap_or_else(|| panic!("Project {id}'s {what} draws"));
                assert!(
                    inside(action, header) && action.right() <= add.left(),
                    "at {width}x{height}, Project {id}'s {what} {action:?} leaves its header {header:?} or overlaps its + {add:?}"
                );
            }
        }
        assert!(headers >= 1, "at {width}x{height} no Project header drew");
        window.update(|window, _| window.remove_window());
    }
}

/// What the layout keeps for fixture Project `n`: one with no origin, on the
/// own Environment, which has no id before its daemon answers.
fn key(n: u128) -> crate::model::project::ProjectKey {
    crate::model::project::ProjectKey::Only(crate::model::environment::At::new(
        crate::model::environment::UNKNOWN,
        crate::model::workspaces::testing::project_id(n),
    ))
}

/// [`sidebar`]'s list with Project 1 folded, and the layout.
fn folded(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<Layout>, Entity<Sidebar>) {
    let (app, sidebar) = sidebar(cx);
    let layout = sidebar.read_with(cx, |sidebar, _| sidebar.layout.clone());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.collapsed.insert(key(1));
            },
            cx,
        );
    });
    (app, layout, sidebar)
}

fn is_folded(layout: &Entity<Layout>, cx: &mut TestAppContext) -> bool {
    layout.read_with(cx, |layout, _| layout.saved().collapsed.contains(&key(1)))
}

#[gpui::test]
fn a_workspace_made_elsewhere_unfolds_its_project_and_is_selected(cx: &mut TestAppContext) {
    let (app, layout, _sidebar) = folded(cx);

    // The CLI or an agent made it: the daemon tells this client.
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(3, 1, "Three"))),
            cx,
        );
    });
    cx.run_until_parked();

    assert!(!is_folded(&layout, cx), "its Project unfolded");
    assert_eq!(
        app.read_with(cx, |app, _| app.selected()),
        Some(workspace_id(3))
    );
}

/// What the host's daemon tells its own app when another Machine of the
/// Fleet asked for the Workspace.
fn asked_from_afar(n: u128) -> ensemblr_client::WorkspaceSummary {
    let mut summary = workspace(n, 1, "From afar");
    summary.asked_from_another_machine = true;
    summary
}
#[gpui::test]
fn a_workspace_another_machine_asked_for_unfolds_its_project_and_moves_nothing(
    cx: &mut TestAppContext,
) {
    let (app, layout, _sidebar) = folded(cx);
    app.update(cx, |app, cx| app.select(workspace_id(1), cx));
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(asked_from_afar(3))),
            cx,
        );
    });
    cx.run_until_parked();
    assert!(!is_folded(&layout, cx), "its Project unfolded");
    assert_eq!(
        app.read_with(cx, |app, _| app.selected()),
        Some(workspace_id(1)),
        "the user stays where they are"
    );
}
#[gpui::test]
fn a_workspace_another_machine_asked_for_does_not_pull_the_board_or_history_to_it(
    cx: &mut TestAppContext,
) {
    for view in [crate::model::View::Board, crate::model::View::History] {
        let (app, _layout, _sidebar) = folded(cx);
        app.update(cx, |app, cx| app.show(view, cx));
        app.update(cx, |app, cx| {
            app.receive(
                Feed::Event(WorkspacesEvent::WorkspaceChanged(asked_from_afar(3))),
                cx,
            );
        });
        cx.run_until_parked();
        assert_eq!(app.read_with(cx, |app, _| app.selected()), None);
        assert_eq!(app.read_with(cx, |app, _| app.view()), view);
    }
}
#[gpui::test]
fn the_first_list_and_a_reconnect_move_nothing(cx: &mut TestAppContext) {
    let (app, layout, _sidebar) = folded(cx);
    assert_eq!(
        app.read_with(cx, |app, _| app.selected()),
        None,
        "the first list selects nothing"
    );

    // A reconnect's list holds a Workspace made while away.
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr")],
                workspaces: vec![
                    workspace(1, 1, "One"),
                    workspace(2, 1, "Two"),
                    workspace(4, 1, "Made while away"),
                ],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    cx.run_until_parked();

    assert!(is_folded(&layout, cx), "the Project stays folded");
    assert_eq!(app.read_with(cx, |app, _| app.selected()), None);
}

#[gpui::test]
fn a_workspace_made_while_the_user_writes_unfolds_but_keeps_the_selection(cx: &mut TestAppContext) {
    let (app, layout, _sidebar) = folded(cx);
    let tab = crate::model::chat::TabKey::Draft(1);
    app.update(cx, |app, cx| {
        app.select(workspace_id(1), cx);
        let chat = app.chat_mut();
        chat.workspaces.entry(workspace_id(1)).or_default().active = Some(tab);
        chat.drafts.entry(tab).or_default().message.text = "Half a sentence".to_owned();
    });

    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(3, 1, "Three"))),
            cx,
        );
    });
    cx.run_until_parked();

    assert!(!is_folded(&layout, cx), "its row shows");
    assert_eq!(
        app.read_with(cx, |app, _| app.selected()),
        Some(workspace_id(1)),
        "the user stays where they write"
    );
}

#[gpui::test]
fn a_workspace_made_from_settings_unfolds_but_stays_in_settings(cx: &mut TestAppContext) {
    let (app, layout, _sidebar) = folded(cx);
    let settings = crate::model::View::Settings(crate::model::settings::Route::to(
        crate::model::settings::Pane::General,
    ));
    app.update(cx, |app, cx| app.show(settings, cx));

    // Settings › Scripts' empty state made it, and writes to it next.
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(3, 1, "Three"))),
            cx,
        );
    });
    cx.run_until_parked();

    assert!(!is_folded(&layout, cx));
    assert_eq!(app.read_with(cx, |app, _| app.view()), settings);
}

/// A Project header's + sits inside the header with one inset above, below
/// and after it: a header no taller than a dense control holds a smaller
/// box, its hit target still the floor (`ensemblr_ui::nested`).
#[gpui::test]
fn a_projects_plus_sits_inside_its_header_evenly(cx: &mut TestAppContext) {
    use crate::model::sidebar::HEADER_HEIGHT;
    use crate::model::workspaces::testing::project_id;
    let (_, sidebar) = sidebar(cx);
    let (_, window) = cx.add_window_view(move |_, _| SidebarHost(sidebar));
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let id = project_id(1);
    let header: &'static str = format!("project-{id}").leak();
    let plus: &'static str = format!("project-add-{id}").leak();
    let header = window.debug_bounds(header).expect("the header draws");
    let plus = window.debug_bounds(plus).expect("its + draws");
    let inset = gpui::px(ensemblr_ui::nested::inset(HEADER_HEIGHT));
    assert_eq!(plus.top() - header.top(), inset);
    assert_eq!(header.bottom() - plus.bottom(), inset);
    assert_eq!(header.right() - plus.right(), inset);
}

/// A Project header's settings button shows that Project's Repository
/// settings, and the click stays with the button: the header doesn't fold.
#[gpui::test]
fn a_projects_settings_button_opens_its_repository_settings(cx: &mut TestAppContext) {
    use crate::model::workspaces::testing::project_id;
    let (app, sidebar) = sidebar(cx);
    let layout = sidebar.read_with(cx, |sidebar, _| sidebar.layout.clone());
    let (_, window) = cx.add_window_view(move |_, _| SidebarHost(sidebar));
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let id = project_id(1);
    let gear: &'static str = format!("project-settings-{id}").leak();
    let at = window
        .debug_bounds(gear)
        .expect("its settings button draws")
        .center();

    window.simulate_click(at, gpui::Modifiers::none());
    window.run_until_parked();

    let route = crate::model::settings::Route {
        pane: ensemblr_core::setup::SettingsPane::RepoEnvironment,
        project: Some(id),
        env: None,
    };
    assert_eq!(
        app.read_with(cx, |app, _| app.view()),
        crate::model::View::Settings(route)
    );
    assert!(!is_folded(&layout, cx), "the header keeps its fold");
}

/// A sidebar drawn in a window over two Projects: Workspaces 1, 2 and 3
/// in the first, and 4 and 5 pinned, so its list reads: the pinned
/// header, 4, 5, the Projects' header, Project 1's header, 1, 2, 3, then
/// Project 2's header.
fn dragging(cx: &mut TestAppContext) -> (Entity<Layout>, &mut gpui::VisualTestContext) {
    cx.update(ensemblr_ui::theme::init);
    let pinned = |n| {
        let mut one = workspace(n, 2, "Pinned");
        one.pinned = true;
        one
    };
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| {
        app.receive(
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects: vec![project(1, "ensemblr"), project(2, "concierge")],
                workspaces: vec![
                    workspace(1, 1, "One"),
                    workspace(2, 1, "Two"),
                    workspace(3, 1, "Three"),
                    pinned(4),
                    pinned(5),
                ],
                sessions: Vec::new(),
                harnesses: Vec::new(),
            }),
            cx,
        );
    });
    let layout = cx.new(|_| Layout::in_memory());
    let sidebar = cx.new(|cx| Sidebar::new(app, layout.clone(), cx));
    let (_, window) = cx.add_window_view(move |_, _| SidebarHost(sidebar));
    redraw(window);
    (layout, window)
}

/// Draws a frame. The probe keeps what earlier frames recorded: a row
/// drawn from the last frame is not laid out again, so it records nothing,
/// and the place it recorded then is still where it is.
fn redraw(window: &mut gpui::VisualTestContext) {
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// The middle of the row probed as `name`.
fn middle(name: &str) -> gpui::Point<gpui::Pixels> {
    ensemblr_ui::probe::bounds(name)
        .unwrap_or_else(|| panic!("{name} draws"))
        .center()
}

/// Presses at `from`, drags to `to` the way a hand does, past the drag
/// threshold first, and lets go there.
fn drag(
    window: &mut gpui::VisualTestContext,
    from: gpui::Point<gpui::Pixels>,
    to: gpui::Point<gpui::Pixels>,
) {
    use gpui::{Modifiers, MouseButton, point, px};
    window.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    redraw(window);
    let started = from + point(px(0.), px(6.));
    window.simulate_mouse_move(started, MouseButton::Left, Modifiers::none());
    redraw(window);
    window.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    redraw(window);
    window.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    redraw(window);
}

fn saved(
    layout: &Entity<Layout>,
    cx: &mut gpui::VisualTestContext,
) -> crate::state::layout::SavedLayout {
    layout.read_with(cx, |layout, _| layout.saved().clone())
}

#[gpui::test]
fn a_project_dragged_onto_the_one_below_moves_below_it(cx: &mut TestAppContext) {
    use crate::model::workspaces::testing::project_id;
    let (layout, window) = dragging(cx);
    let (one, two) = (project_id(1), project_id(2));

    drag(
        window,
        middle(&format!("project-{one}")),
        middle(&format!("project-{two}")),
    );

    assert_eq!(saved(&layout, window).project_order, [key(2), key(1)]);
    // And back up again, onto the header now above it.
    drag(
        window,
        middle(&format!("project-{one}")),
        middle(&format!("project-{two}")),
    );
    assert_eq!(saved(&layout, window).project_order, [key(1), key(2)]);
}

#[gpui::test]
fn a_workspace_dragged_onto_its_projects_last_row_goes_last(cx: &mut TestAppContext) {
    let (layout, window) = dragging(cx);
    let (one, three) = (workspace_id(1), workspace_id(3));

    drag(
        window,
        middle(&format!("workspace-{one}")),
        middle(&format!("workspace-{three}")),
    );

    assert_eq!(
        saved(&layout, window).workspace_order.get(&key(1)),
        Some(&vec![workspace_id(2), three, one])
    );
}

#[gpui::test]
fn pinned_workspaces_reorder_by_drag_and_stay_in_their_group(cx: &mut TestAppContext) {
    let (layout, window) = dragging(cx);
    let (four, five) = (workspace_id(4), workspace_id(5));

    drag(
        window,
        middle(&format!("workspace-{four}")),
        middle(&format!("workspace-{five}")),
    );
    assert_eq!(saved(&layout, window).pinned_order, [five, four]);

    // A drop on another group's row pins, unpins and moves nothing.
    let before = saved(&layout, window);
    drag(
        window,
        middle(&format!("workspace-{}", workspace_id(1))),
        middle(&format!("workspace-{four}")),
    );
    assert_eq!(saved(&layout, window), before);
}

/// The sidebar in a window.
struct SidebarHost(Entity<Sidebar>);

impl gpui::Render for SidebarHost {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<'_, Self>,
    ) -> impl gpui::IntoElement {
        use gpui::Styled as _;
        gpui::ParentElement::child(gpui::div().size_full(), self.0.clone())
    }
}

#[gpui::test]
fn an_emptied_inbox_closes_its_popover(cx: &mut TestAppContext) {
    use crate::model::notifications::{Notification, NotificationId};
    let (app, sidebar) = sidebar(cx);
    let unread = Notification {
        id: NotificationId {
            source: None,
            id: "1".to_owned(),
        },
        workspace: workspace_id(1),
        session: None,
        text: "The build passed.".to_owned(),
        reason: String::new(),
    };
    app.update(cx, |app, cx| {
        app.notifications_reset(None, vec![unread], cx);
    });
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_popover_open(OpenPopover::Inbox, true, cx);
    });
    sidebar.read_with(cx, |sidebar, _| {
        assert_eq!(sidebar.popover, Some(OpenPopover::Inbox));
    });

    app.update(cx, |app, cx| {
        app.notifications_reset(None, Vec::new(), cx);
    });

    sidebar.read_with(cx, |sidebar, _| assert_eq!(sidebar.popover, None));
}

/// A Workspace a pickup started wears its mark on the row's second line.
#[gpui::test]
fn a_pickup_s_row_shows_its_mark(cx: &mut TestAppContext) {
    cx.update(|cx| ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx));
    let app = cx.new(|_| crate::ui::snapshots::fixtures::pickups());
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.open.sidebar = true, cx);
    });
    let chrome = crate::ui::testing::linux();
    let (_, window) = cx.add_window_view(|window, cx| {
        let main =
            cx.new(|cx| crate::ui::main_window::MainWindow::new(app, layout, chrome, window, cx));
        gpui::base::Root::new(main, window, cx)
    });
    ensemblr_ui::probe::clear();
    window.simulate_resize(gpui::size(gpui::px(1440.), gpui::px(900.)));
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let marked = workspace_id(1);
    let row = ensemblr_ui::probe::bounds(&format!("workspace-{marked}")).expect("its row draws");
    let mark = ensemblr_ui::probe::bounds(&format!("row-pickup-{marked}")).expect("its mark draws");
    assert!(inside(mark, row), "{mark:?} in {row:?}");
    assert!(ensemblr_ui::probe::bounds(&format!("row-pickup-{}", workspace_id(3))).is_none());
}
