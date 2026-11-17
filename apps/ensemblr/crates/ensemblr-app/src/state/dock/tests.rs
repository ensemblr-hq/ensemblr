use ensemblr_core::terminal::{CellPx, GridSize, Input, TerminalKind};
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
