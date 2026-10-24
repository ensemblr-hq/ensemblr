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

use ensemblr_core::WorkspaceId;
use gpui::{App, Context, Menu, MenuItem, OsAction, SharedString, SystemMenuType, Window};
use gpui_component::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_component::menu::{PopupMenu, PopupMenuItem};

use super::{CommandId, Ctx, MenuPlace, action, all, availability, review};
use crate::strings::commands::{self as words, label};

/// One line of a menu, as the table lays it out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Entry {
    /// A command.
    Command(CommandId),
    /// A line between two groups.
    Separator,
    /// The Services submenu (macOS).
    Services,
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
    }
    entries
}

/// The menu bar, with Open at Login checked when `open_at_login` says.
pub(crate) fn bar(open_at_login: bool) -> Vec<Menu> {
    BAR.iter()
        .map(|(name, place)| {
            let items = place.map_or_else(edit, |place| {
                entries(place)
                    .into_iter()
                    .map(|entry| bar_item(&entry, open_at_login))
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
        items.extend(table.iter().map(|entry| bar_item(entry, false)));
    }
    items
}

/// One line of the menu bar.
fn bar_item(entry: &Entry, open_at_login: bool) -> MenuItem {
    match entry {
        Entry::Command(id) => bar_action(*id, open_at_login),
        Entry::Separator => MenuItem::separator(),
        Entry::Services => MenuItem::os_submenu(words::MENU_SERVICES, SystemMenuType::Services),
        Entry::Submenu(name, ids) => MenuItem::submenu(
            Menu::new(*name).items(ids.iter().map(|id| bar_action(*id, open_at_login))),
        ),
    }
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
    cx.set_menus(bar(open_at_login));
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
            Entry::Command(id) if on_linux(id) => menu.item(item(id, ctx)),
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
            Entry::Services => menu,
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
