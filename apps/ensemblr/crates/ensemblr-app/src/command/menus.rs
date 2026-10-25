//! The menus, from the table (phase 7, Builder B): the macOS menu bar
//! (ADR 0063's shape: the app menu, then File, Edit, View, Window and
//! Help), the Linux title-band menu with the same five, and the Workspace
//! row and card menu. No menu starts or ends with a separator.
//!
//! [`entries`] lays a place out from [`super::all`] once, and every menu is
//! built from it. Only a command with a global chord, or none, sits in the
//! menu bar: AppKit claims an item's key before the view sees it, so a
//! context chord there would win everywhere (Ensemblr 0.2 ADR 0046). A
//! Workspace menu's items act on their own Workspace through `on_click`
//! and carry no action, so they show no key either.
//!
//! View holds a Run submenu with one item a run script of the Workspace on
//! screen (phase 9): the in-app menu builds it as it opens, and the menu
//! bar is set again when the scripts change ([`set_run_scripts`]), with no
//! accelerators (guide 13). Launch Terminal Agent is absent, not disabled,
//! while Terminal agents are off (Ensemblr 0.2's harnesses document).

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::script_label;
use gpui::{App, Context, Global, Menu, MenuItem, OsAction, SharedString, SystemMenuType, Window};
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_component::menu::{PopupMenu, PopupMenuItem};

use super::terminals::{RunScript, TerminalCommand};
use super::{CommandId, Ctx, MenuPlace, action, all, availability, review};
use crate::strings::commands::{self as words, label};
use crate::strings::terminals::RUN_MENU;

/// One line of a menu, as the table lays it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A command.
    Command(CommandId),
    /// A line between two groups.
    Separator,
    /// The Services submenu (macOS).
    Services,
    /// The Run submenu: one item a run script of the Workspace on screen
    /// (phase 9).
    RunScripts,
    /// A submenu of commands: `Move to ▸`, and File's `Pull Request ▸` and
    /// `Changes ▸` (phase 10).
    Submenu(&'static str, Vec<CommandId>),
}

/// The menus of the menu bar, by name, with their place.
pub(crate) const BAR: [(&str, Option<MenuPlace>); 6] = [
    (words::MENU_APP, Some(MenuPlace::App)),
    (words::MENU_FILE, Some(MenuPlace::File)),
    (words::MENU_EDIT, None),
    (words::MENU_VIEW, Some(MenuPlace::View)),
    (words::MENU_WINDOW, Some(MenuPlace::Window)),
    (words::MENU_HELP, Some(MenuPlace::Help)),
];

/// Whether `id` belongs in Linux's menus: the app menu's Hide items are
/// macOS's.
const fn on_linux(id: CommandId) -> bool {
    !matches!(
        id,
        CommandId::HideApp | CommandId::HideOthers | CommandId::ShowAll
    )
}

/// The submenu `id` sits in, if any.
const fn submenu(id: CommandId) -> Option<&'static str> {
    match id {
        CommandId::MoveToColumn(_) => Some(words::MOVE_TO),
        CommandId::Review(command) => review::submenu(command),
        _ => None,
    }
}

/// `place`'s lines from the table: its commands in order, a separator
/// between groups, the Services submenu before the app menu's Hide
/// group, the Move to submenu for the columns, and phase 10's two File
/// submenus.
pub(crate) fn entries(place: MenuPlace) -> Vec<Entry> {
    let mut listed: Vec<(u8, &super::Command)> = all()
        .filter_map(|command| {
            let (_, at) = command.places.iter().find(|(where_, _)| *where_ == place)?;
            Some((*at, command))
        })
        .collect();
    // In table order within a group, the groups in their own order.
    listed.sort_by_key(|(at, _)| *at);
    let mut entries = Vec::new();
    let mut group = None;
    for (at, command) in listed {
        if group.is_some_and(|group| group != at) {
            entries.push(Entry::Separator);
        }
        if place == MenuPlace::App && at == 3 && group != Some(3) {
            entries.push(Entry::Services);
            entries.push(Entry::Separator);
        }
        group = Some(at);
        match submenu(command.id) {
            Some(name) => match entries.last_mut() {
                Some(Entry::Submenu(open, ids)) if *open == name => ids.push(command.id),
                _ => entries.push(Entry::Submenu(name, vec![command.id])),
            },
            None => entries.push(Entry::Command(command.id)),
        }
        if command.id == CommandId::Terminal(TerminalCommand::RunOrStopDefaultScript) {
            entries.push(Entry::RunScripts);
        }
    }
    entries
}

/// Launch Terminal Agent, which is absent rather than disabled while
/// Terminal agents are off.
const LAUNCH_AGENT: CommandId = CommandId::Terminal(TerminalCommand::LaunchTerminalAgent);

/// What the menu bar was last set with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct BarState {
    open_at_login: bool,
    /// The run scripts of the Workspace on screen, by name.
    scripts: Vec<String>,
}

impl Global for BarState {}

/// The menu bar, with Open at Login checked when `open_at_login` says.
#[cfg(test)]
pub(crate) fn bar(open_at_login: bool) -> Vec<Menu> {
    bar_with(&BarState {
        open_at_login,
        scripts: Vec::new(),
    })
}

/// The menu bar `state` makes. Terminal agents are off until phase 15's
/// config says otherwise, so Launch Terminal Agent is absent from it.
fn bar_with(state: &BarState) -> Vec<Menu> {
    BAR.iter()
        .map(|(name, place)| {
            let items = place.map_or_else(edit, |place| {
                entries(place)
                    .into_iter()
                    .filter(|entry| *entry != Entry::Command(LAUNCH_AGENT))
                    .filter_map(|entry| bar_item(&entry, state))
                    .collect()
            });
            Menu::new(*name).items(items)
        })
        .collect()
}

/// Edit: what text fields answer, then the table's own Edit commands
/// (phase 8's Send and Stop).
fn edit() -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::os_action(words::UNDO, Undo, OsAction::Undo),
        MenuItem::os_action(words::REDO, Redo, OsAction::Redo),
        MenuItem::separator(),
        MenuItem::os_action(words::CUT, Cut, OsAction::Cut),
        MenuItem::os_action(words::COPY, Copy, OsAction::Copy),
        MenuItem::os_action(words::PASTE, Paste, OsAction::Paste),
        MenuItem::os_action(words::SELECT_ALL, SelectAll, OsAction::SelectAll),
    ];
    let table = entries(MenuPlace::Edit);
    if !table.is_empty() {
        items.push(MenuItem::separator());
        let state = BarState::default();
        items.extend(table.iter().filter_map(|entry| bar_item(entry, &state)));
    }
    items
}

/// One line of the menu bar; an empty Run submenu is none.
fn bar_item(entry: &Entry, state: &BarState) -> Option<MenuItem> {
    let open_at_login = state.open_at_login;
    Some(match entry {
        Entry::Command(id) => bar_action(*id, open_at_login),
        Entry::Separator => MenuItem::separator(),
        Entry::Services => MenuItem::os_submenu(words::MENU_SERVICES, SystemMenuType::Services),
        Entry::Submenu(name, ids) => MenuItem::submenu(
            Menu::new(*name).items(ids.iter().map(|id| bar_action(*id, open_at_login))),
        ),
        Entry::RunScripts if state.scripts.is_empty() => return None,
        Entry::RunScripts => MenuItem::submenu(Menu::new(RUN_MENU).items(
            state.scripts.iter().map(|script| MenuItem::Action {
                name: script_label(script).into(),
                action: Box::new(RunScript {
                    script: script.clone(),
                }),
                os_action: None,
                checked: false,
                disabled: false,
            }),
        )),
    })
}

/// A command in the menu bar.
fn bar_action(id: CommandId, open_at_login: bool) -> MenuItem {
    MenuItem::Action {
        name: label(id).into(),
        action: action(id),
        os_action: None,
        checked: id == CommandId::OpenAtLogin && open_at_login,
        disabled: false,
    }
}

/// Sets the macOS menu bar, with Open at Login checked when `open_at_login`
/// says. The start calls it once, and again when that setting changes;
/// nothing else rebuilds it (AppKit asks `is_action_available` for each
/// item).
pub(crate) fn set_menu_bar(open_at_login: bool, cx: &mut App) {
    let state = BarState {
        open_at_login,
        ..cx.try_global::<BarState>().cloned().unwrap_or_default()
    };
    cx.set_menus(bar_with(&state));
    cx.set_global(state);
}

/// Sets the menu bar again when the run scripts of the Workspace on screen
/// changed: its Run submenu lists them (phase 9).
pub(crate) fn set_run_scripts(scripts: Vec<String>, cx: &mut App) {
    let Some(before) = cx.try_global::<BarState>() else {
        // No menu bar was set: a test or a snapshot.
        return;
    };
    if before.scripts == scripts {
        return;
    }
    let state = BarState {
        scripts,
        ..before.clone()
    };
    cx.set_menus(bar_with(&state));
    cx.set_global(state);
}

/// `menu` with the Linux title-band menu's five submenus, items disabled
/// where `ctx` says.
pub(crate) fn main_menu(
    menu: PopupMenu,
    ctx: &Ctx,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    BAR.iter().fold(menu, |menu, &(name, place)| {
        let ctx = ctx.clone();
        menu.submenu(name, window, cx, move |menu, window, cx| match place {
            Some(place) => in_app_items(menu, place, &ctx, window, cx),
            None => in_app_items(
                edit_items(menu).separator(),
                MenuPlace::Edit,
                &ctx,
                window,
                cx,
            ),
        })
    })
}

/// A place's commands in an in-app menu: each dispatches its action, so
/// the menu shows its global chord; disabled ones say why nowhere but
/// the palette (phase 15).
fn in_app_items(
    menu: PopupMenu,
    place: MenuPlace,
    ctx: &Ctx,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let item = |id: CommandId, ctx: &Ctx| {
        PopupMenuItem::new(label(id))
            .action(action(id))
            .disabled(!availability(id, ctx).is_live())
    };
    let mut menu = menu;
    for entry in entries(place) {
        menu = match entry {
            Entry::Command(LAUNCH_AGENT) if !ctx.terminals.agents => menu,
            Entry::Command(id) if on_linux(id) => menu.item(item(id, ctx)),
            Entry::RunScripts if ctx.terminals.scripts.is_empty() => menu,
            Entry::RunScripts => {
                let scripts = ctx.terminals.scripts.clone();
                let docked = availability(RUN_GATE, ctx).is_live();
                menu.submenu(RUN_MENU, window, cx, move |menu, _, _| {
                    scripts.iter().fold(menu, |menu, (script, offered)| {
                        menu.item(
                            PopupMenuItem::new(script_label(script))
                                .action(Box::new(RunScript {
                                    script: script.clone(),
                                }))
                                .disabled(!(docked && *offered)),
                        )
                    })
                })
            }
            Entry::Separator => menu.separator(),
            Entry::Submenu(name, ids) => {
                let ctx = ctx.clone();
                menu.submenu(name, window, cx, move |menu, _, _| {
                    ids.iter().fold(menu, |menu, id| menu.item(item(*id, &ctx)))
                })
            }
            Entry::Command(_) | Entry::Services => menu,
        };
    }
    menu
}

/// The command whose availability says a run script can start: a new
/// Shell's, live wherever the dock is.
const RUN_GATE: CommandId = CommandId::Terminal(TerminalCommand::NewTerminal);

/// What a terminal's menu does when an item is picked.
pub(crate) type RunTerminal = std::rc::Rc<dyn Fn(TerminalCommand, &mut Window, &mut App)>;

/// `menu` with a terminal's context menu: Copy, Paste, Attach selection
/// to chat, each through `run`; one that can't run now is disabled.
pub(crate) fn terminal_items(menu: PopupMenu, ctx: &Ctx, run: &RunTerminal) -> PopupMenu {
    let mut menu = menu;
    for entry in entries(MenuPlace::Terminal) {
        menu = match entry {
            Entry::Command(id @ CommandId::Terminal(command)) => {
                let run = std::rc::Rc::clone(run);
                menu.item(
                    PopupMenuItem::new(label(id))
                        .disabled(!availability(id, ctx).is_live())
                        .on_click(move |_, window, cx| run(command, window, cx)),
                )
            }
            Entry::Separator => menu.separator(),
            Entry::Command(_) | Entry::Services | Entry::Submenu(..) | Entry::RunScripts => menu,
        };
    }
    menu
}

/// Edit, in an in-app menu.
fn edit_items(menu: PopupMenu) -> PopupMenu {
    menu.menu(words::UNDO, Box::new(Undo))
        .menu(words::REDO, Box::new(Redo))
        .separator()
        .menu(words::CUT, Box::new(Cut))
        .menu(words::COPY, Box::new(Copy))
        .menu(words::PASTE, Box::new(Paste))
        .menu(words::SELECT_ALL, Box::new(SelectAll))
}

/// What a Workspace's menu does when an item is picked.
pub(crate) type Run = std::rc::Rc<dyn Fn(CommandId, WorkspaceId, &mut Window, &mut App)>;

/// `menu` with `workspace`'s row and card menu: Open, Pin or Unpin,
/// Rename, Copy Branch Name, Move to ▸ the five columns, Archive. Each
/// item runs on `workspace` through `run`; one that can't is disabled.
pub(crate) fn workspace_items(
    menu: PopupMenu,
    ctx: &Ctx,
    workspace: WorkspaceId,
    pinned: bool,
    run: &Run,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let ctx = ctx.for_workspace(workspace);
    let item = |id: CommandId| {
        let run = std::rc::Rc::clone(run);
        let text: SharedString = match id {
            CommandId::PinWorkspace => words::pin(pinned).into(),
            id => label(id).into(),
        };
        PopupMenuItem::new(text)
            .disabled(!availability(id, &ctx).is_live())
            .on_click(move |_, window, cx| run(id, workspace, window, cx))
    };
    let mut menu = menu.scrollable(true);
    for entry in entries(MenuPlace::Workspace) {
        menu = match entry {
            Entry::Command(id) => menu.item(item(id)),
            Entry::Separator => menu.separator(),
            Entry::Submenu(name, ids) => {
                let items: Vec<PopupMenuItem> = ids.into_iter().map(item).collect();
                let items = std::cell::RefCell::new(Some(items));
                menu.submenu(name, window, cx, move |menu, _, _| {
                    items
                        .borrow_mut()
                        .take()
                        .unwrap_or_default()
                        .into_iter()
                        .fold(menu, PopupMenu::item)
                })
            }
            Entry::Services | Entry::RunScripts => menu,
        };
    }
    menu
}

#[cfg(test)]
mod tests {
    use gpui::MenuItem;

    use super::{BAR, Entry, bar, entries};
    use crate::command::review::ReviewPlace;
    use crate::command::{CommandId, Keys, MenuPlace, find};

    #[test]
    fn the_menu_bar_has_the_menus_every_mac_app_has() {
        let names: Vec<String> = bar(false)
            .iter()
            .map(|menu| menu.name.to_string())
            .collect();
        assert_eq!(
            names,
            ["Ensemblr", "File", "Edit", "View", "Window", "Help"]
        );
    }

    #[test]
    fn quit_ends_the_app_menu_and_open_at_login_is_checked_when_on() {
        let app = &entries(MenuPlace::App);
        assert_eq!(app.first(), Some(&Entry::Command(CommandId::About)));
        assert_eq!(app.last(), Some(&Entry::Command(CommandId::StopAllAndQuit)));
        assert!(app.contains(&Entry::Services));
        let checked = |on: bool| {
            bar(on)[0]
                .items
                .iter()
                .any(|item| matches!(item, MenuItem::Action { checked: true, .. }))
        };
        assert!(checked(true));
        assert!(!checked(false));
    }

    #[test]
    fn no_menu_starts_or_ends_with_a_separator() {
        let places = [
            MenuPlace::App,
            MenuPlace::File,
            MenuPlace::Edit,
            MenuPlace::View,
            MenuPlace::Window,
            MenuPlace::Help,
            MenuPlace::Workspace,
            MenuPlace::Archived,
            MenuPlace::Tray,
            MenuPlace::Terminal,
            MenuPlace::Review(ReviewPlace::FileRow),
            MenuPlace::Review(ReviewPlace::ChangeRow),
            MenuPlace::Review(ReviewPlace::Thread),
        ];
        for place in places {
            let entries = entries(place);
            assert!(!entries.is_empty(), "{place:?} is empty");
            assert_ne!(entries.first(), Some(&Entry::Separator), "{place:?}");
            assert_ne!(entries.last(), Some(&Entry::Separator), "{place:?}");
            assert!(
                !entries
                    .windows(2)
                    .any(|pair| pair == [Entry::Separator, Entry::Separator]),
                "{place:?}"
            );
        }
        for menu in bar(false) {
            let separators: Vec<bool> = menu
                .items
                .iter()
                .map(|item| matches!(item, MenuItem::Separator))
                .collect();
            assert_eq!(separators.first(), Some(&false), "{}", menu.name);
            assert_eq!(separators.last(), Some(&false), "{}", menu.name);
        }
        assert_eq!(BAR.len(), bar(false).len());
    }

    #[test]
    fn context_chords_are_not_shown_as_accelerators() {
        for (_, place) in BAR {
            let Some(place) = place else { continue };
            for entry in entries(place) {
                if let Entry::Command(id) = entry {
                    let keys = find(id).map(|command| command.keys);
                    assert!(
                        !matches!(keys, Some(Keys::Context(..))),
                        "{id:?} has a context chord the menu bar would show and claim"
                    );
                }
            }
        }
    }

    #[test]
    fn file_holds_the_pull_request_and_changes_submenus_before_close_window() {
        let file = entries(MenuPlace::File);
        let submenus: Vec<(&str, usize)> = file
            .iter()
            .filter_map(|entry| match entry {
                Entry::Submenu(name, ids) => Some((*name, ids.len())),
                _ => None,
            })
            .collect();
        assert_eq!(submenus, [("Pull Request", 11), ("Changes", 5)]);
        assert_eq!(file.last(), Some(&Entry::Command(CommandId::CloseWindow)));
        assert!(
            bar(false)[1]
                .items
                .iter()
                .any(|item| matches!(item, MenuItem::Submenu(_)))
        );
    }

    #[test]
    fn view_runs_each_script_with_no_key_and_launches_no_agent_while_they_are_off() {
        let state = super::BarState {
            open_at_login: false,
            scripts: vec!["dev-server".to_owned(), "storybook".to_owned()],
        };
        let view = &super::bar_with(&state)[3];
        let run = view.items.iter().find_map(|item| match item {
            MenuItem::Submenu(menu) if menu.name == "Run" => Some(menu),
            _ => None,
        });
        let names: Vec<String> = run
            .map(|menu| {
                menu.items
                    .iter()
                    .filter_map(|item| match item {
                        MenuItem::Action { name, .. } => Some(name.to_string()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(names, ["Dev server", "Storybook"]);
        let launches = view.items.iter().any(|item| {
            matches!(item, MenuItem::Action { name, .. } if name.as_ref() == "Launch Terminal Agent…")
        });
        assert!(!launches);
        // With no scripts, no empty submenu.
        let none = &bar(false)[3];
        assert!(
            !none
                .items
                .iter()
                .any(|item| matches!(item, MenuItem::Submenu(_)))
        );
    }

    #[test]
    fn a_terminals_menu_copies_and_pastes_before_attaching() {
        use crate::command::terminals::TerminalCommand;
        assert_eq!(
            entries(MenuPlace::Terminal),
            [
                Entry::Command(CommandId::Terminal(TerminalCommand::TerminalCopy)),
                Entry::Command(CommandId::Terminal(TerminalCommand::TerminalPaste)),
                Entry::Separator,
                Entry::Command(CommandId::Terminal(TerminalCommand::AttachSelectionToChat)),
            ]
        );
    }

    #[test]
    fn the_workspace_menu_moves_to_every_column() {
        let workspace = entries(MenuPlace::Workspace);
        let columns = workspace.iter().find_map(|entry| match entry {
            Entry::Submenu(_, ids) => Some(ids.len()),
            _ => None,
        });
        assert_eq!(columns, Some(5));
        assert_eq!(
            workspace.last(),
            Some(&Entry::Command(CommandId::ArchiveWorkspace))
        );
    }
}
