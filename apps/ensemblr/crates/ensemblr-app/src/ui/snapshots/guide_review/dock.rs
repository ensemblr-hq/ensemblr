//! The dock's guide pictures: a setup that has not run and one that
//! finished, a Child worktree's Shell, an underlined link and the archive
//! script's notice.

use ensemblr_client::Notice;
use ensemblr_core::terminal::TerminalKind;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;

use super::{existing, guide};
use crate::model::dock::testing::{exited, facts, terminal, terminal_id};
use crate::model::dock::{DockFacts, DockTab};
use crate::model::terminal::fixtures::{self as output, Output};
use crate::model::workspaces::testing::workspace_id;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::snapshots::fixtures;
use crate::ui::snapshots::surface::Surface;

/// The Workspace the dock scenes show.
const WORKSPACE: u128 = 11;

/// Returns this file's scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide("guide-rev-setup-not-run", setup_not_run, None),
        guide("guide-rev-setup-finished", setup_finished, None),
        guide("guide-rev-child-terminal", child_terminal, None),
        guide(
            "guide-rev-terminal-link",
            terminal_link,
            Some(|d| d.hover_link("terminal", 170., 30.)),
        ),
        guide("guide-rev-archive-failed", archive_failed, None),
    ]
}

/// Returns the Main window of the website Workspace, its dock open on `tab`
/// over `facts`, with `outputs` in its terminals, in `chrome`, `window` and
/// `cx`.
fn docked(
    facts: DockFacts,
    outputs: Vec<(u128, Output)>,
    tab: DockTab,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| fixtures::crowded().selecting(workspace_id(WORKSPACE)));
    let layout = cx.new(|_| Layout::in_memory());
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.set_dock_open(workspace_id(WORKSPACE), true);
                saved.dock_tabs.insert(workspace_id(WORKSPACE), tab);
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
    main.into()
}

/// The Setup tab of a Workspace whose setup script never ran.
fn setup_not_run(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let facts = facts(
        workspace_id(WORKSPACE),
        vec![terminal(3, TerminalKind::Shell { ordinal: 1 })],
    );
    docked(facts, Vec::new(), DockTab::Setup, chrome, window, cx)
}

/// The Setup tab after the script that printed the lines above it ended well,
/// drawn with `chrome` in `window` and built with `cx`. Returns the view.
fn setup_finished(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let facts = facts(
        workspace_id(WORKSPACE),
        vec![
            exited(terminal(1, TerminalKind::Setup), 0),
            terminal(3, TerminalKind::Shell { ordinal: 1 }),
        ],
    );
    let outputs = vec![(1, output::setup_finished())];
    docked(facts, outputs, DockTab::Setup, chrome, window, cx)
}

/// The dock on a Shell that runs in a Child worktree.
fn child_terminal(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let child = ensemblr_core::WorktreeId::from_uuid(uuid::Uuid::from_u128(0x51));
    let mut shell = terminal(3, TerminalKind::Shell { ordinal: 1 });
    shell.worktree = Some(child);
    let mut facts = facts(workspace_id(WORKSPACE), vec![shell]);
    facts.worktrees = vec![(child, "rate-limits".to_owned())];
    let tab = DockTab::Terminal {
        terminal: terminal_id(3),
    };
    let outputs = vec![(3, output::colours())];
    docked(facts, outputs, tab, chrome, window, cx)
}

/// A running script's output that names an address in plain text.
fn terminal_link(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut server = terminal(
        2,
        TerminalKind::Run {
            script: "dev-server".to_owned(),
        },
    );
    server.port = Some(4000);
    let facts = facts(workspace_id(WORKSPACE), vec![server]);
    let outputs = vec![(2, output::plain_link())];
    docked(facts, outputs, DockTab::Run, chrome, window, cx)
}

/// The Main window after an archive script failed.
fn archive_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let view = existing("dock-collapsed", chrome, window, cx);
    let said = crate::strings::notices::of(&Notice::ArchiveScriptFailed { status: Some(1) });
    window.defer(cx, move |window, cx| {
        window.push_notification(Notification::info(said), cx);
    });
    view
}
