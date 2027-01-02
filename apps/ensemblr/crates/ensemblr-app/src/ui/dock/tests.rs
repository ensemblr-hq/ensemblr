use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use ensemblr_client::{SshTarget, WebHost, WorkspacesEvent};
use ensemblr_core::EnvironmentId;
use ensemblr_core::settings::{RunIcon, parse};
use ensemblr_core::terminal::TerminalKind;
use gpui::{AppContext as _, AssetSource as _, Focusable as _, Modifiers, TestAppContext};

use super::{DockView, run_icon};
use crate::model::Connection;
use crate::model::dock::DockTab;
use crate::model::dock::testing::{exited, facts, terminal, terminal_id};
use crate::model::environment::Reach;
use crate::model::terminal::fixtures;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::AppState;
use crate::state::environments::EnvironmentConn;
use crate::state::layout::Layout;
use crate::ui::snapshots::fixtures::crowded;

#[test]
fn every_run_icon_name_resolves() {
    for icon in RunIcon::ALL {
        let path = run_icon(icon);
        let found = ensemblr_ui::assets::Assets.load(&path).ok().flatten();
        assert!(found.is_some(), "{path} isn't bundled");
    }
    // A name that isn't one of the 57 is `play`'s.
    let parsed = parse("[scripts.run.dev]\ncommand = \"npm run dev\"\nicon = \"spaceship\"\n");
    let icon = parsed
        .settings
        .scripts
        .run
        .first()
        .map(|script| script.icon);
    assert_eq!(icon, Some(RunIcon::Play));
    assert_eq!(run_icon(RunIcon::Play), "icons/play.svg");
}

#[gpui::test]
fn the_bars_new_terminal_opens_a_second_shell_without_a_panic(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(1), true), cx);
    });
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    // The first Shell runs already: the user asks for another.
    state.update(window, |state, cx| {
        state.show_offline(
            facts(
                workspace_id(1),
                vec![terminal(3, TerminalKind::Shell { ordinal: 1 })],
            ),
            vec![(terminal_id(3), fixtures::fresh_shell())],
            cx,
        );
    });
    window.run_until_parked();

    let new = window
        .debug_bounds("dock-new-terminal")
        .expect("the bar shows New Terminal");
    window.simulate_click(new.center(), Modifiers::none());
    window.run_until_parked();

    let asked = state.update(window, |state, _| state.take_focus_request());
    assert!(asked, "New Terminal started a Shell for the keyboard");
}

#[gpui::test]
fn the_password_field_never_takes_the_keyboard_by_itself(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.set_dock_open(workspace_id(1), true);
                saved.dock_tabs.insert(workspace_id(1), DockTab::Setup);
            },
            cx,
        );
    });
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
    window.update(|window, _| window.activate_window());
    let mut setup = terminal(1, TerminalKind::Setup);
    setup.prompt = Some("[sudo] password for you:".to_owned());
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    state.update(window, |state, cx| {
        state.show_offline(
            facts(workspace_id(1), vec![setup]),
            vec![(terminal_id(1), fixtures::password())],
            cx,
        );
    });
    window.run_until_parked();

    let input = window.update(|_, cx| {
        dock.read(cx)
            .prompt
            .as_ref()
            .map(|field| field.input().clone())
    });
    let input = input.expect("a script at a prompt shows the field");
    let focused = window.update(|window, cx| input.read(cx).focus_handle(cx).is_focused(window));
    assert!(!focused, "the field took the keyboard");

    // The prompt goes: so does the field, and what it held.
    state.update(window, |state, cx| {
        state.show_offline(
            facts(workspace_id(1), vec![terminal(1, TerminalKind::Setup)]),
            vec![(terminal_id(1), fixtures::setup())],
            cx,
        );
    });
    window.run_until_parked();
    assert!(window.update(|_, cx| dock.read(cx).prompt.is_none()));
}

#[gpui::test]
fn the_run_scripts_chevron_closes_its_open_menu(cx: &mut TestAppContext) {
    let (dock, window) = open_empty_dock(cx);
    let open = |window: &mut gpui::VisualTestContext| {
        window.update(|_, cx| dock.read(cx).run_menu.is_some())
    };
    let chevron = |window: &mut gpui::VisualTestContext| {
        window
            .debug_bounds("dock-run-more")
            .expect("the bar shows the run scripts' chevron")
            .center()
    };

    let at = chevron(window);
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    assert!(open(window), "the chevron opens the menu");

    let at = chevron(window);
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    assert!(
        !open(window),
        "the chevron closed the menu, not reopened it"
    );

    let at = chevron(window);
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    assert!(open(window), "and opens it again");
}

#[gpui::test]
fn a_setup_from_settings_defaults_shows_where_it_asks_for_a_password(cx: &mut TestAppContext) {
    let setup = ensemblr_client::TerminalInfo {
        prompt: Some("[sudo] password for you:".to_owned()),
        ..terminal(1, TerminalKind::Setup)
    };
    let mut asks = facts(workspace_id(1), vec![setup]);
    asks.scripts.setup = None;
    let window = dock_on(DockTab::Setup, asks, cx);
    assert!(window.debug_bounds("setup-stop").is_some(), "its pane");
    assert!(window.debug_bounds("set-up-scripts").is_none());
}

#[gpui::test]
fn only_a_shell_that_ended_offers_to_restart_as_one(cx: &mut TestAppContext) {
    for (kind, offers) in [
        (TerminalKind::Shell { ordinal: 1 }, true),
        (TerminalKind::Setup, false),
    ] {
        let ended = exited(terminal(1, kind), 0);
        let tab = DockTab::Terminal { terminal: ended.id };
        let window = dock_on(tab, facts(workspace_id(1), vec![ended]), cx);
        assert_eq!(window.debug_bounds("shell-restart").is_some(), offers);
    }
}

/// A dock on `tab` over `facts`, with nothing running, drawn.
fn dock_on(
    tab: DockTab,
    facts: crate::model::dock::DockFacts,
    cx: &mut TestAppContext,
) -> &mut gpui::VisualTestContext {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.set_dock_open(workspace_id(1), true);
                saved.dock_tabs.insert(workspace_id(1), tab);
            },
            cx,
        );
    });
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    state.update(window, |state, cx| {
        state.show_offline(facts, Vec::new(), cx);
    });
    window.run_until_parked();
    window
}

#[gpui::test]
fn a_stopped_run_script_starts_from_the_bar(cx: &mut TestAppContext) {
    let window = dock_on(DockTab::Run, facts(workspace_id(1), Vec::new()), cx);
    assert!(
        window.debug_bounds("dock-run").is_some(),
        "the bar's run button runs it"
    );
}

/// A dev server runs for hours: with the dock closed nothing of it is on
/// screen but its tab's mark, which mustn't draw the window over and over
/// (ADR 0108's budget for hidden terminals).
#[gpui::test]
fn a_running_scripts_mark_turns_only_while_the_dock_is_open(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    state.update(window, |state, cx| {
        let script = "dev-server".to_owned();
        let running = terminal(2, TerminalKind::Run { script });
        state.show_offline(facts(workspace_id(1), vec![running]), Vec::new(), cx);
    });
    let redraws = Rc::new(Cell::new(0));
    let count = redraws.clone();
    let _watch = window.update(|_, cx| cx.observe(&dock, move |_, _| count.set(count.get() + 1)));
    let mut redraws_in_a_second = |open: bool| {
        layout.update(window, |layout, cx| {
            layout.update(|saved| saved.set_dock_open(workspace_id(1), open), cx);
        });
        window.run_until_parked();
        redraws.set(0);
        for _ in 0..10 {
            window.executor().advance_clock(Duration::from_millis(100));
            window.run_until_parked();
        }
        redraws.get()
    };

    assert!(redraws_in_a_second(true) >= 10, "it turns in an open dock");
    redraws_in_a_second(false);
    assert_eq!(redraws_in_a_second(false), 0, "a closed dock is still");
}

#[gpui::test]
fn a_run_script_that_listens_offers_open_in_the_bar(cx: &mut TestAppContext) {
    let mut serving = terminal(
        2,
        TerminalKind::Run {
            script: "dev-server".to_owned(),
        },
    );
    serving.port = Some(3000);
    let window = dock_on(DockTab::Run, facts(workspace_id(1), vec![serving]), cx);
    assert!(window.debug_bounds("dock-open-port").is_some());
}

#[gpui::test]
fn without_a_setup_script_its_pane_offers_set_up_scripts(cx: &mut TestAppContext) {
    let mut no_setup = facts(workspace_id(1), Vec::new());
    no_setup.scripts.setup = None;
    let window = dock_on(DockTab::Setup, no_setup, cx);
    assert!(
        window.debug_bounds("set-up-scripts").is_some(),
        "the bar runs scripts, so the pane says where to set setup up"
    );
}

/// Rule 3 of `ensemblr_ui::nested`: every control in the bar (the toggle,
/// each tab, New Terminal, both halves of the run button) is the tab
/// pill's height, on one centre line, with even room above and below.
#[gpui::test]
fn every_control_in_the_bar_is_the_tabs_height_on_one_centre_line(cx: &mut TestAppContext) {
    use ensemblr_ui::nested::BAR_CONTROL;
    let window = dock_on(
        DockTab::Setup,
        facts(
            workspace_id(1),
            vec![terminal(3, TerminalKind::Shell { ordinal: 1 })],
        ),
        cx,
    );
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let bar = window.debug_bounds("dock-bar").expect("the bar draws");
    let controls = [
        "dock-toggle",
        "dock-pill-0",
        "dock-new-terminal",
        "dock-run",
        "dock-run-more",
    ];
    for name in controls {
        let control = window
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("{name} isn't drawn"));
        assert_eq!(control.size.height, gpui::px(BAR_CONTROL), "{name}");
        assert_eq!(control.center().y, bar.center().y, "{name}");
        assert_eq!(
            control.top() - bar.top(),
            bar.bottom() - control.bottom(),
            "{name}"
        );
    }
}

/// More tabs than the bar holds scroll under the bar's own controls: New
/// Terminal, Open :PORT and the run button stay inside it, and the tab on
/// screen, one in the middle, scrolls into view in a dock just opened.
#[gpui::test]
fn many_terminals_leave_the_bars_controls_in_reach(cx: &mut TestAppContext) {
    let mut serving = terminal(
        2,
        TerminalKind::Run {
            script: "dev-server".to_owned(),
        },
    );
    serving.port = Some(3000);
    let crowded_dock = facts(
        workspace_id(1),
        std::iter::once(serving).chain(forty_shells()).collect(),
    );
    let middle = terminal_id(30);
    let window = dock_on(
        DockTab::Terminal { terminal: middle },
        crowded_dock.clone(),
        cx,
    );
    settle(window);
    let bar = window.debug_bounds("dock-bar").expect("the bar draws");
    for name in [
        "dock-new-terminal",
        "dock-open-port",
        "dock-run",
        "dock-run-more",
    ] {
        let control = window
            .debug_bounds(name)
            .unwrap_or_else(|| panic!("{name} isn't drawn"));
        assert!(control.right() <= bar.right(), "{name} runs off the bar");
    }
    let tabs = window.debug_bounds("dock-tabs").expect("the tabs scroll");
    let new = window.debug_bounds("dock-new-terminal").unwrap();
    assert!(tabs.right() <= new.left(), "New Terminal follows the tabs");
    assert_in_view(window, &crowded_dock, middle);
}

/// The open tab scrolls into view against the bar as it is drawn, not as
/// it was last drawn: with no scripts set up, Setup's pane hides the run
/// button, and a Shell far to the right brings it back yet shows whole.
#[gpui::test]
fn a_far_tab_shows_whole_when_the_run_button_comes_back(cx: &mut TestAppContext) {
    let mut bare = facts(workspace_id(1), forty_shells().collect());
    bare.scripts.setup = None;
    bare.scripts.run = Vec::new();
    let (layout, state, window) = empty_dock(cx);
    state.update(window, |state, cx| {
        state.show_offline(bare.clone(), Vec::new(), cx);
    });
    pick(&layout, DockTab::Setup, window);
    let set_up = "dock-set-up-scripts";
    assert!(
        window.debug_bounds(set_up).is_none(),
        "Setup's pane offers it"
    );

    let far = terminal_id(40);
    pick(&layout, DockTab::Terminal { terminal: far }, window);
    assert!(
        window.debug_bounds(set_up).is_some(),
        "a Shell's pane doesn't"
    );
    assert_in_view(window, &bare, far);
}

/// A run script that starts listening adds Open :PORT to the bar, which
/// narrows the tabs' view: the open tab at its end stays whole.
#[gpui::test]
fn the_open_tab_stays_whole_when_open_port_narrows_the_tabs(cx: &mut TestAppContext) {
    let run = TerminalKind::Run {
        script: "dev-server".to_owned(),
    };
    let mut dock = facts(
        workspace_id(1),
        std::iter::once(terminal(2, run))
            .chain(forty_shells())
            .collect(),
    );
    let (layout, state, window) = empty_dock(cx);
    state.update(window, |state, cx| {
        state.show_offline(dock.clone(), Vec::new(), cx);
    });
    let last = terminal_id(50);
    pick(&layout, DockTab::Terminal { terminal: last }, window);
    assert!(window.debug_bounds("dock-open-port").is_none());
    assert_in_view(window, &dock, last);

    dock.dock.terminals[0].port = Some(3000);
    state.update(window, |state, cx| {
        state.show_offline(dock.clone(), Vec::new(), cx);
    });
    settle(window);
    assert!(window.debug_bounds("dock-open-port").is_some());
    assert_in_view(window, &dock, last);
}

/// A Shell before the open tab that starts a program takes its name, which
/// widens its tab and pushes the open one along: it stays whole.
#[gpui::test]
fn the_open_tab_stays_whole_when_a_tab_before_it_widens(cx: &mut TestAppContext) {
    let mut dock = facts(workspace_id(1), forty_shells().collect());
    let (layout, state, window) = empty_dock(cx);
    state.update(window, |state, cx| {
        state.show_offline(dock.clone(), Vec::new(), cx);
    });
    let last = terminal_id(50);
    pick(&layout, DockTab::Terminal { terminal: last }, window);
    assert_in_view(window, &dock, last);

    dock.dock.terminals[0].command = Some("bun run dev --filter for-agencies".to_owned());
    state.update(window, |state, cx| {
        state.show_offline(dock.clone(), Vec::new(), cx);
    });
    settle(window);
    assert_in_view(window, &dock, last);
}

/// The wheel scrolls the tabs sideways, and the open tab doesn't pull them
/// back.
#[gpui::test]
fn the_wheel_scrolls_the_tabs_away_from_the_open_one(cx: &mut TestAppContext) {
    let dock = facts(workspace_id(1), forty_shells().collect());
    let (layout, state, window) = empty_dock(cx);
    state.update(window, |state, cx| {
        state.show_offline(dock.clone(), Vec::new(), cx);
    });
    pick(
        &layout,
        DockTab::Terminal {
            terminal: terminal_id(50),
        },
        window,
    );
    let tabs = window.debug_bounds("dock-tabs").expect("the tabs scroll");
    let first = window.debug_bounds("dock-pill-0").expect("Setup's tab");
    assert!(first.left() < tabs.left(), "the open tab is the last");

    window.simulate_mouse_move(tabs.center(), None, Modifiers::none());
    window.simulate_event(gpui::ScrollEvent {
        position: tabs.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(10_000.))),
        ..Default::default()
    });
    settle(window);
    let first = window.debug_bounds("dock-pill-0").expect("Setup's tab");
    assert!(
        first.left() >= tabs.left(),
        "the tabs scrolled to their start"
    );
}

/// The tabs scrolled away from the open one, a dock closed and opened again
/// shows the open tab.
#[gpui::test]
fn a_dock_opened_again_shows_its_open_tab(cx: &mut TestAppContext) {
    let dock = facts(workspace_id(1), forty_shells().collect());
    let (layout, state, window) = empty_dock(cx);
    state.update(window, |state, cx| {
        state.show_offline(dock.clone(), Vec::new(), cx);
    });
    let last = terminal_id(50);
    pick(&layout, DockTab::Terminal { terminal: last }, window);
    let tabs = window.debug_bounds("dock-tabs").expect("the tabs scroll");
    window.simulate_event(gpui::ScrollEvent {
        position: tabs.center(),
        delta: gpui::ScrollDelta::Pixels(gpui::point(gpui::px(0.), gpui::px(10_000.))),
        ..Default::default()
    });
    settle(window);

    layout.update(window, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(1), false), cx);
    });
    settle(window);
    pick(&layout, DockTab::Terminal { terminal: last }, window);
    assert_in_view(window, &dock, last);
}

#[gpui::test]
fn open_port_follows_the_host_ssh_names_once_it_is_known(cx: &mut TestAppContext) {
    cx.update(ensemblr_ui::theme::init);
    let alias = SshTarget {
        host: "box".to_owned(),
        user: None,
        port: None,
        identity: None,
    };
    let mut there = EnvironmentConn::saved(
        EnvironmentId::from_uuid(uuid::Uuid::from_u128(2)),
        "box".to_owned(),
        Reach::Ssh(alias.clone(), None),
    );
    there.connection = Connection::Ready;
    let app = cx.new(|_| {
        let mut state = AppState::offline().with_environments(None, vec![there]);
        state.fold_into_saved(0, WorkspacesEvent::ProjectChanged(project(50, "p")));
        state.fold_into_saved(
            0,
            WorkspacesEvent::WorkspaceChanged(workspace(50, 50, "there")),
        );
        state
    });
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(50), true), cx);
    });
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout, window, cx));
    app.update(window, |app, cx| app.select(workspace_id(50), cx));
    let run = TerminalKind::Run {
        script: "dev".to_owned(),
    };
    let mut server = terminal(2, run);
    server.port = Some(3000);
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    state.update(window, |state, cx| {
        state.show_offline(facts(workspace_id(50), vec![server]), Vec::new(), cx);
    });
    window.run_until_parked();
    assert_eq!(click_open_port(window), "http://box:3000");

    let redraws = Rc::new(Cell::new(0));
    let seen = Rc::clone(&redraws);
    window.update(|_, cx| {
        cx.observe(&dock, move |_, _| seen.set(seen.get() + 1))
            .detach();
    });
    app.update(window, |app, cx| {
        let found = WebHost::Host("192.0.2.7".to_owned());
        app.apply_web_host(&alias, Some(&found), cx);
    });
    window.run_until_parked();
    assert!(redraws.get() > 0, "the dock draws the new address");
    assert_eq!(click_open_port(window), "http://192.0.2.7:3000");
}

/// Clicks Open :PORT in `window`'s dock bar, and returns the address it opened.
fn click_open_port(window: &mut gpui::VisualTestContext) -> String {
    let button = window
        .debug_bounds("dock-open-port")
        .expect("the bar shows Open :PORT");
    window.simulate_click(button.center(), Modifiers::none());
    window.run_until_parked();
    window.opened_url().expect("the click opened an address")
}

/// Opens Workspace 1's dock with no terminals in a window and lets it settle;
/// returns the view and the window.
fn open_empty_dock(
    cx: &mut TestAppContext,
) -> (gpui::Entity<DockView>, &mut gpui::VisualTestContext) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(1), true), cx);
    });
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    state.update(window, |state, cx| {
        state.show_offline(facts(workspace_id(1), Vec::new()), Vec::new(), cx);
    });
    window.run_until_parked();
    (dock, window)
}

/// A dock with no terminals yet, its layout and its state.
fn empty_dock(
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<Layout>,
    gpui::Entity<crate::state::dock::DockState>,
    &mut gpui::VisualTestContext,
) {
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    (layout, state, window)
}

/// Opens Workspace 1's dock on `tab`, and lets it settle.
fn pick(layout: &gpui::Entity<Layout>, tab: DockTab, window: &mut gpui::VisualTestContext) {
    layout.update(window, |layout, cx| {
        layout.update(
            |saved| {
                saved.set_dock_open(workspace_id(1), true);
                saved.dock_tabs.insert(workspace_id(1), tab);
            },
            cx,
        );
    });
    settle(window);
}

/// Draws, and runs the frames each draw asks for, as the app's frame loop
/// would, so what the dock does once a frame is drawn happens too.
fn settle(window: &mut gpui::VisualTestContext) {
    for _ in 0..3 {
        window.run_until_parked();
        window.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        window.update(gpui::Window::simulate_next_frame);
    }
    window.run_until_parked();
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Forty Shells, more than the bar holds.
fn forty_shells() -> impl Iterator<Item = ensemblr_client::TerminalInfo> {
    (1..=40).map(|n| terminal(10 + u128::from(n), TerminalKind::Shell { ordinal: n }))
}

/// Asserts `terminal`'s tab lies whole inside the tabs' scrolled view.
fn assert_in_view(
    window: &mut gpui::VisualTestContext,
    facts: &crate::model::dock::DockFacts,
    terminal: ensemblr_core::terminal::TerminalId,
) {
    let at = crate::model::dock::tabs(facts)
        .iter()
        .position(|tab| tab.shown == crate::model::dock::Shown::Terminal(terminal))
        .expect("the Shell has a tab");
    let name: &'static str = format!("dock-pill-{at}").leak();
    let pill = window.debug_bounds(name).expect("its tab draws");
    let tabs = window.debug_bounds("dock-tabs").expect("the tabs scroll");
    assert!(
        pill.left() >= tabs.left() && pill.right() <= tabs.right(),
        "{name} is scrolled out of view"
    );
}

/// A Shell's tab: its × lies over the pill's end, inside it with one inset
/// above, below and after it (its width is `tab_strip`'s test's).
#[gpui::test]
fn a_shells_close_sits_inside_its_tab_evenly(cx: &mut TestAppContext) {
    use ensemblr_ui::nested;
    let window = dock_on(
        DockTab::Setup,
        facts(
            workspace_id(1),
            vec![terminal(3, TerminalKind::Shell { ordinal: 1 })],
        ),
        cx,
    );
    window.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    let pills: Vec<_> = (0..4)
        .filter_map(|at| {
            let name: &'static str = format!("dock-pill-{at}").leak();
            window.debug_bounds(name).map(|bounds| (at, bounds))
        })
        .collect();
    let (at, pill) = pills
        .iter()
        .copied()
        .find(|(at, _)| {
            let name: &'static str = format!("dock-close-{at}-box").leak();
            window.debug_bounds(name).is_some()
        })
        .expect("the Shell's tab has a close");
    let close_name: &'static str = format!("dock-close-{at}-box").leak();
    let close = window.debug_bounds(close_name).unwrap();
    let inset = gpui::px(nested::inset(nested::BAR_CONTROL));
    assert_eq!(close.top() - pill.top(), inset);
    assert_eq!(pill.bottom() - close.bottom(), inset);
    assert_eq!(pill.right() - close.right(), inset);
}

/// The run button's halves are 24 px, their hit targets the 28 px floor:
/// a press just above the chevron's visible box opens its menu.
#[gpui::test]
fn a_press_beside_the_run_chevron_inside_the_floor_opens_its_menu(cx: &mut TestAppContext) {
    use ensemblr_ui::nested::{BAR_CONTROL, HIT};
    let (dock, window) = open_empty_dock(cx);
    let chevron = window
        .debug_bounds("dock-run-more")
        .expect("the bar shows the run scripts' chevron");
    let room = (HIT - BAR_CONTROL) / 2.;
    let at = gpui::point(chevron.center().x, chevron.top() - gpui::px(room - 0.5));
    window.simulate_mouse_move(at, None, Modifiers::none());
    window.run_until_parked();
    window.simulate_click(at, Modifiers::none());
    window.run_until_parked();
    assert!(window.update(|_, cx| dock.read(cx).run_menu.is_some()));
}
