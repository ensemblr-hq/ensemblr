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

use ensemblr_ui::markdown::{self, LinkTarget};
use ensemblr_ui::menu::{Menu, Row};
use gpui::assets::IconName as Lucide;
use gpui::{
    AnyElement, App, ClickEvent, ClipboardItem, Entity, Global, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, WeakEntity, Window, div,
};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_component::{ActiveTheme as _, Icon, IconName};

use crate::clipboard;
use crate::desktop::Action;
use crate::model::file_menu::{FileItem, MISSING, file_menu};
use crate::model::previews::copies_as_image;
use crate::state::app::AppState;
use crate::words::tr_with;

/// A file a menu is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FileTarget {
    /// Where it is.
    pub(crate) path: PathBuf,
    /// Whether its menu has Copy image: it shows as a picture the clipboard
    /// can take.
    pub(crate) copies_image: bool,
}

impl FileTarget {
    /// The file at `path`, shown as a picture, or by its name or its card
    /// on a row for pictures. Copy image is there when the clipboard can
    /// take it.
    pub(crate) fn of(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            copies_image: copies_as_image(path),
        }
    }

    /// A file shown by its name or its card.
    pub(crate) fn file(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            copies_image: false,
        }
    }
}

/// Where a file's menu comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuHost {
    /// The file opens its own.
    Own,
    /// The row of the timeline's item at this index has a menu, which
    /// becomes the file's.
    Row(usize),
}

/// The file a right click inside a row with a menu last landed on, with
/// the row's item, until a row's menu takes it. Only that row's menu shows
/// it, so a press no menu took never turns up in another row's.
struct Pressed(Option<(usize, FileTarget)>);

impl Global for Pressed {}

/// `element`, showing a file: a click opens the file as Open does, and a
/// right click opens its menu, or hands it to the row's.
pub(crate) fn file_element<E>(
    element: E,
    target: FileTarget,
    host: MenuHost,
    app: &Entity<AppState>,
) -> AnyElement
where
    E: StatefulInteractiveElement + ParentElement + Styled + IntoElement + 'static,
{
    let (path, owner) = (target.path.clone(), app.clone());
    let element = element.on_click(move |event, window, cx| {
        if let Some(item) = clicked(event.click_count()) {
            run(item, &path, &owner, window, cx);
        }
    });
    with_menu(element, target, host, app)
}

/// Opens the file at `path` as its menu's Open does.
pub(crate) fn open_file(path: &Path, app: &Entity<AppState>, window: &Window, cx: &mut App) {
    run(FileItem::Open, path, app, window, cx);
}

/// What a click on a link in an answer does: an address with a scheme
/// opens as before, and a file on this computer opens as its menu's Open
/// does, never run. A relative path does nothing: the click doesn't know
/// the folder it starts from.
// shortcut: a relative path opens nothing, upgrade when the daemon resolves a link's file as it resolves a picture's.
pub(crate) fn on_link(
    app: Option<WeakEntity<AppState>>,
) -> impl Fn(&SharedString, &ClickEvent, &mut Window, &mut App) + Send + Sync + 'static {
    move |url, event, window, cx| {
        if !markdown::opens_link(event) {
            return;
        }
        match markdown::link_target(url) {
            LinkTarget::Address => cx.open_url(url),
            LinkTarget::File(path) => {
                if let Some(app) = app.as_ref().and_then(WeakEntity::upgrade) {
                    open_file(&path, &app, window, cx);
                }
            }
            LinkTarget::Relative(_) | LinkTarget::Unknown => {}
        }
    }
}

/// What a click on a file does, the `count`th of a run of clicks: Open,
/// which never runs it, and nothing again for the second of a double click.
const fn clicked(count: usize) -> Option<FileItem> {
    if count <= 1 {
        Some(FileItem::Open)
    } else {
        None
    }
}

/// `element`, showing a file, with only its menu: a click on it does
/// something else, as on a tool call's row.
pub(crate) fn with_menu<E>(
    element: E,
    target: FileTarget,
    host: MenuHost,
    app: &Entity<AppState>,
) -> AnyElement
where
    E: StatefulInteractiveElement + ParentElement + Styled + IntoElement + 'static,
{
    match host {
        MenuHost::Own => {
            let app = app.clone();
            element
                .context_menu(move |menu, window, cx| file_items(menu, &target, &app, window, cx))
                .into_any_element()
        }
        MenuHost::Row(row) => element
            .on_mouse_down(MouseButton::Right, move |_, _, cx| {
                cx.set_global(Pressed(Some((row, target.clone()))));
            })
            .into_any_element(),
    }
}

/// The file a right click in the row of item `row` landed on, if it landed
/// on one. Taking it forgets it, whichever row pressed it.
pub(crate) fn take_pressed(row: usize, cx: &mut App) -> Option<FileTarget> {
    cx.try_global::<Pressed>()?;
    let (pressed, target) = cx.global_mut::<Pressed>().0.take()?;
    (pressed == row).then_some(target)
}

/// The menu's items for `target`. Whether the file is still there is
/// looked at now, as the menu opens; when it is gone, the menu says so
/// first, in the text's own colour rather than a greyed-out item's.
pub(crate) fn file_items(
    menu: PopupMenu,
    target: &FileTarget,
    app: &Entity<AppState>,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let plan = file_menu(&target.path, target.copies_image, target.path.exists());
    let row = |item: FileItem| {
        let (path, app) = (target.path.clone(), app.clone());
        Row::new(item.label())
            .icon(icon(item))
            .disabled(plan.missing)
            .on_click(move |_, window, cx| run(item, &path, &app, window, cx))
    };
    let rows = if plan.missing {
        Menu::new().item_with_icon(missing_note(cx)).separator()
    } else {
        Menu::new()
    };
    rows.rows(plan.opening.iter().map(|opening| row(*opening)))
        .separator()
        .rows(plan.copying.iter().map(|copying| row(*copying)))
        .separator()
        .rows(plan.adding.iter().map(|adding| row(*adding)))
        .build(menu, window, cx)
}

/// The line that says the file is gone. Nothing to click, but it reads as
/// the menu's news, not as one more item that's greyed out.
fn missing_note(cx: &App) -> PopupMenuItem {
    PopupMenuItem::element(|_, cx| div().text_color(cx.theme().foreground).child(MISSING))
        .icon(Icon::new(IconName::CircleAlert).text_color(cx.theme().warning))
        .disabled(true)
}

fn icon(item: FileItem) -> Icon {
    match item {
        FileItem::Open => Icon::new(IconName::ExternalLink),
        FileItem::ShowInFolder => Icon::new(Lucide::FolderSearch),
        FileItem::OpenWith => Icon::new(Lucide::AppWindow),
        FileItem::CopyPath => Icon::new(IconName::Copy),
        FileItem::CopyImage => Icon::new(Lucide::Image),
        FileItem::AddToSkills => Icon::new(IconName::Plus),
    }
}

/// Does what `item` says to the file at `path`.
fn run(item: FileItem, path: &Path, app: &Entity<AppState>, window: &Window, cx: &mut App) {
    if let Some(action) = desktop_action(item, path) {
        app.update(cx, |app, cx| app.open_on_desktop(action, window, cx));
        return;
    }
    match item {
        FileItem::CopyPath => {
            cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
        }
        FileItem::CopyImage => copy_image(path, app, cx),
        FileItem::AddToSkills => {
            let path = path.to_path_buf();
            app.update(cx, |_, cx| AppState::add_to_skills(path, cx));
        }
        FileItem::Open | FileItem::ShowInFolder | FileItem::OpenWith => {}
    }
}

/// What the desktop does for `item` on the file at `path`, when the
/// desktop does it rather than the clipboard.
fn desktop_action(item: FileItem, path: &Path) -> Option<Action> {
    let path = path.to_path_buf();
    match item {
        FileItem::Open => Some(Action::Open(path)),
        FileItem::ShowInFolder => Some(Action::ShowInFolder(path)),
        FileItem::OpenWith => Some(Action::OpenWith(path)),
        FileItem::CopyPath | FileItem::CopyImage | FileItem::AddToSkills => None,
    }
}

/// Puts the picture at `path` on the clipboard, and says so when it can't.
fn copy_image(path: &Path, app: &Entity<AppState>, cx: &mut App) {
    let copied = clipboard::copy_image(path, cx);
    let app = app.downgrade();
    cx.spawn(async move |cx| {
        if let Err(reason) = copied.await {
            let _gone = app.update(cx, |app, cx| {
                app.report(
                    tr_with(
                        "composer-menu-copy-image-failed",
                        &[("reason", reason.clone().into())],
                    ),
                    cx,
                );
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

    use tokio::runtime::Runtime;

    use super::{FileTarget, MenuHost, clicked, desktop_action, take_pressed, with_menu};
    use crate::desktop::Action;
    use crate::runtime::{self, Io};
    use crate::state::app::AppState;

    /// The item of the row with a menu.
    const ROW: usize = 3;

    /// Two rows, 20 pixels high each, with a file 40 pixels wide at the
    /// start of each: the first row has a menu of its own, which notes what
    /// it found it was opened on; the second has none, as a message not yet
    /// in the history has none, though its file hands its press to one.
    struct Rows {
        app: gpui::Entity<AppState>,
        found: Rc<RefCell<Vec<Option<FileTarget>>>>,
    }

    impl Render for Rows {
        fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
            let found = Rc::clone(&self.found);
            let file = |id: &'static str, path: &str, host: MenuHost| {
                with_menu(
                    div().id(id).w(px(40.)).h(px(20.)),
                    FileTarget::of(path.as_ref()),
                    host,
                    &self.app,
                )
            };
            let with_menu_row = div()
                .id("row")
                .w(px(200.))
                .h(px(20.))
                .child(file("file", "/s/chart.png", MenuHost::Row(ROW)))
                .context_menu(move |menu, _, cx| {
                    found.borrow_mut().push(take_pressed(ROW, cx));
                    menu
                });
            let menuless_row = div().w(px(200.)).h(px(20.)).child(file(
                "stray",
                "/s/stray.png",
                MenuHost::Row(ROW + 1),
            ));
            div()
                .flex()
                .flex_col()
                .child(with_menu_row)
                .child(menuless_row)
        }
    }

    /// A window of [`Rows`], what the menu row's menu found, and the
    /// runtime the app's state needs, kept for as long as the test runs.
    fn rows(cx: &mut TestAppContext) -> (&mut gpui::VisualTestContext, Found, Runtime) {
        cx.update(gpui_component::init);
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let found = Rc::new(RefCell::new(Vec::new()));
        let (_, cx) = cx.add_window_view({
            let found = Rc::clone(&found);
            move |_, _| Rows { app, found }
        });
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
        (cx, found, runtime)
    }

    type Found = Rc<RefCell<Vec<Option<FileTarget>>>>;

    fn right_click(cx: &mut gpui::VisualTestContext, at: gpui::Point<gpui::Pixels>) {
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::default());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::default());
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _drawn = window.draw(cx);
        });
    }

    #[gpui::test]
    fn a_link_to_a_file_opens_it_as_open_does_and_nothing_else_reaches_the_desktop(
        cx: &mut TestAppContext,
    ) {
        use gpui::{
            ClickEvent, KeyboardButton, KeyboardClickEvent, MouseClickEvent, MouseDownEvent,
            MouseUpEvent,
        };

        cx.update(gpui_component::init);
        let runtime = runtime::start().unwrap();
        let app = cx.new(|_| AppState::new(Io::new(runtime.handle().clone())));
        let (_, cx) = cx.add_window_view(|_, _| gpui::EmptyView);
        let link = super::on_link(Some(app.downgrade()));
        let key = ClickEvent::Keyboard(KeyboardClickEvent {
            button: KeyboardButton::Enter,
            bounds: gpui::Bounds::default(),
        });
        let right = ClickEvent::Mouse(MouseClickEvent {
            down: MouseDownEvent {
                button: MouseButton::Right,
                ..MouseDownEvent::default()
            },
            up: MouseUpEvent {
                button: MouseButton::Right,
                ..MouseUpEvent::default()
            },
        });

        cx.update(|window, cx| {
            // The path an answer wrote, spaces and all, as macOS refused it.
            link(&"/s/Application Support/report.md".into(), &key, window, cx);
            link(&"file:///s/notes%20v2.md".into(), &key, window, cx);
            link(&"report.md".into(), &key, window, cx);
            link(&"/s/other.md".into(), &right, window, cx);
        });
        cx.run_until_parked();

        let asked = app.read_with(cx, |app, _| app.desktop_asked().to_vec());
        assert_eq!(
            asked,
            [
                Action::Open("/s/Application Support/report.md".into()),
                Action::Open("/s/notes v2.md".into()),
            ]
        );
    }

    #[gpui::test]
    fn a_right_click_on_a_file_in_a_row_turns_the_rows_menu_into_the_files(
        cx: &mut TestAppContext,
    ) {
        let (cx, found, _runtime) = rows(cx);

        right_click(cx, point(px(10.), px(10.)));
        right_click(cx, point(px(150.), px(10.)));

        assert_eq!(
            *found.borrow(),
            [Some(FileTarget::of("/s/chart.png".as_ref())), None]
        );
    }

    #[gpui::test]
    fn a_press_no_menu_took_never_turns_up_in_another_rows_menu(cx: &mut TestAppContext) {
        let (cx, found, _runtime) = rows(cx);

        // The file in the row without a menu: nothing opens.
        right_click(cx, point(px(10.), px(30.)));
        // Then the text of the row with one, twice.
        right_click(cx, point(px(150.), px(10.)));
        right_click(cx, point(px(150.), px(10.)));

        assert_eq!(*found.borrow(), [None, None]);
    }

    #[test]
    fn a_click_on_a_file_opens_it_as_open_does_and_the_second_of_a_double_click_does_nothing() {
        let path = std::path::Path::new("/s/clean.sh");
        assert_eq!(
            clicked(1).and_then(|item| desktop_action(item, path)),
            Some(Action::Open(path.to_path_buf()))
        );
        assert_eq!(clicked(2), None);
    }

    #[test]
    fn copy_image_is_offered_for_a_picture_the_clipboard_takes_and_not_for_svg() {
        assert!(FileTarget::of("/s/chart.png".as_ref()).copies_image);
        assert!(!FileTarget::of("/s/diagram.svg".as_ref()).copies_image);
        assert!(!FileTarget::file("/s/chart.png".as_ref()).copies_image);
    }
}
