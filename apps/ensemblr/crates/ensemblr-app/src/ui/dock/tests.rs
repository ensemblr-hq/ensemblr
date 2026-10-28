use ensemblr_core::settings::{RunIcon, parse};
use ensemblr_core::terminal::TerminalKind;
use gpui::{AppContext as _, AssetSource as _, Focusable as _, Modifiers, TestAppContext};

use super::{DockView, run_icon};
use crate::model::dock::DockTab;
use crate::model::dock::testing::{facts, terminal, terminal_id};
use crate::model::terminal::fixtures;
use crate::model::workspaces::testing::workspace_id;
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
        layout.update(|saved| saved.open.dock = true, cx);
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
                saved.open.dock = true;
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
    cx.update(ensemblr_ui::theme::init);
    let app = cx.new(|_| crowded());
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(|saved| saved.open.dock = true, cx);
    });
    let (dock, window) =
        cx.add_window_view(|window, cx| DockView::new(app.clone(), layout.clone(), window, cx));
    let state = window.update(|_, cx| dock.read(cx).state().clone());
    state.update(window, |state, cx| {
        state.show_offline(facts(workspace_id(1), Vec::new()), Vec::new(), cx);
    });
    window.run_until_parked();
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
