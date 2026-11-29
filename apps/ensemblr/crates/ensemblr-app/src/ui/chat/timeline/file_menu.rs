//! The right click menu of a file the timeline shows: a Read, Write or Edit
//! line's, and an opened image read's picture's. A right click only, so the
//! row's left-click toggle, the path link and the hover stay as they were.
//!
//! Which rows show is decided by pure functions ([`tool_items`],
//! [`picture_items`]); the menu is built on each right click, so the
//! changed-file list is read live.

use std::path::{Path, PathBuf};

use ensemblr_core::WorkspaceId;
use ensemblr_ui::markdown::Opened;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::timeline::actions::{FilePlace, TabShown};
use ensemblr_ui::timeline::{Entry, Id, Line};
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, WeakEntity, Window, div,
};
use gpui_component::menu::{ContextMenuExt as _, PopupMenu};
use gpui_component::{Icon, IconName};

use super::{TimelineView, open_tab, row};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::review::ReviewState;
use crate::strings::chat::file_menu as words;
use crate::ui::chat::attachment::is_remote;
use crate::ui::main_window::MainWindow;

/// One entry of a file menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Item {
    /// The file in a preview tab, at its line.
    OpenInTab,
    /// The file's change in a preview tab.
    OpenDiffInTab,
    /// The picture in the system's image viewer.
    OpenInImageViewer,
    /// The file in this computer's file manager.
    ShowInFolder,
    /// The file's path on the clipboard.
    CopyPath,
    /// A line between groups.
    Separator,
}

/// What a file menu can offer, from where the file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Reach {
    /// The Workspace lives on another computer.
    pub remote: bool,
    /// The path is the user's home's (`~/…`), which the app can't expand.
    pub home: bool,
}

impl Reach {
    /// Whether this computer's file manager can show the file.
    const fn can_reveal(self) -> bool {
        !self.remote && !self.home
    }
}

/// The rows of a tool line's menu, in order.
///
/// `changed` says the changed-file list confirms the file changed, and
/// `reach` where the file is. Returns Open in Tab, Open Diff in Tab while
/// `changed`, a line, Copy Path and Show in Folder where it can show.
pub(super) fn tool_items(changed: bool, reach: Reach) -> Vec<Item> {
    let mut items = vec![Item::OpenInTab];
    if changed {
        items.push(Item::OpenDiffInTab);
    }
    items.push(Item::Separator);
    items.push(Item::CopyPath);
    if reach.can_reveal() {
        items.push(Item::ShowInFolder);
    }
    items
}

/// The rows of an opened picture's menu, in order.
///
/// `svg` says the shown picture is an SVG, which the system's viewer is not
/// offered, and `reach` where the file is. Returns Open in Tab, Open in
/// Image Viewer unless `svg` or remote, a line, Show in Folder where it can
/// show, and Copy Path.
pub(super) fn picture_items(svg: bool, reach: Reach) -> Vec<Item> {
    let mut items = vec![Item::OpenInTab];
    if !svg && !reach.remote {
        items.push(Item::OpenInImageViewer);
    }
    items.push(Item::Separator);
    if reach.can_reveal() {
        items.push(Item::ShowInFolder);
    }
    items.push(Item::CopyPath);
    items
}

/// What Copy Path puts on the clipboard.
///
/// `anchored` is the file's path as the link opens it and `root` the
/// worktree. Returns the path inside the worktree relative to it, a `~/…`
/// path verbatim, and any other path whole.
pub(super) fn copied_path(anchored: &Path, root: &Path) -> String {
    if anchored.starts_with("~") {
        return anchored.display().to_string();
    }
    anchored
        .strip_prefix(root)
        .unwrap_or(anchored)
        .display()
        .to_string()
}

/// Whether `path` is an SVG, which the system's image viewer isn't offered.
fn is_svg(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

/// A tool call's file and first line, as its built line holds them.
struct Call {
    /// The file the agent named.
    file: PathBuf,
    /// The first line it is about.
    line: Option<u32>,
}

/// Where a menu's file is, read when the menu opens.
struct Target {
    /// The Workspace of the Session.
    workspace: WorkspaceId,
    /// The Workspace's worktree, once its detail came.
    root: Option<PathBuf>,
    /// The Session's own root: its Child worktree's, else the Workspace's.
    own_root: Option<PathBuf>,
    /// The agent's file, anchored as the link opens it.
    anchored: PathBuf,
    /// The agent's file, as the call names it.
    file: PathBuf,
    /// The call's first line.
    line: Option<u32>,
    /// Where the file is.
    reach: Reach,
}

/// The call of row `id` in the built lines of `view` or, for a call still
/// streaming, in the live lines of `timeline`.
///
/// `timeline` is the Session's, `view` its view and `id` the row. Returns the
/// call's file and line, or `None` when the view is gone or no line of the row
/// holds a call.
fn call_of(
    timeline: &Entity<SessionTimeline>,
    view: &WeakEntity<TimelineView>,
    id: &Id,
    cx: &App,
) -> Option<Call> {
    let view = view.upgrade()?;
    let built = &view.read(cx).built;
    let call_in = |lines: &[Line]| {
        lines.iter().find_map(|line| match &line.entry {
            Entry::Tool(call) if line.id == *id => Some(Call {
                file: call.file.clone()?,
                line: call.line,
            }),
            _ => None,
        })
    };
    call_in(&built.lines).or_else(|| call_in(&row::live(built, timeline, cx)))
}

/// Where the menu of row `id` finds its file.
///
/// `timeline` is the Session's, `view` its view and `shown` the path the
/// element was drawn from. A streaming line is found in the live lines, so its
/// range opens as a click's does; only when no call is found is the file
/// `shown` with no line, so the menu is never empty for a line that shows a
/// file. Returns `None` while the Workspace is not known.
fn target_of(
    timeline: &Entity<SessionTimeline>,
    (view, shown): (&WeakEntity<TimelineView>, &Path),
    id: &Id,
    cx: &App,
) -> Option<Target> {
    let read = timeline.read(cx);
    let workspace = row::workspace(read, cx)?;
    let root = row::root(read, cx);
    let child = row::child_root(read, cx);
    let call = call_of(timeline, view, id, cx).unwrap_or_else(|| Call {
        file: shown.to_path_buf(),
        line: None,
    });
    let own_root = child.or_else(|| root.clone());
    let anchored = match &own_root {
        Some(own) => open_tab::tool_path(&call.file, own),
        None => call.file.clone(),
    };
    let app = row::app(cx)?;
    let reach = Reach {
        remote: is_remote(app.read(cx), workspace),
        home: call.file.starts_with("~"),
    };
    Some(Target {
        workspace,
        root,
        own_root,
        anchored,
        file: call.file,
        line: call.line,
        reach,
    })
}

/// The review state of the Main window `window` is, read while the window
/// is already being used, so the lookup goes through its root view.
fn review_in(window: &Window, cx: &App) -> Option<Entity<ReviewState>> {
    let root = window.root::<gpui::base::Root>().flatten()?;
    let main = root.read(cx).view().clone().downcast::<MainWindow>().ok()?;
    Some(main.read(cx).review().clone())
}

/// Whether the changed-file list of `window`'s Main window confirms the
/// file of `target` changed.
fn is_changed(target: &Target, window: &Window, cx: &App) -> bool {
    let Some(root) = &target.root else {
        return false;
    };
    review_in(window, cx).is_some_and(|review| {
        open_tab::changed_file(review.read(cx), target.workspace, &target.anchored, root).is_some()
    })
}

/// `element`, whose right click opens the file menu of `place`.
///
/// `timeline` and `view` are the Session's, `id` names the row, `shown` is
/// the path the element was drawn from (the picture's own file for a
/// picture) and `place` says which menu. Returns the element in a holder
/// that draws nothing, or `element` itself for a place with no menu.
pub(super) fn wrap(
    (timeline, view): (&Entity<SessionTimeline>, &WeakEntity<TimelineView>),
    id: &Id,
    shown: &Path,
    place: FilePlace,
    element: AnyElement,
) -> AnyElement {
    if !matches!(place, FilePlace::Call | FilePlace::Picture) {
        return element;
    }
    let (timeline, view, id, shown) = (
        timeline.clone(),
        view.clone(),
        id.clone(),
        shown.to_path_buf(),
    );
    div()
        .id(SharedString::from(format!(
            "file-menu-{}-{place:?}",
            id.key
        )))
        .flex_none()
        .max_w_full()
        .child(element)
        .context_menu(move |menu, window, cx| {
            let Some(target) = target_of(&timeline, (&view, &shown), &id, cx) else {
                return menu;
            };
            let items = match place {
                FilePlace::Picture => picture_items(is_svg(&shown), target.reach),
                _ => tool_items(is_changed(&target, window, cx), target.reach),
            };
            build(
                menu,
                (&timeline, &target, &shown),
                (place, &items),
                window,
                cx,
            )
        })
        .into_any_element()
}

/// `menu` with the rows of `items`.
///
/// `timeline` is the Session's, `target` where its file is and `shown` the
/// path a picture was drawn from; `place` says whose menu it is. Returns the
/// built menu.
fn build(
    menu: PopupMenu,
    (timeline, target, shown): (&Entity<SessionTimeline>, &Target, &Path),
    (place, items): (FilePlace, &[Item]),
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let mut rows = Menu::new();
    for item in items {
        rows = match item {
            Item::Separator => rows.separator(),
            item => rows.rows(row_of(*item, (timeline, target, shown), place)),
        };
    }
    rows.build(menu, window, cx)
}

/// The row of `item`.
///
/// `timeline` is the Session's, `target` where its file is, `shown` the
/// picture's own path and `place` whose menu it is: a picture's Open in Tab
/// has no line. Returns the row with its action, or `None` for a separator.
fn row_of(
    item: Item,
    (timeline, target, shown): (&Entity<SessionTimeline>, &Target, &Path),
    place: FilePlace,
) -> Option<Row> {
    let timeline = timeline.clone();
    let file = target.file.clone();
    let line = target.line.filter(|_| place != FilePlace::Picture);
    let anchored = target.anchored.clone();
    let copied = copied_path(
        &target.anchored,
        target.own_root.as_deref().unwrap_or(Path::new("")),
    );
    let shown = shown.to_path_buf();
    let row = match item {
        Item::OpenInTab => Row::new(words::OPEN_IN_TAB)
            .icon(IconName::FileText)
            .on_click(move |_, window, cx| {
                open_tab::open_tool_file(&timeline, &file, TabShown::File { line }, window, cx);
            }),
        Item::OpenDiffInTab => Row::new(words::OPEN_DIFF_IN_TAB)
            .icon(IconName::Eye)
            .on_click(move |_, window, cx| {
                open_tab::open_tool_file(
                    &timeline,
                    &file,
                    TabShown::Change { line: None },
                    window,
                    cx,
                );
            }),
        Item::OpenInImageViewer => Row::new(words::OPEN_IN_IMAGE_VIEWER)
            .icon(Icon::from(gpui::assets::IconName::Image))
            .on_click(move |_, _, cx| {
                if let Some(media) = timeline.read(cx).media() {
                    media.open(Opened::Picture(&shown), cx);
                }
            }),
        Item::ShowInFolder => Row::new(words::SHOW_IN_FOLDER)
            .icon(IconName::FolderOpen)
            .on_click(move |_, _, cx| cx.reveal_path(&anchored)),
        Item::CopyPath => Row::new(crate::strings::open_in::COPY_PATH)
            .icon(IconName::Copy)
            .on_click(move |_, window, cx| {
                crate::state::toast::copy(window.window_handle(), copied.clone(), cx);
            }),
        Item::Separator => return None,
    };
    Some(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERE: Reach = Reach {
        remote: false,
        home: false,
    };

    /// Checks that Open Diff in Tab shows only while the file is changed.
    #[test]
    fn a_tool_lines_menu_offers_its_diff_only_while_the_file_is_changed() {
        assert!(tool_items(true, HERE).contains(&Item::OpenDiffInTab));
        assert!(!tool_items(false, HERE).contains(&Item::OpenDiffInTab));
    }

    /// Checks that a remote Workspace's menus cannot show a folder.
    #[test]
    fn a_remote_workspaces_tool_line_has_no_show_in_folder() {
        let remote = Reach {
            remote: true,
            home: false,
        };
        assert!(tool_items(false, HERE).contains(&Item::ShowInFolder));
        assert!(!tool_items(true, remote).contains(&Item::ShowInFolder));
    }

    /// Checks that a home path has no Show in Folder, as the app can't
    /// expand it.
    #[test]
    fn a_home_path_has_no_show_in_folder() {
        let home = Reach {
            remote: false,
            home: true,
        };
        assert!(!tool_items(false, home).contains(&Item::ShowInFolder));
        assert!(!picture_items(false, home).contains(&Item::ShowInFolder));
    }

    /// Checks that an SVG's menu has no image viewer.
    #[test]
    fn an_svg_reads_menu_has_no_image_viewer() {
        assert!(!picture_items(true, HERE).contains(&Item::OpenInImageViewer));
        assert!(picture_items(false, HERE).contains(&Item::OpenInImageViewer));
        assert!(is_svg(Path::new("/w/logo.SVG")));
        assert!(!is_svg(Path::new("/w/logo.png")));
    }

    /// Checks that a remote picture's menu has only Open in Tab and Copy Path.
    #[test]
    fn a_remote_pictures_menu_has_only_open_in_tab_and_copy_path() {
        let remote = Reach {
            remote: true,
            home: false,
        };
        assert_eq!(
            picture_items(false, remote),
            vec![Item::OpenInTab, Item::Separator, Item::CopyPath]
        );
    }

    /// Checks the order of a local picture's menu.
    #[test]
    fn a_local_pictures_menu_lists_open_viewer_folder_then_copy() {
        assert_eq!(
            picture_items(false, HERE),
            vec![
                Item::OpenInTab,
                Item::OpenInImageViewer,
                Item::Separator,
                Item::ShowInFolder,
                Item::CopyPath
            ]
        );
    }

    /// Checks that Copy Path is relative inside the worktree and whole
    /// outside it, and that a home path is verbatim.
    #[test]
    fn copy_path_gives_the_worktree_path_inside_and_the_full_path_outside() {
        let root = Path::new("/work/root");
        assert_eq!(
            copied_path(Path::new("/work/root/src/a.rs"), root),
            "src/a.rs"
        );
        assert_eq!(copied_path(Path::new("/etc/hosts"), root), "/etc/hosts");
        assert_eq!(copied_path(Path::new("~/notes.md"), root), "~/notes.md");
    }
}
