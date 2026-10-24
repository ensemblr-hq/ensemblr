use std::collections::BTreeMap;

use ensemblr_core::BoardColumn;

use super::{Availability, COMMANDS, CommandId, Ctx, Keys, MenuPlace, Scope, availability, find};
use crate::model::View;
use crate::model::workspaces::testing::workspace_id;
use crate::strings::commands::{label, reason};

/// Every id the table must hold: a new command fails this until it is
/// listed here and in the table (`exhaustive` won't compile otherwise).
fn every_id() -> Vec<CommandId> {
    let mut ids = vec![
        CommandId::NewWorkspace,
        CommandId::OpenProject,
        CommandId::ShowBoard,
        CommandId::ShowHistory,
        CommandId::JumpToNeedsYou,
        CommandId::NextWorkspace,
        CommandId::PreviousWorkspace,
        CommandId::MoveWorkspaceDown,
        CommandId::MoveWorkspaceUp,
        CommandId::ToggleSidebar,
        CommandId::ToggleRightPanel,
        CommandId::ToggleDock,
        CommandId::SearchWorkspaces,
        CommandId::PinWorkspace,
        CommandId::RenameWorkspace,
        CommandId::ArchiveWorkspace,
        CommandId::RestoreWorkspace,
        CommandId::DeleteWorkspace,
        CommandId::CopyBranchName,
        CommandId::OpenWorkspace,
        CommandId::SelectLeft,
        CommandId::SelectRight,
        CommandId::SelectUp,
        CommandId::SelectDown,
        CommandId::MoveCardLeft,
        CommandId::MoveCardRight,
        CommandId::MoveCardUp,
        CommandId::MoveCardDown,
        CommandId::CardMenu,
        CommandId::NextRegion,
        CommandId::PreviousRegion,
        CommandId::Dismiss,
        CommandId::ShowMainWindow,
        CommandId::OpenAtLogin,
        CommandId::About,
        CommandId::HideApp,
        CommandId::HideOthers,
        CommandId::ShowAll,
        CommandId::Quit,
        CommandId::StopAllAndQuit,
        CommandId::CloseWindow,
        CommandId::Minimize,
        CommandId::Zoom,
        CommandId::ShowShortcuts,
        CommandId::Retry,
    ];
    ids.extend(crate::model::board::COLUMNS.map(CommandId::MoveToColumn));
    ids.extend(super::terminals::TerminalCommand::ALL.map(CommandId::Terminal));
    ids.extend(super::review::ReviewCommand::ALL.map(CommandId::Review));
    ids.iter().copied().for_each(exhaustive);
    ids
}

/// Fails to compile when a command is added without a thought for the
/// list above.
const fn exhaustive(id: CommandId) {
    match id {
        CommandId::NewWorkspace
        | CommandId::OpenProject
        | CommandId::ShowBoard
        | CommandId::ShowHistory
        | CommandId::JumpToNeedsYou
        | CommandId::NextWorkspace
        | CommandId::PreviousWorkspace
        | CommandId::MoveWorkspaceDown
        | CommandId::MoveWorkspaceUp
        | CommandId::ToggleSidebar
        | CommandId::ToggleRightPanel
        | CommandId::ToggleDock
        | CommandId::SearchWorkspaces
        | CommandId::PinWorkspace
        | CommandId::RenameWorkspace
        | CommandId::ArchiveWorkspace
        | CommandId::RestoreWorkspace
        | CommandId::DeleteWorkspace
        | CommandId::CopyBranchName
        | CommandId::OpenWorkspace
        | CommandId::SelectLeft
        | CommandId::SelectRight
        | CommandId::SelectUp
        | CommandId::SelectDown
        | CommandId::MoveCardLeft
        | CommandId::MoveCardRight
        | CommandId::MoveCardUp
        | CommandId::MoveCardDown
        | CommandId::CardMenu
        | CommandId::MoveToColumn(_)
        // The tray's data items, made per Workspace: not in the table.
        | CommandId::OpenWorkspaceById(_)
        | CommandId::NextRegion
        | CommandId::PreviousRegion
        | CommandId::Dismiss
        | CommandId::ShowMainWindow
        | CommandId::OpenAtLogin
        | CommandId::About
        | CommandId::HideApp
        | CommandId::HideOthers
        | CommandId::ShowAll
        | CommandId::Quit
        | CommandId::StopAllAndQuit
        | CommandId::CloseWindow
        | CommandId::Minimize
        | CommandId::Zoom
        | CommandId::ShowShortcuts
        | CommandId::Retry
        // Listed from their own table's `ALL`.
        | CommandId::Terminal(_)
        | CommandId::Review(_) => {}
    }
}

/// The fixture contexts: no window, disconnected, the Board, a Workspace
/// selected, nothing selected.
pub(crate) fn contexts() -> Vec<(&'static str, Ctx)> {
    let base = Ctx {
        window_open: true,
        connected: true,
        selected: None,
        view: View::Workspace,
        sessions_running: 3,
        needs_you: 2,
        sidebar: true,
        terminals: super::terminals::TerminalCtx::default(),
        review: super::review::Facts::default(),
    };
    vec![
        (
            "no window",
            Ctx {
                window_open: false,
                ..base.clone()
            },
        ),
        (
            "disconnected",
            Ctx {
                connected: false,
                selected: Some(workspace_id(1)),
                ..base.clone()
            },
        ),
        (
            "board",
            Ctx {
                view: View::Board,
                selected: Some(workspace_id(1)),
                ..base.clone()
            },
        ),
        (
            "workspace selected",
            Ctx {
                selected: Some(workspace_id(1)),
                ..base.clone()
            },
        ),
        (
            "nothing selected",
            Ctx {
                needs_you: 0,
                sessions_running: 0,
                ..base
            },
        ),
    ]
}

#[test]
fn every_command_is_in_the_table_once() {
    let mut counts: BTreeMap<CommandId, usize> = BTreeMap::new();
    for command in COMMANDS {
        *counts.entry(command.id).or_default() += 1;
    }
    for id in every_id() {
        assert_eq!(counts.get(&id), Some(&1), "{id:?}");
    }
    assert_eq!(counts.len(), every_id().len());
}

#[test]
fn every_command_has_its_words_and_its_action() {
    let mut names = std::collections::BTreeSet::new();
    for id in every_id() {
        assert!(!label(id).trim().is_empty(), "{id:?} has no label");
        let action = super::action(id);
        assert!(!gpui::is_no_action(action.as_ref()), "{id:?} has no action");
        names.insert(action.name());
    }
    // The five columns share one action.
    assert_eq!(names.len(), every_id().len() - 4);
}

#[test]
fn every_command_has_a_label_and_a_place_or_a_key() {
    for command in COMMANDS {
        assert!(!label(command.id).trim().is_empty(), "{:?}", command.id);
        assert!(
            !command.places.is_empty() || command.keys != Keys::None,
            "{:?} can't be reached: no menu, no key",
            command.id
        );
    }
}

#[test]
fn no_two_commands_share_a_global_chord() {
    let mut seen = BTreeMap::new();
    for command in COMMANDS {
        if let Keys::Global(chord) = command.keys {
            let before = seen.insert(chord, command.id);
            assert!(
                before.is_none(),
                "{chord} is {before:?}'s and {:?}'s",
                command.id
            );
        }
    }
}

#[test]
fn no_global_chord_shadows_a_context_chord() {
    let globals: Vec<&str> = COMMANDS
        .iter()
        .filter_map(|command| match command.keys {
            Keys::Global(chord) => Some(chord),
            _ => None,
        })
        .collect();
    for command in COMMANDS {
        if let Keys::Context(context, chord) = command.keys {
            assert!(
                !globals.contains(&chord),
                "a global {chord} would win over {:?} in {context}",
                command.id
            );
        }
    }
}

#[test]
fn every_command_is_live_somewhere_or_says_why() {
    let contexts = contexts();
    for command in COMMANDS {
        let mut live = false;
        for (name, ctx) in &contexts {
            match availability(command.id, ctx) {
                Availability::Live => live = true,
                Availability::Disabled(why) => {
                    assert!(!reason(why).trim().is_empty(), "{:?} in {name}", command.id);
                }
            }
        }
        // The right panel and the dock arrive with phases 10 and 9.
        let later = matches!(
            command.id,
            CommandId::ToggleRightPanel
                | CommandId::ToggleDock
                | CommandId::Terminal(_)
                | CommandId::Review(_)
        );
        assert!(live || later, "{:?} is never live", command.id);
    }
}

#[test]
fn app_commands_are_live_with_no_window() {
    let (_, no_window) = &contexts()[0];
    for command in COMMANDS {
        let live = availability(command.id, no_window).is_live();
        assert_eq!(live, command.scope == Scope::App, "{:?}", command.id);
    }
}

#[test]
fn the_workspace_menu_acts_on_its_own_workspace() {
    let (_, nothing) = &contexts()[4];
    let id = CommandId::MoveToColumn(BoardColumn::Done);
    assert!(!availability(id, nothing).is_live());
    assert!(availability(id, &nothing.for_workspace(workspace_id(2))).is_live());
}

#[test]
fn the_tray_opens_the_window_first_and_quits_last() {
    use super::menus::{Entry, entries};
    assert_eq!(
        entries(MenuPlace::Tray),
        [
            Entry::Command(CommandId::ShowMainWindow),
            Entry::Separator,
            Entry::Command(CommandId::Quit),
            Entry::Command(CommandId::StopAllAndQuit),
        ]
    );
    assert!(find(CommandId::ShowMainWindow).is_some());
}

/// Opens the Main window on each fixture, in each view, and checks GPUI
/// offers exactly the commands `availability` calls live: `App`'s
/// `is_action_available`, the window's dispatch path and the global
/// handlers, which is what AppKit asks for each menu item (`docs/gpui.md`
/// §Menus).
#[gpui::test]
fn live_means_a_handler_is_registered(cx: &mut gpui::TestAppContext) {
    use gpui::AppContext as _;

    use crate::state::app::AppState;
    use crate::state::layout::Layout;
    use crate::ui::main_window::MainWindow;
    use crate::ui::snapshots::fixtures;

    cx.update(ensemblr_ui::theme::init);
    let chrome = ensemblr_ui::title_bar::Chrome::Linux {
        controls: gpui::WindowControls::default(),
        decorated: false,
    };
    let states = [
        ("crowded", fixtures::crowded as fn() -> AppState),
        ("empty", fixtures::empty),
        ("connecting", fixtures::connecting),
        ("unreachable", fixtures::unreachable),
    ];
    // The start's own App-scope handlers (`app::start`), as stand-ins: the
    // eight are global, so GPUI offers them in every state.
    cx.update(|cx| {
        cx.on_action(|_: &super::ShowMainWindow, _| {});
        cx.on_action(|_: &super::OpenAtLogin, _| {});
        cx.on_action(|_: &super::About, _| {});
        cx.on_action(|_: &super::HideApp, _| {});
        cx.on_action(|_: &super::HideOthers, _| {});
        cx.on_action(|_: &super::ShowAll, _| {});
        cx.on_action(|_: &super::Quit, _| {});
        cx.on_action(|_: &super::StopAllAndQuit, _| {});
    });
    for (name, state) in states {
        let app = cx.new(|_| state());
        let layout = cx.new(|_| Layout::in_memory());
        cx.update(|cx| super::handlers::app_actions(&app, cx));
        let (_, window) = cx.add_window_view(|window, cx| {
            MainWindow::new(app.clone(), layout.clone(), chrome, window, cx)
        });
        window.update(|window, _| window.activate_window());
        for view in [View::Workspace, View::Board, View::History] {
            app.update(window, |app, cx| app.show(view, cx));
            window.run_until_parked();
            let ctx = window.update(|_, cx| Ctx::of(app.read(cx), layout.read(cx).saved(), true));
            for command in COMMANDS {
                let action = super::action(command.id);
                let offered = window
                    .cx
                    .update(|cx| cx.is_action_available(action.as_ref()));
                assert_eq!(
                    offered,
                    availability(command.id, &ctx).is_live(),
                    "{:?} on {view:?} in {name}",
                    command.id
                );
            }
        }
    }
}
