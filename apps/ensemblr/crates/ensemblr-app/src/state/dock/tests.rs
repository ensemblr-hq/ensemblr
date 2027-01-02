use ensemblr_client::TerminalInfo;
use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::{CellPx, GridSize, Input, TerminalId, TerminalKind};
use gpui::{AppContext as _, Entity, TestAppContext};

use super::DockState;
use crate::model::View;
use crate::model::dock::DockTab;
use crate::model::dock::testing::{exited, facts, terminal, terminal_id};
use crate::model::terminal::fixtures;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::AppState;
use crate::state::layout::{Layout, Region};
use crate::state::terminal::{Fit, TerminalModel};
use crate::state::workspace::WorkspaceModel;
use crate::ui::snapshots::fixtures::crowded;
use crate::ui::terminal::palette::{ColourSet, palette};

/// Workspace 1's dock, offline, holding a Shell; the dock closed.
fn docked(cx: &mut TestAppContext) -> (Entity<AppState>, Entity<Layout>, Entity<DockState>) {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let state = cx.new(|cx| DockState::new(app.clone(), layout.clone(), None, cx));
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    state.update(cx, |state, cx| {
        state.show_offline(
            facts(workspace_id(1), vec![shell]),
            vec![(terminal_id(3), fixtures::fresh_shell())],
            cx,
        );
    });
    (app, layout, state)
}

fn shown(state: &Entity<DockState>, cx: &mut TestAppContext) -> Option<Entity<TerminalModel>> {
    state.read_with(cx, |state, _| state.shown().cloned())
}

fn toggle(layout: &Entity<Layout>, cx: &mut TestAppContext) {
    layout.update(cx, |layout, cx| {
        layout.toggle(Region::Dock(workspace_id(1)), gpui::px(1440.), cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_dock_follows_a_terminal_only_while_it_shows_and_drops_its_screen_on_hide(
    cx: &mut TestAppContext,
) {
    let (app, layout, state) = docked(cx);
    // The dock closed: nothing on screen.
    assert!(shown(&state, cx).is_none());

    toggle(&layout, cx);
    let model = shown(&state, cx).expect("the open dock shows its Shell");
    assert_eq!(
        model.read_with(cx, |model, _| model.terminal()),
        terminal_id(3)
    );
    let fit = Fit {
        size: GridSize { cols: 80, rows: 10 },
        cell: CellPx {
            width: 8,
            height: 16,
        },
        palette: palette(false, ColourSet::Default),
    };
    model.update(cx, |model, _| model.fit(fit));
    assert!(model.read_with(cx, |model, _| model.screen().is_some()));

    // Another view in the centre: it goes, and its screen with it.
    app.update(cx, |app, cx| app.show(View::Board, cx));
    cx.run_until_parked();
    assert!(shown(&state, cx).is_none());
    assert!(model.read_with(cx, |model, _| model.screen().is_none()));

    // Back, and the dock closed again: still nothing.
    app.update(cx, |app, cx| app.show(View::Workspace, cx));
    cx.run_until_parked();
    assert!(shown(&state, cx).is_some());
    toggle(&layout, cx);
    assert!(shown(&state, cx).is_none());
}

#[gpui::test]
fn another_workspace_selected_shows_none_of_this_ones_terminals(cx: &mut TestAppContext) {
    let (app, layout, state) = docked(cx);
    toggle(&layout, cx);
    assert!(shown(&state, cx).is_some());
    app.update(cx, |app, cx| app.select(workspace_id(2), cx));
    cx.run_until_parked();
    assert!(shown(&state, cx).is_none());
    // Its dock stayed closed; the first one's stayed open.
    let open = |workspace, cx: &mut TestAppContext| {
        layout.read_with(cx, |layout, _| layout.saved().dock_open(workspace))
    };
    assert!(!open(workspace_id(2), cx) && open(workspace_id(1), cx));
}

#[gpui::test]
fn the_kept_tab_picks_the_terminal_on_screen(cx: &mut TestAppContext) {
    let (_, layout, state) = docked(cx);
    toggle(&layout, cx);
    // Setup hasn't run: its tab shows no terminal.
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.dock_tabs.insert(workspace_id(1), DockTab::Setup);
            },
            cx,
        );
    });
    cx.run_until_parked();
    assert!(shown(&state, cx).is_none());
}

#[gpui::test]
fn the_default_terminal_tab_clicked_starts_one_shell(cx: &mut TestAppContext) {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let state = cx.new(|cx| DockState::new(app.clone(), layout.clone(), None, cx));
    state.update(cx, |state, cx| {
        state.show_offline(facts(workspace_id(1), Vec::new()), Vec::new(), cx);
        state.open(workspace_id(1), ensemblr_client::StartTerminal::Shell, cx);
    });
    // The click's Shell is the default tab's, so the dock opening on that
    // tab, still with no Shell behind it, doesn't start a second.
    let starting = state.read_with(cx, |state, _| state.starting);
    assert_eq!(starting, Some(workspace_id(1)));
}

#[gpui::test]
fn a_shell_whose_program_ended_takes_no_more_typing(cx: &mut TestAppContext) {
    let (_, layout, state) = docked(cx);
    toggle(&layout, cx);
    let model = shown(&state, cx).expect("the open dock shows its Shell");
    assert!(model.read_with(cx, |model, _| model.takes_input()));

    // `exit`: the daemon's dock says the Shell ended.
    let shell = exited(terminal(3, TerminalKind::Shell { ordinal: 1 }), 0);
    state.update(cx, |state, cx| {
        state.show_offline(
            facts(workspace_id(1), vec![shell]),
            vec![(terminal_id(3), fixtures::fresh_shell())],
            cx,
        );
    });
    cx.run_until_parked();

    let still = shown(&state, cx).expect("its tab still shows it");
    assert_eq!(still.entity_id(), model.entity_id());
    // No typing, so no refusal to toast, and no cursor: the view draws one
    // only for a terminal that takes typing.
    assert!(!model.read_with(cx, |model, _| model.takes_input()));
    model.read_with(cx, |model, _| model.input(Input::Text("ls\r".to_owned())));
    assert!(model.read_with(cx, |model, _| model.sent().is_empty()));
}

#[gpui::test]
fn a_shell_already_ended_when_shown_takes_no_typing(cx: &mut TestAppContext) {
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let state = cx.new(|cx| DockState::new(app.clone(), layout.clone(), None, cx));
    let shell = exited(terminal(3, TerminalKind::Shell { ordinal: 1 }), 1);
    state.update(cx, |state, cx| {
        state.show_offline(
            facts(workspace_id(1), vec![shell]),
            vec![(terminal_id(3), fixtures::fresh_shell())],
            cx,
        );
    });
    toggle(&layout, cx);
    let model = shown(&state, cx).expect("the open dock shows its Shell");
    assert!(!model.read_with(cx, |model, _| model.takes_input()));
}

/// The setup script's terminal, waiting at `sudo`'s prompt.
fn sudo() -> TerminalInfo {
    TerminalInfo {
        prompt: Some("[sudo] password for you:".to_owned()),
        ..terminal(1, TerminalKind::Setup)
    }
}

/// Workspace 3 holds `terminals` in `state`'s dock.
fn holds(state: &Entity<DockState>, terminals: Vec<TerminalInfo>, cx: &mut TestAppContext) {
    state.update(cx, |state, cx| {
        let outputs = vec![
            (terminal_id(1), fixtures::password()),
            (terminal_id(2), fixtures::password()),
            (terminal_id(3), fixtures::fresh_shell()),
        ];
        state.show_offline(facts(workspace_id(3), terminals), outputs, cx);
    });
    cx.run_until_parked();
}

/// Selects Workspace 3 in `app`, as a click on Needs you does.
fn go(app: &Entity<AppState>, cx: &mut TestAppContext) {
    app.update(cx, |app, cx| app.select(workspace_id(3), cx));
    cx.run_until_parked();
}

/// Workspace 3's open tab in `layout`; `None` while its dock is closed.
fn open_tab(layout: &Entity<Layout>, cx: &mut TestAppContext) -> Option<DockTab> {
    layout.read_with(cx, |layout, _| {
        let saved = layout.saved();
        saved
            .dock_open(workspace_id(3))
            .then(|| saved.dock_tabs.get(&workspace_id(3)).copied())
            .flatten()
    })
}

#[gpui::test]
fn going_to_a_workspace_that_waits_for_a_password_opens_its_dock_there(cx: &mut TestAppContext) {
    let (app, layout, state) = docked(cx);
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    // Its dock was left open on a Shell.
    let on = DockTab::Terminal { terminal: shell.id };
    show_tab(&layout, workspace_id(3), on, cx);

    go(&app, cx);
    holds(&state, vec![sudo(), shell], cx);

    assert_eq!(open_tab(&layout, cx), Some(DockTab::Setup));
    assert_eq!(on_screen(&state, cx), Some(terminal_id(1)));
}

#[gpui::test]
fn a_dock_closed_over_a_prompt_opens_again_only_when_the_user_asks(cx: &mut TestAppContext) {
    let (app, layout, state) = docked(cx);
    go(&app, cx);
    holds(&state, vec![terminal(1, TerminalKind::Setup)], cx);
    assert_eq!(open_tab(&layout, cx), None, "nothing waits yet");

    holds(&state, vec![sudo()], cx);
    assert_eq!(open_tab(&layout, cx), Some(DockTab::Setup));

    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(3), false), cx);
    });
    app.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(open_tab(&layout, cx), None, "the user closed it");

    // Jump to Needs You, with the Workspace on screen already.
    go(&app, cx);
    assert_eq!(open_tab(&layout, cx), Some(DockTab::Setup));
}

#[gpui::test]
fn a_prompt_leaves_the_dock_on_a_shell_the_user_may_be_typing_in(cx: &mut TestAppContext) {
    let (app, layout, state) = docked(cx);
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    let typing = DockTab::Terminal { terminal: shell.id };
    go(&app, cx);
    holds(
        &state,
        vec![terminal(1, TerminalKind::Setup), shell.clone()],
        cx,
    );
    show_tab(&layout, workspace_id(3), typing, cx);

    holds(&state, vec![sudo(), shell], cx);

    assert_eq!(open_tab(&layout, cx), Some(typing));
}

/// Workspace 3's root Setup and a Child worktree's, the one at `first` asking
/// for its password while the user is in a Shell. They turn to the Setup tab;
/// then the other Setup asks too. Returns the terminal on screen before and
/// after that.
fn two_setups(first: usize, cx: &mut TestAppContext) -> [Option<TerminalId>; 2] {
    let (app, layout, state) = docked(cx);
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    let on = DockTab::Terminal { terminal: shell.id };
    show_tab(&layout, workspace_id(3), on, cx);
    go(&app, cx);
    let setups = |asks: [bool; 2]| {
        [(1, asks[0]), (2, asks[1])].map(|(n, asks)| TerminalInfo {
            prompt: sudo().prompt.filter(|_| asks),
            ..terminal(n, TerminalKind::Setup)
        })
    };
    let with_shell = |asks| [setups(asks).to_vec(), vec![shell.clone()]].concat();
    holds(&state, with_shell([false; 2]), cx);
    holds(&state, with_shell([first == 0, first == 1]), cx);
    assert_eq!(open_tab(&layout, cx), Some(on), "the Shell stays");

    show_tab(&layout, workspace_id(3), DockTab::Setup, cx);
    let before = on_screen(&state, cx);
    holds(&state, with_shell([true; 2]), cx);
    [before, on_screen(&state, cx)]
}

/// Opens `workspace`'s dock in `layout` on `tab`, as a click on it does.
fn show_tab(
    layout: &Entity<Layout>,
    workspace: WorkspaceId,
    tab: DockTab,
    cx: &mut TestAppContext,
) {
    cx.update(|cx| super::show_tab(layout, workspace, tab, cx));
    cx.run_until_parked();
}

/// The terminal `state` has on screen.
fn on_screen(state: &Entity<DockState>, cx: &mut TestAppContext) -> Option<TerminalId> {
    shown(state, cx).map(|model| model.read_with(cx, |model, _| model.terminal()))
}

#[gpui::test]
fn a_second_setup_that_asks_leaves_the_first_on_screen(cx: &mut TestAppContext) {
    assert_eq!(two_setups(0, cx), [Some(terminal_id(1)); 2]);
    assert_eq!(two_setups(1, cx), [Some(terminal_id(2)); 2]);
}

#[gpui::test]
fn a_terminal_an_agent_asked_for_shows_once_the_user_is_there(cx: &mut TestAppContext) {
    let (app, layout, state) = docked(cx);
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    app.update(cx, |app, cx| {
        app.ask_for_terminal(workspace_id(3), shell.id, cx);
    });
    cx.run_until_parked();
    assert_eq!(open_tab(&layout, cx), None, "the user is elsewhere");

    // The detail kept from the last visit doesn't have it yet.
    go(&app, cx);
    holds(&state, Vec::new(), cx);
    assert_eq!(open_tab(&layout, cx), None);

    let asked = DockTab::Terminal { terminal: shell.id };
    holds(&state, vec![shell.clone()], cx);
    assert_eq!(open_tab(&layout, cx), Some(asked));

    // Asked once, shown once.
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.set_dock_open(workspace_id(3), false), cx);
    });
    go(&app, cx);
    holds(&state, vec![shell], cx);
    assert_eq!(open_tab(&layout, cx), None);
}

#[gpui::test]
fn what_an_earlier_visit_kept_opens_nothing(cx: &mut TestAppContext) {
    let window = cx.add_window(|_, _| gpui::Empty);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    let _state = cx.new(|cx| DockState::new(app.clone(), layout.clone(), Some(window.into()), cx));
    let shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    let model = app.update(cx, |app, cx| {
        app.place_worktree(workspace_id(3), std::path::PathBuf::new(), cx);
        app.ask_for_terminal(workspace_id(3), shell.id, cx);
        app.model(workspace_id(3)).cloned().expect("just made")
    });
    let hears = |terminals, cx: &mut TestAppContext| {
        model.update(cx, |model, cx| {
            let mut detail = model.detail().cloned().expect("it holds one");
            detail.dock.terminals = terminals;
            model.hear(detail, cx);
        });
        cx.run_until_parked();
    };
    hears(vec![sudo(), shell], cx);
    model.update(cx, WorkspaceModel::close);

    go(&app, cx);
    assert_eq!(open_tab(&layout, cx), None, "the daemon hasn't said so yet");

    hears(Vec::new(), cx);
    assert_eq!(open_tab(&layout, cx), None, "both went while away");

    hears(vec![sudo()], cx);
    assert_eq!(open_tab(&layout, cx), Some(DockTab::Setup));
}
