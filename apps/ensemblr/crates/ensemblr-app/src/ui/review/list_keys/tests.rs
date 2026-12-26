//! ↑ and ↓ in All files and Changes: a click on a file gives its row the
//! keyboard, the arrows open each file or diff they land on, reach rows the
//! list hadn't drawn and stop at the ends, All files stops on a folder
//! without opening it, Changes passes its headings, the list takes the
//! keyboard back when its row stops being drawn (and only then), and a
//! folder click or a press let go elsewhere leaves the keyboard where it
//! was.

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_client::{DirEntry, DirEntryKind, DirListing};
use ensemblr_core::RepoPath;
use ensemblr_ui::focus::RING;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyUpEvent, Keystroke, Modifiers, MouseButton, ParentElement as _, Render, ScrollDelta,
    ScrollEvent, Styled as _, TestAppContext, TouchPhase, VisualTestContext, Window, div, point,
    px,
};

use crate::model::review::files::FileRow;
use crate::model::workspaces::testing::workspace_id;
use crate::state::review::{Preview, ReviewState};
use crate::ui::review::changes::ChangesTab;
use crate::ui::review::files::FilesTab;
use crate::ui::review::fixtures;
use crate::ui::review::tests::{offline, opened};

/// The previews a tab opened, in order.
pub(super) type Seen = Rc<RefCell<Vec<Preview>>>;

/// How tall the short list's window is: about seven rows.
const SHORT: f32 = 200.;

/// A tab in a box `SHORT` tall, so most of a long list isn't drawn, beside
/// another place the keyboard can go.
struct Short {
    /// The tab.
    tab: Entity<FilesTab>,
    /// The other place, as the composer or the sidebar is.
    other: FocusHandle,
}

impl Render for Short {
    /// The tab, `SHORT` tall, then the other place.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .w(px(400.))
                    .h(px(SHORT))
                    .child(self.tab.clone()),
            )
            .child(div().size(px(20.)).track_focus(&self.other))
    }
}

/// Runs what is pending and draws the window.
pub(super) fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
}

/// Presses `key` and draws.
pub(super) fn press(key: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(key);
    draw(cx);
}

/// Where the row `probe` names drew.
pub(super) fn row(probe: &str) -> gpui::Bounds<gpui::Pixels> {
    ensemblr_ui::probe::bounds(probe).unwrap_or_else(|| panic!("{probe} drew"))
}

/// Clicks the row `probe` names and draws.
pub(super) fn click(probe: &str, cx: &mut VisualTestContext) {
    cx.simulate_click(row(probe).center(), Modifiers::none());
    draw(cx);
}

/// Whether the keyboard's ring sits on the row `probe` names.
pub(super) fn ring_on(probe: &str, cx: &mut VisualTestContext) -> bool {
    let row = row(probe);
    cx.debug_bounds(RING)
        .is_some_and(|ring| row.contains(&ring.center()))
}

/// The paths of the previews `seen` holds, in the order they opened.
pub(super) fn paths(seen: &Seen) -> Vec<String> {
    seen.borrow()
        .iter()
        .filter_map(Preview::path)
        .map(ToString::to_string)
        .collect()
}

/// An entry of `kind` at `path`.
pub(super) fn entry(path: &str, kind: DirEntryKind) -> DirEntry {
    DirEntry {
        path: RepoPath::parse(path).unwrap(),
        kind,
        ignored: false,
        large: false,
    }
}

/// A root of a folder `a`, which holds twenty files, then thirty files,
/// `f00.rs` to `f29.rs`.
fn thirty_files() -> Vec<DirListing> {
    let root = std::iter::once(entry("a", DirEntryKind::Directory))
        .chain((0..30).map(|n| entry(&format!("f{n:02}.rs"), DirEntryKind::File)))
        .collect();
    let folder = (0..20)
        .map(|n| entry(&format!("a/x{n:02}.rs"), DirEntryKind::File))
        .collect();
    vec![
        DirListing {
            dir: None,
            entries: root,
            more: 0,
        },
        DirListing {
            dir: Some(RepoPath::parse("a").unwrap()),
            entries: folder,
            more: 0,
        },
    ]
}

/// The review side of an offline app, with `listings` received, and the
/// previews it opens from now on.
pub(super) fn listed(
    listings: Vec<DirListing>,
    cx: &mut TestAppContext,
) -> (Entity<ReviewState>, Seen) {
    cx.update(gpui_component::init);
    let (_, review) = offline(cx);
    review.update(cx, |review, cx| {
        for listing in listings {
            review.receive_listing(workspace_id(1), listing, 0, cx);
        }
    });
    let seen = opened(&review, cx);
    (review, seen)
}

/// The review side, the previews it opens, and its window.
pub(super) type Shown<'a> = (Entity<ReviewState>, Seen, &'a mut VisualTestContext);

/// A window showing the All files tab over the fixture's root.
pub(super) fn all_files(cx: &mut TestAppContext) -> Shown<'_> {
    let (review, seen) = listed(fixtures::listings(), cx);
    let shown = review.clone();
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let files = cx.new(|cx| FilesTab::new(shown, cx));
        gpui::base::Root::new(files, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (review, seen, cx)
}

/// A window `SHORT` tall showing the All files tab over a closed folder
/// `a` and thirty files.
pub(super) fn short_files(cx: &mut TestAppContext) -> Shown<'_> {
    let (review, seen, _, cx) = short_files_beside(cx);
    (review, seen, cx)
}

/// `short_files`, and the handle of another place the keyboard can go.
pub(super) fn short_files_beside(
    cx: &mut TestAppContext,
) -> (
    Entity<ReviewState>,
    Seen,
    FocusHandle,
    &mut VisualTestContext,
) {
    let (review, seen) = listed(thirty_files(), cx);
    let other = cx.update(|cx| cx.focus_handle());
    let (shown, beside) = (review.clone(), other.clone());
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let tab = cx.new(|cx| FilesTab::new(shown, cx));
        let short = cx.new(|_| Short { tab, other: beside });
        gpui::base::Root::new(short, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (review, seen, other, cx)
}

/// Opens or closes the folder at `dir` in the shown tree, as a click does.
pub(super) fn toggle(review: &Entity<ReviewState>, dir: &str, cx: &mut VisualTestContext) {
    let dir = RepoPath::parse(dir).unwrap();
    review.update(cx, |review, cx| {
        review.update_view(
            workspace_id(1),
            |view| {
                view.tree.toggle(&dir);
            },
            cx,
        );
    });
    draw(cx);
}

/// Whether the folder at `dir` is open in the shown tree.
pub(super) fn open(review: &Entity<ReviewState>, dir: &str, cx: &mut VisualTestContext) -> bool {
    review.read_with(cx, |review, _| {
        review.view().tree.rows().iter().any(|row| {
            matches!(row, FileRow::Entry { entry, open: true, .. } if entry.path.as_str() == dir)
        })
    })
}

/// Turns the wheel by `dy` over `at`: the list scrolls down when negative.
pub(super) fn wheel(at: gpui::Point<gpui::Pixels>, dy: f32, cx: &mut VisualTestContext) {
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    ensemblr_ui::probe::clear();
    draw(cx);
}

/// Presses and lets go of Enter: GPUI clicks a focused row on the release,
/// which `simulate_keystrokes` doesn't send.
pub(super) fn enter(cx: &mut VisualTestContext) {
    cx.simulate_keystrokes("enter");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("enter").unwrap(),
    });
    draw(cx);
}

/// A window showing the Changes tab over the fixture's list, a conflict
/// first under its own heading.
pub(super) fn changes(cx: &mut TestAppContext) -> (Seen, &mut VisualTestContext) {
    let (review, seen) = listed(Vec::new(), cx);
    review.update(cx, |review, cx| {
        review.receive_changes(fixtures::changes(), cx);
    });
    let (_, cx) = cx.add_window_view(move |window, cx| {
        let changes = cx.new(|cx| ChangesTab::new(review, cx));
        gpui::base::Root::new(changes, window, cx)
    });
    cx.update(|window, _| window.activate_window());
    draw(cx);
    (seen, cx)
}

#[gpui::test]
fn arrows_in_all_files_open_each_file_they_land_on_and_stop_on_a_folder(cx: &mut TestAppContext) {
    let (_, seen, cx) = all_files(cx);
    click("file-Cargo.toml", cx);
    assert_eq!(paths(&seen), ["Cargo.toml"]);
    assert!(cx.debug_bounds(RING).is_none(), "a click shows no ring");

    press("down", cx);
    assert_eq!(paths(&seen), ["Cargo.toml", "README.md"]);
    assert!(ring_on("file-README.md", cx), "the keyboard moved on");

    press("up", cx);
    press("up", cx);
    assert_eq!(
        paths(&seen),
        ["Cargo.toml", "README.md", "Cargo.toml", "Cargo.lock"]
    );

    press("up", cx);
    assert!(ring_on("file-target", cx), "the keyboard stops on a folder");
    assert_eq!(paths(&seen).len(), 4, "a folder opens no preview");
}

#[gpui::test]
fn a_held_arrow_passes_on_and_the_last_row_keeps_the_keyboard(cx: &mut TestAppContext) {
    let (_, seen, cx) = all_files(cx);
    click("file-README.md", cx);
    press("shift-down", cx);
    assert_eq!(paths(&seen), ["README.md"], "shift-down moved nothing");

    press("down", cx);
    press("down", cx);
    assert_eq!(paths(&seen), ["README.md", "justfile"], "the end held");
    assert!(ring_on("file-justfile", cx));
}

#[gpui::test]
fn a_folder_click_takes_the_keyboard_only_from_the_list(cx: &mut TestAppContext) {
    let (_, seen, cx) = all_files(cx);
    click("file-assets", cx);
    press("up", cx);
    assert!(
        cx.debug_bounds(RING).is_none(),
        "the click left the keyboard where it was"
    );

    click("file-Cargo.toml", cx);
    click("file-docs", cx);
    press("up", cx);
    assert!(
        ring_on("file-assets", cx),
        "from a row, the click moved the keyboard to the folder"
    );
    assert_eq!(paths(&seen), ["Cargo.toml"]);
}

#[gpui::test]
fn a_press_let_go_off_its_row_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let (_, seen, cx) = all_files(cx);
    let pressed = row("file-Cargo.toml").center();
    cx.simulate_mouse_down(pressed, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(
        point(pressed.x, pressed.y + px(600.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    draw(cx);
    press("down", cx);
    assert!(paths(&seen).is_empty(), "nothing opened");
    assert!(cx.debug_bounds(RING).is_none(), "no row took the keyboard");
}

#[gpui::test]
fn arrows_reach_rows_the_list_had_not_drawn(cx: &mut TestAppContext) {
    let (_, seen, cx) = short_files(cx);
    click("file-f05.rs", cx);
    for _ in 0..4 {
        press("down", cx);
    }
    assert_eq!(
        paths(&seen),
        ["f05.rs", "f06.rs", "f07.rs", "f08.rs", "f09.rs"]
    );
    assert!(ring_on("file-f09.rs", cx), "the list scrolled to the row");
}

#[gpui::test]
fn after_a_scroll_the_arrows_go_on_from_the_row_scrolled_away(cx: &mut TestAppContext) {
    let (_, seen, cx) = short_files(cx);
    let clicked = row("file-f01.rs");
    click("file-f01.rs", cx);
    wheel(clicked.center(), -400., cx);
    assert!(
        ensemblr_ui::probe::bounds("file-f01.rs").is_none(),
        "the clicked row scrolled out of the drawn rows"
    );

    press("down", cx);
    assert_eq!(paths(&seen), ["f01.rs", "f02.rs"]);
    assert!(ring_on("file-f02.rs", cx), "the list scrolled back to it");
}

#[gpui::test]
fn rows_pushing_the_keyboards_row_out_of_view_keep_the_arrows_going(cx: &mut TestAppContext) {
    let (review, seen, cx) = short_files(cx);
    click("file-f02.rs", cx);
    ensemblr_ui::probe::clear();
    toggle(&review, "a", cx);
    assert!(
        ensemblr_ui::probe::bounds("file-f02.rs").is_none(),
        "a's twenty files pushed the row out of the drawn rows, with no scroll"
    );

    press("down", cx);
    assert_eq!(paths(&seen), ["f02.rs", "f03.rs"]);
    assert!(ring_on("file-f03.rs", cx));
}

#[gpui::test]
fn a_move_away_in_the_update_that_pushes_the_row_out_stands(cx: &mut TestAppContext) {
    let (review, seen, other, cx) = short_files_beside(cx);
    click("file-f02.rs", cx);
    let dir = RepoPath::parse("a").unwrap();
    cx.update(|window, cx| {
        window.focus(&other, cx);
        review.update(cx, |review, cx| {
            review.update_view(
                workspace_id(1),
                |view| {
                    view.tree.toggle(&dir);
                },
                cx,
            );
        });
    });
    draw(cx);
    assert!(
        cx.update(|window, _| other.is_focused(window)),
        "the list took the keyboard back from where the user sent it"
    );
    press("down", cx);
    assert_eq!(paths(&seen), ["f02.rs"], "the arrow went elsewhere");
}

#[gpui::test]
fn a_wheel_that_leaves_the_row_drawn_leaves_it_the_keyboard(cx: &mut TestAppContext) {
    let (review, _, cx) = all_files(cx);
    click("file-Cargo.lock", cx);
    press("up", cx);
    assert!(ring_on("file-target", cx));

    wheel(row("file-target").center(), -10., cx);
    enter(cx);
    assert!(open(&review, "target", cx), "Enter still opened the folder");
}

#[gpui::test]
fn arrows_in_changes_open_each_diff_and_pass_the_headings(cx: &mut TestAppContext) {
    let (seen, cx) = changes(cx);
    click("change-README.md", cx);
    assert_eq!(paths(&seen), ["README.md"]);

    press("up", cx);
    assert_eq!(paths(&seen), ["README.md", "src/merge.rs"]);
    assert!(ring_on("change-merge.rs", cx), "up passed the heading");

    press("up", cx);
    assert_eq!(paths(&seen).len(), 2, "nothing above the first file");
    assert!(ring_on("change-merge.rs", cx));

    press("down", cx);
    assert_eq!(paths(&seen), ["README.md", "src/merge.rs", "README.md"]);
}

#[gpui::test]
fn show_all_files_gives_the_keyboard_to_the_preview_file_offscreen(cx: &mut TestAppContext) {
    use super::super::commands;
    use crate::command::review::ReviewCommand;

    let (review, seen, cx) = short_files(cx);
    cx.update(|window, cx| {
        review.update(cx, |review, cx| {
            review.set_front(
                Some(Preview::File {
                    worktree: None,
                    workspace: workspace_id(1),
                    file: ensemblr_client::FileRef::Workspace {
                        path: RepoPath::parse("f28.rs").unwrap(),
                    },
                }),
                cx,
            );
        });
        commands::run(ReviewCommand::ShowAllFiles, &review, window, cx);
    });
    draw(cx);

    assert_eq!(paths(&seen), [] as [String; 0]);
    press("down", cx);
    assert_eq!(paths(&seen), ["f29.rs"]);
    assert!(ring_on("file-f29.rs", cx));
}

/// The live handlers and views a Workspace uses for review.
struct ReviewWindow {
    focus: FocusHandle,
    review: Entity<ReviewState>,
    chat: Entity<crate::ui::chat::view::ChatTabsView>,
    panel: Entity<crate::ui::review::right_panel::RightPanel>,
}

impl Render for ReviewWindow {
    /// Lays out the chat and panel with their common review commands.
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        use ensemblr_ui::focus::TabStops as _;

        let ctx = &crate::command::tests::contexts()[3].1;
        let root = div()
            .size_full()
            .flex()
            .tab_stops()
            .track_focus(&self.focus);
        super::super::commands::attach(root, ctx, &self.review)
            .child(div().flex_1().min_w_0().child(self.chat.clone()))
            .child(div().w(px(400.)).child(self.panel.clone()))
    }
}

/// A Workspace window with the real command bindings, companion panels,
/// and the same fixture changes and files they show in their isolated tests.
fn review_window(cx: &mut TestAppContext) -> (Entity<ReviewWindow>, &mut VisualTestContext) {
    use crate::ui::chat::view::ChatTabsView;
    use crate::ui::review::right_panel::RightPanel;

    cx.update(gpui_component::init);
    cx.update(crate::command::keys::bind);
    cx.update(ensemblr_ui::focus::bind_keys);
    let (app, review) = offline(cx);
    review.update(cx, |review, cx| {
        review.receive_changes(fixtures::changes(), cx);
        for listing in fixtures::listings() {
            review.receive_listing(workspace_id(1), listing, 0, cx);
        }
    });
    let (root, cx) = cx.add_window_view(move |window, cx| {
        let layout = review.read(cx).layout().unwrap().clone();
        let chat = cx.new(|cx| ChatTabsView::new(app, &layout, cx));
        chat.update(cx, |chat, cx| chat.follow_review(review.clone(), cx));
        let panel = cx.new(|cx| RightPanel::new(review.clone(), chat.clone(), cx));
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let root = cx.new(|_| ReviewWindow {
            focus,
            review,
            chat,
            panel,
        });
        gpui::base::Root::new(root, window, cx)
    });
    let root = cx.update(|window, cx| {
        window.activate_window();
        root.read(cx)
            .view()
            .clone()
            .downcast::<ReviewWindow>()
            .unwrap()
    });
    draw(cx);
    (root, cx)
}

#[gpui::test]
fn show_changes_shortcut_skips_the_heading_and_takes_the_first_file(cx: &mut TestAppContext) {
    let (_, cx) = review_window(cx);
    press("secondary-shift-g", cx);
    assert!(ring_on("change-merge.rs", cx));
    press("down", cx);
    assert!(ring_on("change-README.md", cx));
}

#[gpui::test]
fn right_panel_tabs_are_selectable_with_space_and_enter(cx: &mut TestAppContext) {
    use crate::model::review::PanelTab;

    let (root, cx) = review_window(cx);
    let review = cx.update(|_, cx| root.read(cx).review.clone());
    press("secondary-shift-e", cx);
    assert!(ring_on("file-.github", cx));
    press("shift-tab shift-tab shift-tab", cx);
    assert_eq!(
        review.read_with(cx, |review, _| review.view().tab),
        PanelTab::AllFiles
    );
    enter(cx);
    assert_eq!(
        review.read_with(cx, |review, _| review.view().tab),
        PanelTab::Changes
    );
    press("shift-tab", cx);
    cx.simulate_keystrokes("space");
    cx.simulate_event(KeyUpEvent {
        keystroke: Keystroke::parse("space").unwrap(),
    });
    draw(cx);
    assert_eq!(
        review.read_with(cx, |review, _| review.view().tab),
        PanelTab::AllFiles
    );
}

/// The shown document's path and whether its surface has the keyboard.
fn focused_diff(root: &Entity<ReviewWindow>, cx: &mut VisualTestContext) -> (String, bool) {
    cx.update(|window, cx| {
        let chat = root.read(cx).chat.read(cx);
        let doc = chat.surface().unwrap().read(cx).doc().read(cx);
        (doc.title(), doc.focus().is_focused(window))
    })
}

#[gpui::test]
fn changed_file_keys_follow_the_visible_order_and_keep_the_diff_focused(cx: &mut TestAppContext) {
    use ensemblr_core::review::DiffSource;

    use crate::model::review::changes::Grouping;

    let (root, cx) = review_window(cx);
    cx.update(|_, cx| {
        root.read(cx).review.clone().update(cx, |review, cx| {
            review.update_view(
                workspace_id(1),
                |view| {
                    view.grouping = Grouping::Folders;
                    view.collapsed.insert(RepoPath::parse("notes").unwrap());
                },
                cx,
            );
            review.open(
                Preview::Diff {
                    worktree: None,
                    workspace: workspace_id(1),
                    source: DiffSource::AllChanges,
                    path: RepoPath::parse("assets/icon.png").unwrap(),
                },
                cx,
            );
        });
    });
    draw(cx);
    cx.update(|window, cx| {
        let chat = root.read(cx).chat.read(cx);
        let focus = chat
            .surface()
            .unwrap()
            .read(cx)
            .doc()
            .read(cx)
            .focus()
            .clone();
        window.focus(&focus, cx);
    });
    draw(cx);

    press("alt-f7", cx);
    assert_eq!(
        focused_diff(&root, cx),
        ("src/legacy/old_diff.rs".into(), true)
    );
    press("alt-f7", cx);
    assert_eq!(focused_diff(&root, cx), ("src/model/rows.rs".into(), true));
    press("alt-shift-f7", cx);
    assert_eq!(
        focused_diff(&root, cx),
        ("src/legacy/old_diff.rs".into(), true)
    );
    press("alt-shift-f7", cx);
    assert_eq!(focused_diff(&root, cx), ("assets/icon.png".into(), true));
    press("alt-shift-f7", cx);
    assert_eq!(focused_diff(&root, cx), ("src/merge.rs".into(), true));
    press("alt-shift-f7", cx);
    assert_eq!(focused_diff(&root, cx), ("src/merge.rs".into(), true));
}
