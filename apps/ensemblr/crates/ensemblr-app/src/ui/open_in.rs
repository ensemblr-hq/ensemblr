//! Open in (phase 15 §1.12, Builder B): the split button with the primary
//! target's own icon, its name in the tooltip, and its menu of every target
//! with keys 1 to 9 and Copy path.
//!
//! The button sits in the title band while a Workspace shows. ⌘O opens the
//! primary; the chevron, a row's Open in… and the palette open the menu,
//! which `state::open_in` holds so the button draws it whoever opened it.

use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;

use ensemblr_client::settings::OpenTarget;
use ensemblr_core::desktop_entry::TargetKind;
use ensemblr_core::{RepoPath, WorkspaceId};
use ensemblr_lang::Msg;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::probe::Probe as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ClipboardItem, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, Styled as _, Window, anchored, deferred, div, img, px,
};
use gpui_component::button::Button;
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::notification::Notification;
use gpui_component::{ActiveTheme as _, Icon, IconName, WindowExt as _, h_flex};

use crate::command::settings::OpenInTarget;
use crate::model::open_in::{Entry, entries};
use crate::model::open_remote::{Mode, Remote};
use crate::state::app::AppState;
use crate::state::open_in::OpenIn;
use crate::state::prefs::Prefs;
use crate::strings::{failures, open_in as words};

/// The key context the menu's number keys are bound in.
pub(crate) const MENU_CONTEXT: &str = "OpenInMenu";

/// A target's icon's side.
const ICON: f32 = 16.;

/// The menu's width.
const MENU_WIDTH: f32 = 260.;

/// gpui-base's popup priority: above a dialog's layer, as its own menus.
pub(crate) const POPUP: usize = 100;

/// Binds 1 to 9 to the menu's targets, in its own key context only.
pub(crate) fn bind_keys(cx: &mut App) {
    let keys = (0..9_u8)
        .filter_map(|index| {
            ensemblr_ui::keys::binding(
                &format!("{}", index + 1),
                OpenInTarget { index },
                Some(MENU_CONTEXT),
                cx,
            )
        })
        .collect::<Vec<_>>();
    cx.bind_keys(keys);
}

/// A target's icon: its own picture, else a glyph for its kind.
fn target_icon(target: &OpenTarget, cx: &App) -> AnyElement {
    match &target.icon {
        Some(path) => img(path.clone())
            .size(px(ICON))
            .flex_none()
            .into_any_element(),
        None => Icon::new(match target.kind {
            TargetKind::Editor => IconName::FileText,
            TargetKind::Terminal => IconName::SquareTerminal,
            TargetKind::FileManager => IconName::FolderOpen,
        })
        .size(px(ICON))
        .text_color(cx.theme().muted_foreground)
        .into_any_element(),
    }
}

/// The split button for `workspace`: the primary's icon, which opens it,
/// and the chevron, which opens the menu.
pub(crate) fn button(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    cx: &App,
) -> Option<AnyElement> {
    let open_in = Prefs::get(cx)?.open_in.clone();
    let state = open_in.read(cx);
    // A Workspace on another Environment: only the editors that can use its
    // SSH details, and no button at all without them.
    let (targets, mode) = state.targets_for(workspace, cx);
    if mode == Mode::Hidden {
        return None;
    }
    let primary = crate::model::open_in::primary(&targets, state.primary_id()).cloned();
    // The icon says which app; its name is in the tooltip.
    let tooltip: SharedString = primary.as_ref().map_or(words::OPEN_IN.into(), |target| {
        words::open_in(&target.name).into()
    });
    let icon = primary.as_ref().map_or_else(
        || {
            Icon::new(IconName::ExternalLink)
                .size(px(ICON))
                .text_color(cx.theme().muted_foreground)
                .into_any_element()
        },
        |target| target_icon(target, cx),
    );
    // The pull request's band's corners, so the two sit together.
    let corner = crate::ui::review::pr_band::corner(cx);
    let main = ensemblr_ui::chrome::raised(Button::new("open-in-primary"), cx)
        .rounded(corner)
        .child(icon)
        .tip(tooltip)
        .probe("open-in-primary")
        .on_click({
            let (app, open_in) = (app.clone(), open_in.clone());
            move |_, window, cx| {
                // With nothing found, the menu says so and offers to look
                // again, where a launch could only fail.
                if open_in.read(cx).primary().is_some() {
                    launch(&open_in, workspace, None, None, window, cx);
                } else {
                    show_menu(&app, &open_in, workspace, window, cx);
                }
            }
        });
    let chevron = ensemblr_ui::chrome::raised(Button::new("open-in-more"), cx)
        .rounded(corner)
        .icon(IconName::ChevronDown)
        .tip(words::MORE)
        .probe("open-in-more")
        // The open menu closes itself on this press, before the click
        // lands: note that it was open, so the click closes it rather than
        // reopening.
        .capture_any_mouse_down({
            let open_in = open_in.clone();
            move |_, _, cx| open_in.update(cx, |open_in, _| open_in.note_press())
        })
        .on_click({
            let (app, open_in) = (app.clone(), open_in.clone());
            move |_, window, cx| {
                if open_in.update(cx, |open_in, _| open_in.take_open_at_press()) {
                    open_in.update(cx, OpenIn::close_menu);
                } else {
                    show_menu(&app, &open_in, workspace, window, cx);
                }
            }
        });
    Some(
        div()
            .flex_none()
            // As tall as the pull request's band beside it.
            .child(ensemblr_ui::split_button::split_button(
                main,
                chevron,
                crate::ui::review::pr_band::BAND,
            ))
            .into_any_element(),
    )
}

/// The open menu, drawn over everything where it was opened, or `None`. The
/// Main window draws it, so every view and every way of opening it shows it.
pub(crate) fn menu(cx: &App) -> Option<AnyElement> {
    let open_in = Prefs::get(cx)?.open_in.clone();
    let shown = open_in.read(cx).menu()?;
    let (workspace, menu, at) = (shown.workspace, shown.menu.clone(), shown.at);
    Some(
        deferred(
            anchored()
                .position(at)
                .snap_to_window_with_margin(px(ensemblr_ui::menu::EDGE))
                .child(menu_frame(&open_in, workspace, menu)),
        )
        .with_priority(POPUP)
        .into_any_element(),
    )
}

/// The menu inside the key context its number keys live in.
fn menu_frame(
    open_in: &Entity<OpenIn>,
    workspace: WorkspaceId,
    menu: Entity<PopupMenu>,
) -> AnyElement {
    let open_in = open_in.clone();
    div()
        .key_context(MENU_CONTEXT)
        .probe("open-in-menu")
        .debug_selector(|| "open-in-menu".to_owned())
        .mt_1()
        .on_action(move |picked: &OpenInTarget, window, cx| {
            cx.stop_propagation();
            open_in.update(cx, OpenIn::close_menu);
            launch(
                &open_in,
                workspace,
                None,
                Some(usize::from(picked.index)),
                window,
                cx,
            );
        })
        .child(menu)
        .into_any_element()
}

/// Opens `workspace`'s Open in menu at the pointer, with the keyboard in it.
pub(crate) fn show_menu(
    app: &Entity<AppState>,
    open_in: &Entity<OpenIn>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let (targets, primary, remote, empty) = {
        let state = open_in.read(cx);
        let (targets, mode) = state.targets_for(workspace, cx);
        (
            targets,
            state.primary_id().map(str::to_owned),
            matches!(mode, Mode::Remote(_)),
            empty_line(&app.read(cx).remote_of(workspace), &mode),
        )
    };
    let (app, held) = (app.clone(), open_in.clone());
    let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
        let shown = Shown {
            app: &app,
            open_in: &held,
            workspace,
            remote,
            empty,
        };
        items(
            menu.min_w(px(MENU_WIDTH)),
            &shown,
            &targets,
            primary.as_deref(),
            window,
            cx,
        )
    });
    // The keyboard goes back to what had it once the menu closes, as the
    // sidebar's menus give it back; after the dismissal, when the window is
    // free again.
    if let Some(back) = window.focused(cx) {
        let handle = window.window_handle();
        cx.subscribe(&menu, move |_, _: &gpui::DismissEvent, cx| {
            let back = back.clone();
            cx.defer(move |cx| {
                let _closed = handle.update(cx, |_, window, cx| window.focus(&back, cx));
            });
        })
        .detach();
    }
    menu.focus_handle(cx).focus(window, cx);
    let at = window.mouse_position();
    open_in.update(cx, |open_in, cx| open_in.show_menu(workspace, menu, at, cx));
}

/// What a menu with no targets says: that nothing was found here, or why
/// nothing here can open the Workspace at `remote`, which Open in treats as
/// `mode`.
fn empty_line(remote: &Remote, mode: &Mode) -> Msg {
    match (mode, remote) {
        (Mode::Hidden, Remote::NoSsh) => words::NO_SSH,
        (Mode::Hidden, _) => words::NO_REMOTE_EDITOR,
        _ => words::NONE_FOUND,
    }
}

/// What a menu is for.
struct Shown<'a> {
    app: &'a Entity<AppState>,
    open_in: &'a Entity<OpenIn>,
    workspace: WorkspaceId,
    /// The Workspace is on another Environment: the editors open it over
    /// SSH.
    remote: bool,
    /// The line that stands for an empty list.
    empty: Msg,
}

/// The menu's items: each target with its number, then Copy path and
/// Refresh. Every row draws its own icon column, the targets' app icons
/// and the two glyphs alike, so every row's words start on one edge.
fn items(
    menu: PopupMenu,
    shown: &Shown<'_>,
    targets: &[OpenTarget],
    primary: Option<&str>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let workspace = shown.workspace;
    let mut rows = Menu::new();
    if targets.is_empty() {
        rows = rows.row(Row::new(shown.empty).disabled(true));
    }
    for entry in entries(targets, primary) {
        rows = match entry {
            Entry::Separator => rows.separator(),
            Entry::Target { index, key, .. } => {
                let Some(target) = targets.get(usize::from(index)).cloned() else {
                    continue;
                };
                let open_in = shown.open_in.clone();
                rows.item_with_icon(target_item(target, key).on_click(move |_, window, cx| {
                    launch(
                        &open_in,
                        workspace,
                        None,
                        Some(usize::from(index)),
                        window,
                        cx,
                    );
                }))
            }
        };
    }
    let (app, refresh) = (shown.app.clone(), shown.open_in.clone());
    if shown.remote {
        rows = rows.row(Row::new(crate::strings::copy::REMOTE_NOTE).disabled(true));
    }
    rows.separator()
        .item_with_icon(
            PopupMenuItem::element(|_, cx| glyph_row(IconName::Copy, words::COPY_PATH.get(), cx))
                .on_click(move |_, window, cx| copy_path(&app, workspace, window, cx)),
        )
        .item_with_icon(
            PopupMenuItem::element(|_, cx| {
                glyph_row(IconName::RefreshCw, words::REFRESH.get(), cx)
            })
            .on_click(move |_, _, cx| {
                refresh.update(cx, |open_in, cx| open_in.refresh(true, cx));
            }),
        )
        .build(menu, window, cx)
}

/// A target's item: its icon, its name and, when it has one, its number
/// key.
fn target_item(target: OpenTarget, key: Option<char>) -> PopupMenuItem {
    PopupMenuItem::element(move |_, cx| {
        h_flex()
            .w_full()
            .gap_2()
            .child(target_icon(&target, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(target.name.clone()),
            )
            .when_some(key, |row, key| {
                row.child(
                    div()
                        .flex_none()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(key.to_string()),
                )
            })
    })
}

/// `rows` with Open in ▸ for `path` in `workspace`, as a Changes or All
/// files row's menu has it: the targets the title band's menu offers for
/// that Workspace, kinds apart, each opening `path` there. A Workspace on
/// another Environment gets the editors that open it over SSH, which open
/// its folder, and no Open in when none can (ADR 0190). The number keys
/// live in the title band's menu only, so these rows show none.
pub(crate) fn path_submenu(
    rows: Menu,
    workspace: WorkspaceId,
    path: &RepoPath,
    window: &mut Window,
    cx: &mut App,
) -> Menu {
    let Some(open_in) = Prefs::get(cx).map(|prefs| prefs.open_in.clone()) else {
        return rows;
    };
    let (targets, mode, primary) = {
        let state = open_in.read(cx);
        let (targets, mode) = state.targets_for(workspace, cx);
        (targets, mode, state.primary_id().map(str::to_owned))
    };
    if mode == Mode::Hidden {
        return rows;
    }
    let remote = mode != Mode::Local;
    let path = path.clone();
    let icon = Some(Icon::new(IconName::ExternalLink));
    rows.submenu(words::OPEN_IN, icon, window, cx, move |mut rows| {
        if targets.is_empty() {
            return rows.row(Row::new(words::NONE_FOUND).disabled(true));
        }
        for entry in entries(&targets, primary.as_deref()) {
            rows = match entry {
                Entry::Separator => rows.separator(),
                Entry::Target { index, .. } => {
                    let Some(target) = targets.get(usize::from(index)).cloned() else {
                        continue;
                    };
                    let (open_in, path) = (open_in.clone(), path.clone());
                    rows.item_with_icon(target_item(target, None).on_click(move |_, window, cx| {
                        launch(
                            &open_in,
                            workspace,
                            Some(path.clone()),
                            Some(usize::from(index)),
                            window,
                            cx,
                        );
                    }))
                }
            };
        }
        if remote {
            rows = rows.row(Row::new(crate::strings::copy::REMOTE_NOTE).disabled(true));
        }
        rows
    })
}

/// A menu row with a glyph in the targets' icon column, so every row's
/// words start on one edge.
fn glyph_row(icon: IconName, label: &'static str, cx: &App) -> impl IntoElement + use<> {
    h_flex()
        .w_full()
        .gap_2()
        .child(
            div()
                .size(px(ICON))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    Icon::new(icon)
                        .size(px(14.))
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .child(label)
}

/// Opens `workspace`, or `path` inside it, in target `index`, or the
/// primary, saying in a toast when it didn't start.
pub(crate) fn launch(
    open_in: &Entity<OpenIn>,
    workspace: WorkspaceId,
    path: Option<RepoPath>,
    index: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    let opened = open_in.update(cx, |open_in, cx| open_in.open(workspace, path, index, cx));
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        if let Err(error) = opened.await {
            let text = failures::of(&error);
            let _closed = handle.update(cx, |_, window, cx| {
                window.push_notification(Notification::error(text), cx);
            });
        }
    })
    .detach();
}

/// Copies `workspace`'s folder, from its detail, which the app keeps for
/// the Workspaces shown lately.
pub(crate) fn copy_path(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    window: &mut Window,
    cx: &mut App,
) {
    let path = app
        .read(cx)
        .model(workspace)
        .and_then(|model| model.read(cx).detail().map(|detail| detail.path.clone()));
    match path {
        Some(path) => {
            cx.write_to_clipboard(ClipboardItem::new_string(
                path.to_string_lossy().into_owned(),
            ));
            window.push_notification(Notification::info(words::COPIED), cx);
        }
        None => window.push_notification(Notification::info(words::OPEN_FIRST), cx),
    }
}

#[cfg(test)]
mod tests {
    use ensemblr_client::settings::OpenTargets;
    use ensemblr_core::RepoPath;
    use ensemblr_ui::menu::Menu;
    use gpui::TestAppContext;

    use super::path_submenu;
    use crate::model::workspaces::testing::workspace_id;
    use crate::state::open_in::remote_tests::{app_with_remote_workspace, target};
    use crate::state::prefs::Prefs;

    #[gpui::test]
    fn a_file_row_of_a_remote_workspace_no_editor_can_open_has_no_open_in(cx: &mut TestAppContext) {
        let app = app_with_remote_workspace(cx, None);
        cx.update(ensemblr_ui::theme::init);
        cx.update(|cx| Prefs::offline(&app, cx));
        cx.update(|cx| {
            let open_in = Prefs::get(cx).map(|prefs| prefs.open_in.clone());
            let open_in = open_in.expect("Prefs::offline set the global");
            open_in.update(cx, |open_in, cx| {
                let targets = vec![target("kate.desktop", false)];
                open_in.receive(
                    OpenTargets {
                        targets,
                        primary: None,
                    },
                    cx,
                );
            });
        });
        let window = cx.add_empty_window();
        let path = RepoPath::parse("src/main.rs").expect("a repo path");

        window.update(|window, cx| {
            let remote = path_submenu(Menu::new(), workspace_id(9), &path, window, cx);
            let here = path_submenu(Menu::new(), workspace_id(1), &path, window, cx);
            assert!(remote.is_empty(), "Kate can't open a folder over SSH");
            assert!(!here.is_empty(), "a Workspace here keeps Open in");
        });
    }

    #[gpui::test]
    fn the_menu_of_a_workspace_not_selected_draws_and_escape_closes_it(cx: &mut TestAppContext) {
        use ensemblr_client::WorkspacesEvent;
        use gpui::AppContext as _;
        use gpui::base::Root;

        use crate::model::open_in::testing::targets;
        use crate::model::workspaces::testing::{project, workspace};
        use crate::state::app::{AppState, Feed};
        use crate::state::layout::Layout;
        use crate::ui::main_window::MainWindow;

        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let app = cx.new(|_| AppState::offline());
        app.update(cx, |app, cx| {
            app.fold(Feed::Event(WorkspacesEvent::ProjectChanged(project(
                1, "p",
            ))));
            for n in [1, 2] {
                app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(workspace(
                    n, 1, "w",
                ))));
            }
            app.select(workspace_id(1), cx);
        });
        cx.update(|cx| Prefs::offline(&app, cx));
        let open_in = cx
            .update(|cx| Prefs::get(cx).map(|prefs| prefs.open_in.clone()))
            .expect("Prefs::offline set the global");
        open_in.update(cx, |open_in, cx| {
            let targets = targets(std::path::Path::new("/icons"));
            open_in.receive(
                OpenTargets {
                    targets,
                    primary: None,
                },
                cx,
            );
        });
        let layout = cx.new(|_| Layout::in_memory());
        let (_, cx) = cx.add_window_view(|window, cx| {
            let chrome = ensemblr_ui::title_bar::Chrome::of(window);
            let main = cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx));
            Root::new(main, window, cx)
        });
        cx.run_until_parked();

        cx.update(|window, cx| super::show_menu(&app, &open_in, workspace_id(2), window, cx));
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("open-in-menu").is_some(),
            "the menu isn't drawn"
        );

        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("open-in-menu").is_none(),
            "Escape left the menu"
        );
        cx.update(|_, cx| {
            assert!(open_in.read(cx).menu().is_none());
            assert_eq!(app.read(cx).selected(), Some(workspace_id(1)));
        });

        cx.update(|window, cx| super::show_menu(&app, &open_in, workspace_id(2), window, cx));
        cx.run_until_parked();
        cx.simulate_click(
            gpui::point(gpui::px(5.), gpui::px(500.)),
            gpui::Modifiers::default(),
        );
        cx.run_until_parked();
        cx.update(|_, cx| assert!(open_in.read(cx).menu().is_none()));
    }

    #[test]
    fn a_workspace_without_ssh_details_is_not_told_no_apps_were_found() {
        use super::{empty_line, words};
        use crate::model::open_remote::{Mode, Remote};

        let line = |remote, mode| empty_line(&remote, &mode).get();
        assert_eq!(line(Remote::NoSsh, Mode::Hidden), words::NO_SSH.get());
        assert_eq!(line(Remote::Own, Mode::Local), words::NONE_FOUND.get());
    }
}
