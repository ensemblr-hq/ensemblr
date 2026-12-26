//! The dock's and the terminals' scenes (phase 9, Builder C): the dock
//! collapsed, each tab, colour and wide glyphs beside a Shell named for the
//! program it runs, a run with Open :PORT in the bar, the run scripts'
//! menu, a dock dragged taller, the masked password field, restored
//! history, a Shell that couldn't start and the empty states, from
//! synthetic frames, never a PTY.
//!
//! The Workspace on screen is the website Project's "Pricing page copy",
//! so the output reads as that repository's.

use ensemblr_client::TerminalInfo;
use ensemblr_core::settings::Scripts;
use ensemblr_core::terminal::{SpawnFailure, TerminalKind, TerminalState};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Entity, Window};

use super::{Chromes, Scene, fixtures};
use crate::model::dock::testing::{exited, facts, terminal, terminal_id};
use crate::model::dock::{DockFacts, DockTab};
use crate::model::terminal::fixtures::{self as output, Output};
use crate::model::workspaces::testing::workspace_id;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// The Workspace on screen: website's first.
const WORKSPACE: u128 = 11;

/// Every scene of the dock and the terminals.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("dock-collapsed", collapsed),
        scene("dock-setup", setup),
        scene("dock-setup-script", setup_script),
        scene("dock-run", run),
        scene("dock-run-menu", run_menu),
        scene("dock-resized", resized),
        scene("dock-terminal", colours),
        scene("dock-password", password),
        scene("dock-restored", restored),
        scene("dock-ended", ended),
        scene("dock-no-setup-script", no_setup_script),
        scene("dock-no-run-scripts", no_run_scripts),
    ]
}

/// A setup script of several lines, as a Project's settings file writes one.
pub(super) const SETUP_SCRIPT: &str = "\
#!/usr/bin/env bash
# Prisma's engine comes from the system on NixOS.
if [ -e /etc/NIXOS ]; then
    export PRISMA_SCHEMA_ENGINE_BINARY=/run/current-system/sw/bin/true
fi
bun install
";

/// The terminals: setup (1), the dev server (2), two Shells (3, 4).
fn setup_terminal() -> TerminalInfo {
    terminal(1, TerminalKind::Setup)
}

fn dev_server() -> TerminalInfo {
    let mut info = terminal(
        2,
        TerminalKind::Run {
            script: "dev-server".to_owned(),
        },
    );
    info.port = Some(3000);
    info
}

fn shell(n: u128, ordinal: u16) -> TerminalInfo {
    terminal(n, TerminalKind::Shell { ordinal })
}

/// The Main window on the crowded fixtures, website's Workspace selected,
/// its dock holding `facts`, each terminal's output from `outputs`, open
/// on `tab` when there is one.
fn docked(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    facts: DockFacts,
    outputs: Vec<(u128, Output)>,
    tab: Option<DockTab>,
) -> Entity<MainWindow> {
    docked_sized(chrome, window, cx, facts, outputs, tab, None)
}

/// [`docked`], the dock dragged to `height` when there is one.
fn docked_sized(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
    facts: DockFacts,
    outputs: Vec<(u128, Output)>,
    tab: Option<DockTab>,
    height: Option<f32>,
) -> Entity<MainWindow> {
    let app = cx.new(|_| fixtures::crowded().selecting(workspace_id(WORKSPACE)));
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.set_dock_open(workspace_id(WORKSPACE), tab.is_some());
                saved.dock_height = height;
                if let Some(tab) = tab {
                    saved.dock_tabs.insert(workspace_id(WORKSPACE), tab);
                }
            },
            cx,
        );
    });
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let dock = main.read(cx).dock().clone();
    let state = dock.read(cx).state().clone();
    let outputs = outputs
        .into_iter()
        .map(|(n, output)| (terminal_id(n), output))
        .collect();
    state.update(cx, |state, cx| state.show_offline(facts, outputs, cx));
    main
}

/// A dock that has run setup and a dev server, with a Shell.
fn busy() -> DockFacts {
    facts(
        workspace_id(WORKSPACE),
        vec![exited(setup_terminal(), 0), dev_server(), shell(3, 1)],
    )
}

fn collapsed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    docked(chrome, window, cx, busy(), Vec::new(), None).into()
}

/// The finished setup of a script of several lines, which the header draws as
/// its first command.
fn setup_script(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut facts = facts(
        workspace_id(WORKSPACE),
        vec![exited(setup_terminal(), 0), shell(3, 1)],
    );
    facts.scripts.setup = Some(SETUP_SCRIPT.to_owned());
    on_setup_tab(chrome, window, cx, facts)
}

/// Setup still running beside a Shell, drawn in `chrome` in `window` with `cx`.
fn setup(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let facts = facts(workspace_id(WORKSPACE), vec![setup_terminal(), shell(3, 1)]);
    on_setup_tab(chrome, window, cx, facts)
}

/// The dock over `facts` in `chrome`, on its Setup tab with setup's output,
/// built in `window` with `cx`.
fn on_setup_tab(chrome: Chrome, window: &mut Window, cx: &mut App, facts: DockFacts) -> AnyView {
    let outputs = vec![(1, output::setup())];
    docked(chrome, window, cx, facts, outputs, Some(DockTab::Setup)).into()
}

fn run(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let outputs = vec![(2, output::dev_server())];
    docked(chrome, window, cx, busy(), outputs, Some(DockTab::Run)).into()
}

fn run_menu(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let facts = facts(
        workspace_id(WORKSPACE),
        vec![exited(setup_terminal(), 0), shell(3, 1)],
    );
    let main = docked(chrome, window, cx, facts, Vec::new(), Some(DockTab::Run));
    let dock = main.read(cx).dock().clone();
    dock.update(cx, |dock, cx| dock.toggle_run_menu(window, cx));
    main.into()
}

fn resized(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let tab = DockTab::Terminal {
        terminal: terminal_id(3),
    };
    let outputs = vec![(3, output::colours())];
    docked_sized(chrome, window, cx, busy(), outputs, Some(tab), Some(420.)).into()
}

fn colours(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut facts = busy();
    let mut serving = shell(4, 2);
    serving.command = Some("bun".to_owned());
    facts.dock.terminals.push(serving);
    let tab = DockTab::Terminal {
        terminal: terminal_id(3),
    };
    let outputs = vec![(3, output::colours())];
    docked(chrome, window, cx, facts, outputs, Some(tab)).into()
}

fn password(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut waiting = setup_terminal();
    waiting.prompt = Some("[sudo] password for you:".to_owned());
    let facts = facts(workspace_id(WORKSPACE), vec![waiting, shell(3, 1)]);
    let outputs = vec![(1, output::password())];
    let main = docked(chrome, window, cx, facts, outputs, Some(DockTab::Setup));
    let dock = main.read(cx).dock().clone();
    dock.update(cx, |dock, cx| {
        dock.type_password("correct horse", window, cx);
    });
    main.into()
}

/// A Shell that couldn't start: why, Restart and Close. One whose program
/// exited closes its tab.
fn ended(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut broken = shell(3, 1);
    broken.state = TerminalState::Failed {
        failure: SpawnFailure::ShellMissing,
    };
    let facts = facts(
        workspace_id(WORKSPACE),
        vec![exited(setup_terminal(), 0), broken],
    );
    let tab = DockTab::Terminal {
        terminal: terminal_id(3),
    };
    docked(chrome, window, cx, facts, Vec::new(), Some(tab)).into()
}

fn restored(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut back = shell(3, 1);
    back.restored = true;
    let facts = facts(
        workspace_id(WORKSPACE),
        vec![exited(setup_terminal(), 0), back],
    );
    let tab = DockTab::Terminal {
        terminal: terminal_id(3),
    };
    let outputs = vec![(3, output::restored())];
    docked(chrome, window, cx, facts, outputs, Some(tab)).into()
}

fn no_setup_script(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut facts = facts(workspace_id(WORKSPACE), vec![shell(3, 1)]);
    facts.scripts.setup = None;
    docked(chrome, window, cx, facts, Vec::new(), Some(DockTab::Setup)).into()
}

fn no_run_scripts(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let facts = DockFacts {
        scripts: Scripts::default(),
        ..facts(workspace_id(WORKSPACE), vec![shell(3, 1)])
    };
    docked(chrome, window, cx, facts, Vec::new(), Some(DockTab::Run)).into()
}
