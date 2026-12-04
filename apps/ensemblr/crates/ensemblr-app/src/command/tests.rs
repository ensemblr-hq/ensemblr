use std::collections::BTreeMap;

use ensemblr_core::BoardColumn;

use super::agent::AgentCommand;
use super::chat::ChatTabCommand;
use super::review::ReviewCommand;
use super::{
    Availability, CommandId, Ctx, DisabledReason, Keys, MenuPlace, Scope, all, availability, find,
};
use crate::model::View;
use crate::model::workspaces::testing::workspace_id;
use crate::strings::commands::{label, reason};

/// Every id the table must hold: a new command fails this until it is
/// listed here and in the table (`exhaustive` won't compile otherwise).
fn every_id() -> Vec<CommandId> {
    let mut ids = vec![
        CommandId::NewWorkspace,
        CommandId::CreateWorkspaceFrom,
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
        CommandId::ChangeBaseBranch,
        CommandId::ArchiveWorkspace,
        CommandId::RestoreWorkspace,
        CommandId::DeleteWorkspace,
        CommandId::LockWorkspace,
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
    ids.extend(ReviewCommand::ALL.map(CommandId::Review));
    ids.extend(super::settings::every_id());
    ids.extend(super::chat::COMMANDS.iter().map(|command| command.id));
    ids.extend(AgentCommand::ALL.map(CommandId::Agent));
    ids.extend(super::integrations::IntegrationsCommand::ALL.map(CommandId::Integrations));
    ids.extend(super::linear_script::LinearScriptCommand::ALL.map(CommandId::LinearScript));
    ids.extend(super::cutover::CutoverCommand::ALL.map(CommandId::Cutover));
    ids.extend(super::updates::COMMANDS.iter().map(|command| command.id));
    ids.extend(super::environments::EnvironmentCommand::ALL.map(CommandId::Environment));
    ids.extend(super::fixes::FixCommand::ALL.map(CommandId::Fixes));
    ids.extend(super::worktrees::WorktreeCommand::ALL.map(CommandId::Worktree));
    ids.extend(super::activity::COMMANDS.iter().map(|command| command.id));
    ids.extend(super::failures::COMMANDS.iter().map(|command| command.id));
    ids.iter().copied().for_each(exhaustive);
    ids
}

/// Fails to compile when a command is added without a thought for the
/// list above.
///
/// Not in the table: the tray's data items, made per Workspace. The tables'
/// own commands are listed from their `ALL`, `every_id` or `COMMANDS`.
const fn exhaustive(id: CommandId) {
    match id {
        CommandId::NewWorkspace
        | CommandId::CreateWorkspaceFrom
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
        | CommandId::ChangeBaseBranch
        | CommandId::ArchiveWorkspace
        | CommandId::RestoreWorkspace
        | CommandId::DeleteWorkspace
        | CommandId::LockWorkspace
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
        | CommandId::Terminal(_)
        | CommandId::Review(_)
        | CommandId::Settings(_)
        | CommandId::ChatTab(_)
        | CommandId::Agent(_)
        | CommandId::Integrations(_)
        | CommandId::LinearScript(_)
        | CommandId::Cutover(_)
        | CommandId::RestartToUpdate
        | CommandId::CheckForUpdates
        | CommandId::Environment(_)
        | CommandId::Fixes(_)
        | CommandId::Activity(_)
        | CommandId::Failure(_)
        | CommandId::Worktree(_) => {}
    }
}

/// The fixture contexts: no window, disconnected, the Board, a Workspace
/// selected, nothing selected, an update ready on this Machine, and a row
/// ticked in History.
pub(crate) fn contexts() -> Vec<(&'static str, Ctx)> {
    let base = Ctx {
        update_ready: false,
        update_busy: false,
        update_check: false,
        updates_off: false,
        window_open: true,
        connected: true,
        selected: None,
        view: View::Workspace,
        sessions_running: 3,
        needs_you: 2,
        sidebar: true,
        terminals: super::terminals::TerminalCtx::default(),
        review: super::review::Facts::default(),
        chat: crate::model::chat::ChatCtx::default(),
        agent: crate::model::agent::AgentCtx::default(),
        integrations: crate::model::integrations::IntegrationsCtx::default(),
        environments: super::environments::EnvironmentFacts::default(),
        busy: BTreeMap::new(),
        ticked: Vec::new(),
        setup_runs: false,
        live_children: 0,
        activity: super::activity::Facts::default(),
        failures: super::failures::Facts::default(),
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
                ..base.clone()
            },
        ),
        (
            "update ready",
            Ctx {
                update_ready: true,
                update_check: true,
                ..base.clone()
            },
        ),
        (
            "a row ticked in History",
            Ctx {
                view: View::History,
                ticked: vec![workspace_id(2)],
                ..base
            },
        ),
    ]
}

/// Lock is off with a live Workspace selected, in the palette and in its
/// menus, and on for a History row.
#[test]
fn lock_runs_only_on_an_archived_workspace() {
    let (_, selected) = &contexts()[3];
    let off = Availability::Disabled(DisabledReason::NothingSelected);
    assert_eq!(availability(CommandId::LockWorkspace, selected), off);
    let live = selected.for_workspace(workspace_id(1));
    assert_eq!(availability(CommandId::LockWorkspace, &live), off);
    let row = selected.for_archived(workspace_id(2));
    assert_eq!(
        availability(CommandId::LockWorkspace, &row),
        Availability::Live
    );
}

#[test]
fn every_command_is_in_the_table_once() {
    let mut counts: BTreeMap<CommandId, usize> = BTreeMap::new();
    for command in all() {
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
    // A data command's values share one action: the five columns, say.
    let families: std::collections::BTreeSet<CommandId> =
        every_id().into_iter().map(family).collect();
    assert_eq!(names.len(), families.len());
}

/// The command whose action `id` shares.
const fn family(id: CommandId) -> CommandId {
    match id {
        CommandId::MoveToColumn(_) => CommandId::MoveToColumn(BoardColumn::Backlog),
        CommandId::Settings(command) => CommandId::Settings(super::settings::family(command)),
        CommandId::ChatTab(ChatTabCommand::GoToTab(_)) => {
            CommandId::ChatTab(ChatTabCommand::GoToTab(1))
        }
        id => id,
    }
}

#[test]
fn every_command_has_a_label_and_a_place_or_a_key() {
    for command in all() {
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
    for command in all() {
        if let Some(chord) = command.keys.global() {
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
    let globals: Vec<&str> = all().filter_map(|command| command.keys.global()).collect();
    for command in all() {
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
    for command in all() {
        let mut live = false;
        for (name, ctx) in &contexts {
            match availability(command.id, ctx) {
                Availability::Live => live = true,
                Availability::Disabled(why) => {
                    assert!(!reason(why).trim().is_empty(), "{:?} in {name}", command.id);
                }
            }
        }
        // Stop needs a running turn, Reopen Closed Tab a closed tab and the
        // terminals a Workspace's dock, which `command::chat`'s and
        // `command::terminals`' own tests set up; Mark Ready, Merge and Fix Errors need a pull request, which
        // `command::review`'s does, and the plan's four a plan waiting,
        // which `command::agent`'s does.
        let later = matches!(
            command.id,
            CommandId::Terminal(_)
                | CommandId::Review(
                    ReviewCommand::MarkPrReady | ReviewCommand::MergePr | ReviewCommand::FixErrors
                )
                | CommandId::ChatTab(ChatTabCommand::Stop | ChatTabCommand::ReopenClosedTab)
                | CommandId::Agent(
                    AgentCommand::ApprovePlan
                        | AgentCommand::RefinePlan
                        | AgentCommand::HandOffPlan
                        | AgentCommand::OpenPlan
                )
                // A client id, a linked issue or a selected Tracker issue,
                // which `command::integrations`' own test sets up.
                | CommandId::Integrations(_)
                // Disabled until B5, B7 and B8 land their handlers.
                | CommandId::Environment(_)
                // Live only while an Install or a Sign-in runs.
                | CommandId::Fixes(_)
                | CommandId::Activity(_)
                | CommandId::Failure(_)
                // Live while a Workspace has a live child, which
                // `command::worktrees`' own test sets up.
                | CommandId::Worktree(
                    super::worktrees::WorktreeCommand::Merge
                        | super::worktrees::WorktreeCommand::Discard
                        | super::worktrees::WorktreeCommand::OpenTerminal
                        | super::worktrees::WorktreeCommand::Reveal
                )
        );
        assert!(live || later, "{:?} is never live", command.id);
    }
}

#[test]
fn app_commands_are_live_with_no_window() {
    let (_, no_window) = &contexts()[0];
    for command in all() {
        let live = availability(command.id, no_window).is_live();
        assert_eq!(live, command.scope == Scope::App, "{:?}", command.id);
    }
}

#[test]
fn the_sidebar_toggle_is_off_where_a_view_covers_the_sidebar() {
    let (_, base) = &contexts()[3];
    let toggles = |view: View| {
        let ctx = Ctx {
            view,
            ..base.clone()
        };
        availability(CommandId::ToggleSidebar, &ctx).is_live()
    };
    assert!(toggles(View::Workspace));
    assert!(toggles(View::Board));
    assert!(!toggles(View::Onboarding));
    assert!(!toggles(View::Cutover));
    assert!(!toggles(View::Settings(
        crate::model::settings::Route::default()
    )));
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
            let ctx =
                window.update(|_, cx| Ctx::of(app.read(cx), layout.read(cx).saved(), true, cx));
            for command in all() {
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

/// `chord` as one platform binds it: `secondary` is ⌘ on macOS and Ctrl on
/// Linux, and the modifiers come in one order.
fn resolved(chord: &str, mac: bool) -> String {
    let mut parts: Vec<&str> = chord.split('-').collect();
    let key = parts.pop().unwrap_or_default();
    let mut modifiers: Vec<&str> = parts
        .into_iter()
        .map(|modifier| match modifier {
            "secondary" if mac => "cmd",
            "secondary" => "ctrl",
            modifier => modifier,
        })
        .collect();
    modifiers.sort_unstable();
    modifiers.push(key);
    modifiers.join("-")
}

#[test]
fn no_chord_collides_on_either_platform() {
    for mac in [true, false] {
        let mut seen: BTreeMap<(Option<&str>, String), CommandId> = BTreeMap::new();
        for command in all() {
            let (context, chord) = match command.keys {
                Keys::None => continue,
                Keys::Platform { mac: chord, .. } if mac => (None, chord),
                Keys::Global(chord) | Keys::Platform { linux: chord, .. } => (None, chord),
                Keys::Context(context, chord) => (Some(context), chord),
            };
            let key = (context, resolved(chord, mac));
            let before = seen.insert(key.clone(), command.id);
            assert!(
                before.is_none(),
                "{key:?} is {before:?}'s and {:?}'s on {}",
                command.id,
                if mac { "macOS" } else { "Linux" }
            );
        }
        // A chord with no context wins over the same chord in one.
        for ((context, chord), id) in &seen {
            if context.is_some() {
                assert!(
                    !seen.contains_key(&(None, chord.clone())),
                    "{chord} shadows {id:?}"
                );
            }
        }
    }
}

#[test]
fn every_command_has_a_menu_place_unless_it_is_a_binding() {
    for command in all() {
        assert!(
            command.is_binding() || !command.places.is_empty(),
            "{:?} has no menu place and isn't a context key",
            command.id
        );
    }
}

#[test]
fn a_tooltip_names_the_keys_of_its_own_key_context() {
    let keys = |command| find(CommandId::ChatTab(command)).and_then(|found| found.keys.any());
    // Jump to latest answers End only in the timeline, where its button is.
    assert_eq!(keys(ChatTabCommand::JumpToLatest), Some("end"));
    assert_eq!(keys(ChatTabCommand::NewTab), Some("secondary-t"));
}
