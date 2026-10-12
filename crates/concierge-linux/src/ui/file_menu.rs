//! The right-click menu on a file the Task shows: an Output in the panel or
//! the history, an Attachment or a picture the user sent, a file Claude
//! read, wrote or edited. Open, Show in folder and Open with… go to the
//! desktop (`crate::desktop`), which never runs a file Claude made; Copy
//! path and Copy image go to the clipboard. When the file is gone, every
//! item is greyed out and the menu says so.
//!
//! A file inside a message's row would open the row's menu too, Copy and
//! Select All, on the same right click. There the file only notes the
//! press, and the row's menu becomes the file's (`ui::task_view::menu`).

use std::path::{Path, PathBuf};

use gpui::assets::IconName as Lucide;
use gpui::{
    AnyElement, App, ClipboardItem, Div, Entity, Global, InteractiveElement as _, IntoElement,
    MouseButton, Stateful, StatefulInteractiveElement as _, Window,
};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_component::{Icon, IconName};

use crate::clipboard;
use crate::desktop::Action;
use crate::model::file_menu::{FileItem, MISSING, file_menu};
use crate::model::previews::PreviewKind;
use crate::state::app::AppState;

/// A file a menu is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileTarget {
    /// Where it is.
    pub(crate) path: PathBuf,
    /// Whether it shows as a picture, which copies as one too.
    pub(crate) picture: bool,
}

impl FileTarget {
    /// The file at `path`, a picture when its name says it is one.
    pub(crate) fn of(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            picture: PreviewKind::of(path) == PreviewKind::Image,
        }
    }

    /// A file shown by its name or its card.
    pub(crate) fn file(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            picture: false,
        }
    }

    /// A file shown as a picture.
    pub(crate) fn picture(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            picture: true,
        }
    }
}

/// Where a file's menu comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuHost {
    /// The file opens its own.
    Own,
    /// The row it sits in has a menu, which becomes the file's.
    Row,
}

/// The file a right click inside a row with a menu last landed on, until
/// the row's menu takes it.
struct Pressed(Option<FileTarget>);

impl Global for Pressed {}

/// `element`, showing a file: a click opens the file as Open does, and a
/// right click opens its menu, or hands it to the row's.
pub(crate) fn file_element(
    element: Stateful<Div>,
    target: FileTarget,
    host: MenuHost,
    app: &Entity<AppState>,
) -> AnyElement {
    let (path, owner) = (target.path.clone(), app.clone());
    let element = element.on_click(move |event, window, cx| {
        // The second click of a double click doesn't open it again.
        if event.click_count() <= 1 {
            run(FileItem::Open, &path, &owner, window, cx);
        }
    });
    with_menu(element, target, host, app)
}

/// `element`, showing a file, with only its menu: a click on it does
/// something else, as on a tool call's row.
pub(crate) fn with_menu(
    element: Stateful<Div>,
    target: FileTarget,
    host: MenuHost,
    app: &Entity<AppState>,
) -> AnyElement {
    match host {
        MenuHost::Own => {
            let app = app.clone();
            element
                .context_menu(move |menu, _, _| file_items(menu, &target, &app))
                .into_any_element()
        }
        MenuHost::Row => element
            .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                cx.set_global(Pressed(Some(target.clone())));
            })
            .into_any_element(),
    }
}

/// The file a right click in a row with a menu landed on, if it landed on
/// one. Taking it forgets it.
pub(crate) fn take_pressed(cx: &mut App) -> Option<FileTarget> {
    cx.try_global::<Pressed>()?;
    cx.global_mut::<Pressed>().0.take()
}

/// The menu's items for `target`. Whether the file is still there is
/// looked at now, as the menu opens.
pub(crate) fn file_items(
    menu: PopupMenu,
    target: &FileTarget,
    app: &Entity<AppState>,
) -> PopupMenu {
    let plan = file_menu(target.picture, target.path.exists());
    let item = |item: FileItem| {
        let (path, app) = (target.path.clone(), app.clone());
        PopupMenuItem::new(item.label())
            .icon(icon(item))
            .disabled(plan.missing)
            .on_click(move |_, window, cx| run(item, &path, &app, window, cx))
    };
    let menu = plan
        .opening
        .iter()
        .fold(menu, |menu, opening| menu.item(item(*opening)));
    let menu = plan
        .copying
        .iter()
        .fold(menu.separator(), |menu, copying| menu.item(item(*copying)));
    if plan.missing {
        menu.separator().item(PopupMenuItem::label(MISSING))
    } else {
        menu
    }
}

fn icon(item: FileItem) -> Icon {
    match item {
        FileItem::Open => Icon::new(IconName::ExternalLink),
        FileItem::ShowInFolder => Icon::new(Lucide::FolderSearch),
        FileItem::OpenWith => Icon::new(Lucide::AppWindow),
        FileItem::CopyPath => Icon::new(IconName::Copy),
        FileItem::CopyImage => Icon::new(Lucide::Image),
    }
}

/// Does what `item` says to the file at `path`.
fn run(item: FileItem, path: &Path, app: &Entity<AppState>, window: &Window, cx: &mut App) {
    let path = path.to_path_buf();
    let action = match item {
        FileItem::Open => Action::Open(path),
        FileItem::ShowInFolder => Action::ShowInFolder(path),
        FileItem::OpenWith => Action::OpenWith(path),
        FileItem::CopyPath => {
            cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
            return;
        }
        FileItem::CopyImage => {
            copy_image(&path, app, cx);
            return;
        }
    };
    app.update(cx, |app, cx| app.open_on_desktop(action, window, cx));
}

/// Puts the picture at `path` on the clipboard, and says so when it can't.
fn copy_image(path: &Path, app: &Entity<AppState>, cx: &mut App) {
    let copied = clipboard::copy_image(path, cx);
    let app = app.downgrade();
    cx.spawn(async move |cx| {
        if let Err(reason) = copied.await {
            let _gone = app.update(cx, |app, cx| {
                app.report(format!("Couldn't copy the picture: {reason}"), cx);
            });
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{
        AppContext as _, Context, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
        ParentElement as _, Render, Styled as _, TestAppContext, Window, div, point, px,
    };
    use gpui_component::menu::ContextMenuExt as _;

    use super::{FileTarget, MenuHost, take_pressed, with_menu};
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;

    /// A row with a menu of its own, a file inside it, and what the row's
    /// menu found it was opened on.
    struct Row {
        app: gpui::Entity<AppState>,
        found: Rc<RefCell<Vec<Option<FileTarget>>>>,
    }

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let found = Rc::clone(&self.found);
            let file = with_menu(
                div().id("file").w(px(40.)).h(px(20.)),
                FileTarget::picture("/s/chart.png".as_ref()),
                MenuHost::Row,
                &self.app,
            );
            div()
                .id("row")
                .w(px(200.))
                .h(px(20.))
                .child(file)
                .context_menu(move |menu, _, cx| {
                    found.borrow_mut().push(take_pressed(cx));
                    menu
                })
        }
    }

    #[gpui::test]
    fn a_right_click_on_a_file_in_a_row_turns_the_rows_menu_into_the_files(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let found = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let found = Rc::clone(&found);
            move |_, _| Row { app, found }
        });
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });

        for at in [point(px(10.), px(10.)), point(px(150.), px(10.))] {
            cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
            cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _drawn = window.draw(cx);
            });
        }

        assert_eq!(
            *found.borrow(),
            [Some(FileTarget::picture("/s/chart.png".as_ref())), None]
        );
    }
}
