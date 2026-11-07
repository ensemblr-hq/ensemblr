//! The menus, from the table (phase 7, Builder B): the macOS menu bar
//! (ADR 0063's shape: the app menu, then File, Edit, View, Window and
//! Help), the Linux title-band menu with the same five, and the Workspace
//! row and card menu. No menu starts or ends with a separator.
//!
//! [`entries`] lays a place out from [`super::all`] once, and every menu is
//! built from it. Only a command with a global chord, or none, sits in the
//! menu bar: AppKit claims an item's key before the view sees it, so a
//! context chord there would win everywhere (Ensemblr 0.2 ADR 0046). A
//! Workspace menu's items act on their own Workspace through `on_click`;
//! each names its command's action only to show its chord. Every popup
//! menu here is built from `ensemblr_ui::menu`'s rows.
//!
//! View holds a Run submenu with one item a run script of the Workspace on
//! screen (phase 9): the in-app menu builds it as it opens, and the menu
//! bar is set again when the scripts change ([`set_run_scripts`]), with no
//! accelerators (guide 13). Launch Terminal Agent is absent, not disabled,
//! while Terminal agents are off (Ensemblr 0.2's harnesses document).
//!
//! Phase 15 (Builder B) groups Settings' panes into View ▸ Settings ▸ and
//! the themes into View ▸ Appearance ▸, the theme in use checked. The
//! checks live in the menu bar's one global with the run scripts: Open at
//! Login's start sets them through [`set_menu_bar`], the appearance
//! through [`set_theme_check`], and each rebuilds the menu bar.

use ensemblr_core::WorkspaceId;
use ensemblr_core::terminal::script_label;
use ensemblr_ui::menu::{Menu as Rows, Row};
use gpui::{App, Context, Global, Menu, MenuItem, OsAction, SharedString, SystemMenuType, Window};
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_component::menu::PopupMenu;
use gpui_component::{Icon, IconName};

use super::integrations::IntegrationsCommand;
use super::settings::{SettingsCommand, ThemeChoice};
use super::sync::SyncCommand;
use super::terminals::{RunScript, TerminalCommand};
use super::{CommandId, Ctx, MenuPlace, action, all, availability, review};
use crate::strings::commands::{self as words, label};
use crate::strings::settings as settings_words;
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
pub(crate) const fn on_linux(id: CommandId) -> bool {
    !matches!(
        id,
        CommandId::HideApp | CommandId::HideOthers | CommandId::ShowAll
    )
}

/// Whether `id` belongs in this platform's menus, and so in its palette.
pub(crate) const fn on_this_platform(id: CommandId) -> bool {
    cfg!(target_os = "macos") || on_linux(id)
}

/// The submenu `id` sits in, if any.
const fn submenu(place: MenuPlace, id: CommandId) -> Option<&'static str> {
    if matches!(place, MenuPlace::Workspace) {
        match id {
            CommandId::CopyBranchName | CommandId::Settings(SettingsCommand::CopyWorkspacePath) => {
                return Some(words::COPY_SUBMENU);
            }
            CommandId::Settings(SettingsCommand::OpenRepoSettings)
            | CommandId::Integrations(IntegrationsCommand::ShowRepoSecrets) => {
                return Some(words::REPOSITORY_SUBMENU);
            }
            CommandId::Sync(
                SyncCommand::MoveHere
                | SyncCommand::StopAndMoveHere
                | SyncCommand::KeepItThere
                | SyncCommand::InviteCollaborator,
            ) => return Some(words::SYNC_SUBMENU),
            _ => {}
        }
    }
    match id {
        CommandId::MoveToColumn(_) => Some(words::MOVE_TO),
        CommandId::Review(command) => review::submenu(command),
        CommandId::Settings(SettingsCommand::OpenSettingsPane(_)) => {
            Some(settings_words::SETTINGS_SUBMENU)
        }
        CommandId::Settings(SettingsCommand::SetTheme(_)) => {
            Some(settings_words::APPEARANCE_SUBMENU)
        }
        _ => None,
    }
}

/// What the menus show checked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Checks {
    /// Opening at login is on.
    pub(crate) open_at_login: bool,
    /// The theme `app.appearance.theme` names, once known.
    pub(crate) theme: Option<ThemeChoice>,
}

impl Checks {
    /// Whether `id`'s item is checked.
    fn of(self, id: CommandId) -> bool {
        match id {
            CommandId::OpenAtLogin => self.open_at_login,
            CommandId::Settings(SettingsCommand::SetTheme(theme)) => self.theme == Some(theme),
            _ => false,
        }
    }

    /// The checks the app has set, or none.
    fn now(cx: &App) -> Self {
        cx.try_global::<BarState>()
            .map(|state| state.checks)
            .unwrap_or_default()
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
        match submenu(place, command.id) {
            // Into the group's submenu of that name, wherever it began:
            // the commands of one submenu can come from several tables.
            Some(name) => match entries
                .iter_mut()
                .rev()
                .take_while(|entry| **entry != Entry::Separator)
                .find_map(|entry| match entry {
                    Entry::Submenu(open, ids) if *open == name => Some(ids),
                    _ => None,
                }) {
                Some(ids) => ids.push(command.id),
                None => entries.push(Entry::Submenu(name, vec![command.id])),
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
    /// What its items show checked (phase 15).
    checks: Checks,
    /// The run scripts of the Workspace on screen, by name.
    scripts: Vec<String>,
    /// Terminal agents are on (`app.experimental.tuiHarnesses`).
    agents: bool,
}

impl Global for BarState {}

/// The menu bar, with Open at Login checked when `open_at_login` says.
#[cfg(test)]
pub(crate) fn bar(open_at_login: bool) -> Vec<Menu> {
    bar_with(&BarState {
        checks: Checks {
            open_at_login,
            theme: None,
        },
        ..BarState::default()
    })
}

/// The menu bar `state` makes. Launch Terminal Agent is absent from it
/// while Terminal agents are off.
fn bar_with(state: &BarState) -> Vec<Menu> {
    BAR.iter()
        .map(|(name, place)| {
            let items = place.map_or_else(edit, |place| {
                entries(place)
                    .into_iter()
                    .filter(|entry| state.agents || *entry != Entry::Command(LAUNCH_AGENT))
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
    let checks = state.checks;
    Some(match entry {
        Entry::Command(id) => bar_action(*id, checks),
        Entry::Separator => MenuItem::separator(),
        Entry::Services => MenuItem::os_submenu(words::MENU_SERVICES, SystemMenuType::Services),
        Entry::Submenu(name, ids) => {
            MenuItem::submenu(Menu::new(*name).items(ids.iter().map(|id| bar_action(*id, checks))))
        }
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
fn bar_action(id: CommandId, checks: Checks) -> MenuItem {
    MenuItem::Action {
        name: label(id).into(),
        action: action(id),
        os_action: None,
        checked: checks.of(id),
        disabled: false,
    }
}

/// Sets the macOS menu bar, with Open at Login checked when `open_at_login`
/// says. The start calls it once, and again when that setting changes;
/// nothing else rebuilds it but [`set_run_scripts`], [`set_theme_check`]
/// and [`set_terminal_agents`] (AppKit asks `is_action_available` for each
/// item).
pub(crate) fn set_menu_bar(open_at_login: bool, cx: &mut App) {
    let before = cx.try_global::<BarState>().cloned().unwrap_or_default();
    let state = BarState {
        checks: Checks {
            open_at_login,
            ..before.checks
        },
        ..before
    };
    cx.set_menus(bar_with(&state));
    cx.set_global(state);
}

/// Checks `theme` in View ▸ Appearance ▸, in the menu bar and the Linux
/// menu: the appearance (Builder C) calls it when `app.appearance.theme`
/// changes.
pub(crate) fn set_theme_check(theme: ThemeChoice, cx: &mut App) {
    reset_bar(cx, |state| state.checks.theme = Some(theme));
}

/// Sets the menu bar again when the run scripts of the Workspace on screen
/// changed: its Run submenu lists them (phase 9).
pub(crate) fn set_run_scripts(scripts: Vec<String>, cx: &mut App) {
    reset_bar(cx, |state| state.scripts = scripts);
}

/// Sets the menu bar again when Terminal agents were turned on or off:
/// Launch Terminal Agent is in it only while they are on.
pub(crate) fn set_terminal_agents(agents: bool, cx: &mut App) {
    reset_bar(cx, |state| state.agents = agents);
}

/// Sets the menu bar again with `change` made to what it was last set
/// with, if that changes anything.
fn reset_bar(cx: &mut App, change: impl FnOnce(&mut BarState)) {
    let Some(before) = cx.try_global::<BarState>() else {
        // No menu bar was set: a test or a snapshot.
        return;
    };
    let mut state = before.clone();
    change(&mut state);
    if state != *before {
        cx.set_menus(bar_with(&state));
        cx.set_global(state);
    }
}

/// `menu` with the Linux title-band menu's five submenus, items disabled
/// where `ctx` says.
pub(crate) fn main_menu(
    menu: PopupMenu,
    ctx: &Ctx,
    window: &mut Window,
    cx: &mut Context<'_, PopupMenu>,
) -> PopupMenu {
    let rows = BAR.iter().fold(Rows::new(), |rows, &(name, place)| {
        let inner = match place {
            Some(place) => in_app_rows(Rows::new(), place, ctx, window, cx),
            None => in_app_rows(
                edit_rows(Rows::new()).separator(),
                MenuPlace::Edit,
                ctx,
                window,
                cx,
            ),
        };
        rows.submenu(name, None, window, cx, |_| inner)
    });
    rows.build(menu, window, cx)
}

/// A place's commands in an in-app menu: each dispatches its action, so
/// the menu shows its global chord; disabled ones say why nowhere but
/// the palette (phase 15).
fn in_app_rows(rows: Rows, place: MenuPlace, ctx: &Ctx, window: &mut Window, cx: &mut App) -> Rows {
    let checks = Checks::now(cx);
    let row = move |id: CommandId, ctx: &Ctx| {
        Row::new(label(id))
            .shortcut(action(id))
            .checked(checks.of(id))
            .disabled(!availability(id, ctx).is_live())
    };
    let mut rows = rows;
    for entry in entries(place) {
        rows = match entry {
            Entry::Command(LAUNCH_AGENT) if !ctx.terminals.agents => rows,
            Entry::Command(id) if on_linux(id) => rows.row(row(id, ctx)),
            Entry::RunScripts if ctx.terminals.scripts.is_empty() => rows,
            Entry::RunScripts => {
                let docked = availability(RUN_GATE, ctx).is_live();
                let scripts = &ctx.terminals.scripts;
                rows.submenu(RUN_MENU, None, window, cx, |rows| {
                    rows.rows(scripts.iter().map(|(script, offered)| {
                        Row::new(script_label(script))
                            .shortcut(Box::new(RunScript {
                                script: script.clone(),
                            }))
                            .disabled(!(docked && *offered))
                    }))
                })
            }
            Entry::Separator => rows.separator(),
            Entry::Submenu(name, ids) => rows.submenu(name, None, window, cx, |rows| {
                rows.rows(ids.iter().map(|id| row(*id, ctx)))
            }),
            Entry::Command(_) | Entry::Services => rows,
        };
    }
    rows
}

/// The command whose availability says a run script can start: a new
/// Shell's, live wherever the dock is.
const RUN_GATE: CommandId = CommandId::Terminal(TerminalCommand::NewTerminal);

/// What a terminal's menu does when an item is picked.
pub(crate) type RunTerminal = std::rc::Rc<dyn Fn(TerminalCommand, &mut Window, &mut App)>;

/// `menu` with a terminal's context menu: Copy, Paste, Attach selection
/// to chat, each through `run` and showing its chord; one that can't run
/// now is disabled.
pub(crate) fn terminal_items(
    menu: PopupMenu,
    ctx: &Ctx,
    run: &RunTerminal,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let mut rows = Rows::new();
    for entry in entries(MenuPlace::Terminal) {
        rows = match entry {
            Entry::Command(id @ CommandId::Terminal(command)) => {
                let run = std::rc::Rc::clone(run);
                rows.row(
                    Row::new(label(id))
                        .icon_opt(terminal_icon(command))
                        .shortcut(action(id))
                        .disabled(!availability(id, ctx).is_live())
                        .on_click(move |_, window, cx| run(command, window, cx)),
                )
            }
            Entry::Separator => rows.separator(),
            Entry::Command(_) | Entry::Services | Entry::Submenu(..) | Entry::RunScripts => rows,
        };
    }
    rows.build(menu, window, cx)
}

/// The icon a terminal menu's item shows.
fn terminal_icon(command: TerminalCommand) -> Option<Icon> {
    match command {
        TerminalCommand::TerminalCopy => Some(IconName::Copy.into()),
        _ => None,
    }
}

/// Edit, in an in-app menu.
fn edit_rows(rows: Rows) -> Rows {
    rows.row(Row::new(words::UNDO).shortcut(Box::new(Undo)))
        .row(Row::new(words::REDO).shortcut(Box::new(Redo)))
        .separator()
        .row(Row::new(words::CUT).shortcut(Box::new(Cut)))
        .row(Row::new(words::COPY).shortcut(Box::new(Copy)))
        .row(Row::new(words::PASTE).shortcut(Box::new(Paste)))
        .row(Row::new(words::SELECT_ALL).shortcut(Box::new(SelectAll)))
}

/// What a Workspace's menu does when an item is picked.
pub(crate) type Run = std::rc::Rc<dyn Fn(CommandId, WorkspaceId, &mut Window, &mut App)>;

/// Whether a Workspace-menu command can act on a row whose detail is not
/// the one the Main window follows.
const fn runs_on_workspace_row(id: CommandId) -> bool {
    !matches!(
        id,
        CommandId::Integrations(IntegrationsCommand::OpenLinkedIssue)
    )
}

/// The icon a Workspace menu's item `id` shows, `pinned` saying which way
/// Pin goes; none for the Sync lease's moves, which read as words.
fn workspace_icon(id: CommandId, pinned: bool) -> Option<Icon> {
    let path = |path: &'static str| Some(Icon::default().path(path));
    match id {
        CommandId::OpenWorkspace => path("icons/app-window.svg"),
        CommandId::Settings(SettingsCommand::OpenInPrimary) => path("icons/code.svg"),
        CommandId::Settings(SettingsCommand::OpenInMenu) => Some(IconName::ExternalLink.into()),
        CommandId::PinWorkspace if pinned => path("icons/pin-off.svg"),
        CommandId::PinWorkspace => path("icons/pin.svg"),
        CommandId::RenameWorkspace => path("icons/pencil.svg"),
        CommandId::CopyBranchName => path("icons/git-branch.svg"),
        CommandId::Settings(SettingsCommand::CopyWorkspacePath) => Some(IconName::Folder.into()),
        CommandId::Settings(SettingsCommand::OpenRepoSettings) => Some(IconName::Settings.into()),
        CommandId::Integrations(IntegrationsCommand::ShowRepoSecrets) => path("icons/key.svg"),
        CommandId::Sync(SyncCommand::InviteCollaborator) => path("icons/user-plus.svg"),
        CommandId::ArchiveWorkspace => path("icons/archive.svg"),
        _ => None,
    }
}

/// The icon a Workspace menu's submenu `name` shows.
fn submenu_icon(name: &str) -> Option<Icon> {
    let path = |path: &'static str| Some(Icon::default().path(path));
    match name {
        words::COPY_SUBMENU => Some(IconName::Copy.into()),
        words::MOVE_TO => path("icons/square-kanban.svg"),
        words::REPOSITORY_SUBMENU => Some(IconName::Settings2.into()),
        words::SYNC_SUBMENU => path("icons/arrow-right-left.svg"),
        _ => None,
    }
}

/// `menu` with `workspace`'s row and card menu: Open and the two Open in
/// items; Pin or Unpin, Rename and Copy ▸; Move to ▸ the five columns,
/// Repository ▸ and Sync ▸; Archive. Each item runs on `workspace`
/// through `run` and shows its command's chord; one that can't is
/// disabled, and a submenu none of whose items can is left out, so a
/// Machine without Sync shows no Sync ▸.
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
    let row = |id: CommandId, inside: bool| {
        let run = std::rc::Rc::clone(run);
        let text: SharedString = match id {
            CommandId::PinWorkspace => words::pin(pinned).into(),
            id => inside
                .then(|| words::in_workspace_submenu(id))
                .flatten()
                .unwrap_or_else(|| label(id))
                .into(),
        };
        Row::new(text)
            .icon_opt(workspace_icon(id, pinned))
            .shortcut(action(id))
            .disabled(!availability(id, &ctx).is_live())
            .on_click(move |_, window, cx| run(id, workspace, window, cx))
    };
    let mut rows = Rows::new();
    for entry in entries(MenuPlace::Workspace) {
        rows = match entry {
            Entry::Command(id) if runs_on_workspace_row(id) => rows.row(row(id, false)),
            Entry::Command(_) | Entry::Services | Entry::RunScripts => rows,
            Entry::Separator => rows.separator(),
            Entry::Submenu(_, ids) if !ids.iter().any(|id| availability(*id, &ctx).is_live()) => {
                rows
            }
            Entry::Submenu(name, ids) => {
                rows.submenu(name, submenu_icon(name), window, cx, |rows| {
                    rows.rows(ids.into_iter().map(|id| row(id, true)))
                })
            }
        };
    }
    rows.build(menu, window, cx)
}

#[cfg(test)]
mod tests {
    use gpui::MenuItem;

    use super::{BAR, Entry, bar, entries, runs_on_workspace_row};
    use crate::command::integrations::IntegrationsCommand;
    use crate::command::review::ReviewPlace;
    use crate::command::{CommandId, Keys, MenuPlace, find};
    use crate::strings::commands as words;
    use crate::strings::tray::APP_NAME;

    #[test]
    fn the_menu_bar_has_the_menus_every_mac_app_has() {
        let names: Vec<String> = bar(false)
            .iter()
            .map(|menu| menu.name.to_string())
            .collect();
        assert_eq!(names, [APP_NAME, "File", "Edit", "View", "Window", "Help"]);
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
    fn linked_issue_acts_only_on_the_workspace_shown_in_the_window() {
        assert!(!runs_on_workspace_row(CommandId::Integrations(
            IntegrationsCommand::OpenLinkedIssue,
        )));
        assert!(runs_on_workspace_row(CommandId::OpenWorkspace));
    }

    #[test]
    fn every_context_chord_including_edits_and_submenus_uses_no_menu_accelerator() {
        let ids = BAR
            .into_iter()
            .flat_map(|(_, place)| entries(place.unwrap_or(MenuPlace::Edit)))
            .flat_map(|entry| match entry {
                Entry::Command(id) => vec![id],
                Entry::Submenu(_, ids) => ids,
                Entry::Separator | Entry::Services | Entry::RunScripts => Vec::new(),
            });
        for id in ids {
            if matches!(
                find(id).map(|command| command.keys),
                Some(Keys::Context(..))
            ) {
                let command = find(id).expect("a menu command is in the table");
                let binding =
                    super::super::keys::binding(command).expect("a context command has a binding");
                assert!(
                    !binding
                        .action()
                        .partial_eq(super::super::action(id).as_ref()),
                    "{id:?}'s menu action still owns its context chord"
                );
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
            checks: super::Checks::default(),
            scripts: vec!["dev-server".to_owned(), "storybook".to_owned()],
            agents: false,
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
        let launches = |view: &gpui::Menu| {
            view.items.iter().any(|item| {
                matches!(item, MenuItem::Action { name, .. } if name.as_ref() == "Launch Terminal Agent…")
            })
        };
        assert!(!launches(view));
        let on = super::BarState {
            agents: true,
            ..state
        };
        assert!(launches(&super::bar_with(&on)[3]), "on, it is there");
        // With no scripts, no empty Run submenu.
        let none = &bar(false)[3];
        assert!(
            !none
                .items
                .iter()
                .any(|item| matches!(item, MenuItem::Submenu(menu) if menu.name == "Run"))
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
    fn view_groups_the_panes_and_themes_and_checks_the_theme_in_use() {
        use crate::command::settings::{SettingsCommand, ThemeChoice};

        let view = entries(MenuPlace::View);
        let submenus: Vec<(&str, usize)> = view
            .iter()
            .filter_map(|entry| match entry {
                Entry::Submenu(name, ids) => Some((*name, ids.len())),
                _ => None,
            })
            .collect();
        assert_eq!(submenus, [("Settings", 10), ("Appearance", 3)]);
        let dark = super::Checks {
            open_at_login: false,
            theme: Some(ThemeChoice::Dark),
        };
        let state = super::BarState {
            checks: dark,
            ..super::BarState::default()
        };
        let checked: Vec<String> = super::bar_with(&state)[3]
            .items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Submenu(menu) => Some(menu),
                _ => None,
            })
            .flat_map(|menu| menu.items.iter())
            .filter_map(|item| match item {
                MenuItem::Action {
                    name,
                    checked: true,
                    ..
                } => Some(name.to_string()),
                _ => None,
            })
            .collect();
        assert_eq!(checked, ["Dark"]);
        assert!(dark.of(CommandId::Settings(SettingsCommand::SetTheme(
            ThemeChoice::Dark
        ))));
    }

    #[test]
    fn every_command_has_a_menu_item_and_a_palette_entry() {
        use crate::command::all;
        use crate::model::palette;

        let palette: Vec<CommandId> = palette::commands().collect();
        for command in all().filter(|command| !command.is_binding()) {
            let id = command.id;
            assert!(!command.places.is_empty(), "{id:?} has no menu place");
            for (place, _) in command.places {
                let listed = entries(*place).iter().any(|entry| match entry {
                    Entry::Command(listed) => *listed == id,
                    Entry::Submenu(_, ids) => ids.contains(&id),
                    Entry::Separator | Entry::Services | Entry::RunScripts => false,
                });
                assert!(listed, "{id:?} isn't in {place:?}'s menu");
            }
            let platform = super::on_this_platform(id);
            assert_eq!(palette.contains(&id), platform, "{id:?} in the palette");
        }
    }

    /// GPUI offers exactly what `availability` calls live with Settings and
    /// the wizard covering the window, as phase 7's
    /// `live_means_a_handler_is_registered` holds for the other views: so
    /// every menu item AppKit enables has a handler.
    #[gpui::test]
    fn every_menu_item_has_a_handler(cx: &mut gpui::TestAppContext) {
        use gpui::AppContext as _;

        use crate::command::{Ctx, action, all, availability};
        use crate::model::View;
        use crate::model::settings::Route;
        use crate::state::layout::Layout;
        use crate::ui::main_window::MainWindow;
        use crate::ui::snapshots::fixtures;

        cx.update(ensemblr_ui::theme::init);
        let chrome = ensemblr_ui::title_bar::Chrome::Linux {
            controls: gpui::WindowControls::default(),
            decorated: false,
        };
        cx.update(|cx| {
            cx.on_action(|_: &crate::command::ShowMainWindow, _| {});
            cx.on_action(|_: &crate::command::OpenAtLogin, _| {});
            cx.on_action(|_: &crate::command::About, _| {});
            cx.on_action(|_: &crate::command::HideApp, _| {});
            cx.on_action(|_: &crate::command::HideOthers, _| {});
            cx.on_action(|_: &crate::command::ShowAll, _| {});
            cx.on_action(|_: &crate::command::Quit, _| {});
            cx.on_action(|_: &crate::command::StopAllAndQuit, _| {});
        });
        let app = cx.new(|_| fixtures::crowded());
        let layout = cx.new(|_| Layout::in_memory());
        cx.update(|cx| crate::command::handlers::app_actions(&app, cx));
        let (_, window) = cx.add_window_view(|window, cx| {
            MainWindow::new(app.clone(), layout.clone(), chrome, window, cx)
        });
        window.update(|window, _| window.activate_window());
        for view in [View::Settings(Route::default()), View::Onboarding] {
            app.update(window, |app, cx| app.show(view, cx));
            window.run_until_parked();
            let ctx =
                window.update(|_, cx| Ctx::of(app.read(cx), layout.read(cx).saved(), true, cx));
            for command in all() {
                let offered = window
                    .cx
                    .update(|cx| cx.is_action_available(action(command.id).as_ref()));
                assert_eq!(
                    offered,
                    availability(command.id, &ctx).is_live(),
                    "{:?} on {view:?}",
                    command.id
                );
            }
        }
    }

    #[test]
    fn the_workspace_menu_moves_to_every_column() {
        let workspace = entries(MenuPlace::Workspace);
        let columns = workspace.iter().find_map(|entry| match entry {
            Entry::Submenu(name, ids) if *name == words::MOVE_TO => Some(ids.len()),
            _ => None,
        });
        assert_eq!(columns, Some(5));
        assert_eq!(
            workspace.last(),
            Some(&Entry::Command(CommandId::ArchiveWorkspace))
        );
    }

    #[test]
    fn the_workspace_menu_keeps_its_less_used_items_in_four_submenus() {
        use crate::command::integrations::IntegrationsCommand;
        use crate::command::settings::SettingsCommand;
        use crate::command::sync::SyncCommand;

        let workspace = entries(MenuPlace::Workspace);
        let submenu = |wanted: &str| {
            workspace.iter().find_map(|entry| match entry {
                Entry::Submenu(name, ids) if *name == wanted => Some(ids.clone()),
                _ => None,
            })
        };
        assert_eq!(
            submenu(words::COPY_SUBMENU),
            Some(vec![
                CommandId::CopyBranchName,
                CommandId::Settings(SettingsCommand::CopyWorkspacePath),
            ])
        );
        // From two tables, one submenu.
        assert_eq!(
            submenu(words::REPOSITORY_SUBMENU),
            Some(vec![
                CommandId::Settings(SettingsCommand::OpenRepoSettings),
                CommandId::Integrations(IntegrationsCommand::ShowRepoSecrets),
            ])
        );
        assert_eq!(submenu(words::SYNC_SUBMENU).map(|ids| ids.len()), Some(4));
        assert!(!workspace.contains(&Entry::Command(CommandId::Sync(SyncCommand::MoveHere))));
        // Each name once: no submenu split in two.
        let mut names: Vec<&str> = workspace
            .iter()
            .filter_map(|entry| match entry {
                Entry::Submenu(name, _) => Some(*name),
                _ => None,
            })
            .collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
        // The File menu keeps the lease's moves as items of their own.
        assert!(
            entries(MenuPlace::File)
                .contains(&Entry::Command(CommandId::Sync(SyncCommand::MoveHere)))
        );
    }
}
