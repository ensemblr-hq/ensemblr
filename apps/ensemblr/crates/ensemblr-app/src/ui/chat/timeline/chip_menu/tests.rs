//! The file chip's menu: which rows it has for a file, and what a right click
//! on each kind of chip opens and does in a Main window.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use ensemblr_client::settings::{OpenTarget, OpenTargets};
use ensemblr_client::{FileRef, SessionState, SessionSummary};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::Token;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_core::{EnvironmentId, HarnessId, RepoPath, WorktreeId};
use ensemblr_ui::title_bar::Chrome;
use gpui::base::{Root, TextSelection};
use gpui::{
    AppContext as _, Bounds, Entity, Modifiers, MouseButton, Pixels, Point, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, point, px, size,
};

use super::{file_of, reach};
use crate::command::chat::ChatTabCommand;
use crate::command::review::ReviewCommand;
use crate::model::chat::TabKey;
use crate::model::chat::echo::{EchoState, new_prompt_id};
use crate::model::chat::previews::{PreviewTab, label};
use crate::model::chat::timeline::Row;
use crate::model::workspaces::Everything;
use crate::model::workspaces::testing::{project, workspace, workspace_id};
use crate::state::app::AppState;
use crate::state::chat::composer::ComposerEvent;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::Layout;
use crate::state::open_in::remote_tests::target;
use crate::state::prefs::Prefs;
use crate::state::review::Preview;
use crate::ui::main_window::MainWindow;
use crate::ui::review::menus::{file_commands, item_label};
use crate::ui::snapshots::chat::chips::sub_agents;
use crate::ui::snapshots::chat::fixtures;
use crate::ui::snapshots::chat::timeline::app;
use crate::ui::snapshots::fixtures::SELECTED;

/// The Child worktree of the cases that run in one.
fn child() -> (WorktreeId, &'static Path) {
    let id = WorktreeId::from_uuid(uuid::Uuid::from_u128(7));
    (id, Path::new("/work/child"))
}

/// What the menu of the chip for `path`, a `folder` or a file, is built from,
/// in a chat that runs in the root at `/work/root` or in `child`. Returns its
/// commands' labels, `Open in` above Copy Path where there is a path for it,
/// and what Copy Path copies.
fn menu(
    path: &str,
    folder: bool,
    child: Option<(WorktreeId, &Path)>,
) -> (Vec<&'static str>, String) {
    let root = Path::new("/work/root");
    let file = file_of(workspace_id(1), Path::new(path), root, child);
    let (attaches, open_in) = reach(&file);
    let rows = file_commands(folder, attaches)
        .into_iter()
        .flat_map(|command| {
            let above = command == ReviewCommand::CopyPath && open_in.is_some();
            let above = above.then(|| crate::strings::open_in::OPEN_IN.get());
            above.into_iter().chain([item_label(command, false)])
        })
        .collect();
    (rows, label(&file).1)
}

#[test]
fn a_file_of_the_workspace_has_every_row_of_all_files() {
    let every = [
        "Open File",
        "Keep Open",
        "Attach to Chat",
        "Open in",
        "Copy Path",
    ];
    for (path, child, named) in [
        ("src/a.rs", None, "src/a.rs"),
        ("~/a.rs", None, "~/a.rs"),
        ("/work/root/src/a.rs", None, "src/a.rs"),
        ("/work/root/src/a.rs", Some(child()), "src/a.rs"),
    ] {
        let (rows, copied) = menu(path, false, child);
        assert_eq!(rows, every, "{path}");
        assert_eq!(copied, named, "{path}");
    }
}

#[test]
fn a_file_outside_the_workspace_has_no_open_in_and_copies_its_full_path() {
    for child in [None, Some(child())] {
        let (rows, copied) = menu("/data/trace.bin", false, child);
        assert_eq!(
            rows,
            ["Open File", "Keep Open", "Attach to Chat", "Copy Path"]
        );
        assert_eq!(copied, "/data/trace.bin");
    }
}

#[test]
fn a_file_of_a_child_worktree_has_no_attach_and_no_open_in() {
    for path in ["src/a.rs", "/work/child/src/a.rs"] {
        let (rows, copied) = menu(path, false, Some(child()));
        assert_eq!(rows, ["Open File", "Keep Open", "Copy Path"], "{path}");
        assert_eq!(copied, "src/a.rs", "{path}");
    }
}

#[test]
fn a_folder_has_no_open_and_no_keep_open() {
    let rows = |path, child| menu(path, true, child).0;
    assert_eq!(
        rows("src", None),
        ["Attach to Chat", "Open in", "Copy Path"]
    );
    assert_eq!(rows("/data", None), ["Attach to Chat", "Copy Path"]);
    assert_eq!(rows("src", Some(child())), ["Copy Path"]);
}

/// The words of the test's prompt around its chip, `notes.md`.
const ASKED: &str = "Look at this one here notes.md and say why";

/// The prompt [`ASKED`] with a token of `kind` over its `notes.md`, the file
/// at `path`, and `tray` under it.
fn prompt(kind: AttachmentKind, path: &str, tray: Vec<Attachment>) -> Row {
    let name = "notes.md";
    let start = ASKED.find(name).expect("the token");
    let at = |byte: usize| u32::try_from(byte).expect("a short prompt");
    let token = Token {
        range: at(start)..at(start + name.len()),
        attachment: file(kind, name, path),
    };
    fixtures::alone(fixtures::entry(
        1,
        1,
        EntryKind::UserPrompt {
            text: ASKED.to_owned(),
            steered: false,
            tokens: vec![token],
            tray,
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
            continued_by: None,
        },
    ))
}

/// The attachment of `kind` called `name` at `path`.
fn file(kind: AttachmentKind, name: &str, path: &str) -> Attachment {
    Attachment {
        kind,
        name: name.to_owned(),
        path: path.into(),
        bytes: 10,
        preview: None,
    }
}

/// A chat in a Main window, the names of what its composer was given, and
/// the lines its files were opened at.
struct Shown<'a> {
    app: Entity<AppState>,
    main: Entity<MainWindow>,
    attached: Rc<RefCell<Vec<String>>>,
    lines: Rc<RefCell<Vec<Option<u32>>>>,
    cx: &'a mut VisualTestContext,
}

/// The state with the fixtures' Session open in a Workspace that `Studio`,
/// another Machine reached over SSH, holds.
fn remote() -> AppState {
    let env = |n| EnvironmentId::from_uuid(uuid::Uuid::from_u128(n));
    let session = SessionSummary::new(
        fixtures::session(),
        workspace_id(REMOTE),
        HarnessId::ClaudeCode,
        None,
        SessionState::Idle,
    );
    let mut app = AppState::offline()
        .with_own_environment(env(1))
        .with_ready_environment(
            env(2),
            "Studio",
            Everything {
                projects: vec![project(REMOTE, "p")],
                workspaces: vec![workspace(REMOTE, REMOTE, "w")],
                sessions: vec![session],
                ..Everything::default()
            },
        )
        .selecting(workspace_id(REMOTE));
    app.chat_mut()
        .workspaces
        .entry(workspace_id(REMOTE))
        .or_default()
        .active = Some(TabKey::Session(fixtures::session()));
    app
}

/// The Workspace of [`remote`].
const REMOTE: u128 = 101;

impl<'a> Shown<'a> {
    /// Opens a Main window in `cx` whose chat shows `asked` and `answer`,
    /// where `src/a.rs:40` is a file, its Workspace's worktree at `/work`.
    fn open(asked: Row, answer: &str, cx: &'a mut TestAppContext) -> Self {
        let rows = vec![asked, fixtures::text(2, 1, answer)];
        Self::over(app(SessionState::Idle), rows, Vec::new(), cx)
    }

    /// Opens the window of [`Self::open`] in `cx` over `app`, its chat showing
    /// `rows` and Open in offering `targets`, when there are any.
    fn over(
        app: AppState,
        rows: Vec<Row>,
        targets: Vec<OpenTarget>,
        cx: &'a mut TestAppContext,
    ) -> Self {
        cx.update(gpui_component::init);
        cx.update(ensemblr_ui::theme::init);
        let app = cx.new(|_| app);
        app.update(cx, |app, cx| {
            let workspace = app.selected().expect("a Workspace");
            app.place_worktree(workspace, "/work".into(), cx);
        });
        if !targets.is_empty() {
            cx.update(|cx| {
                Prefs::offline(&app, cx);
                let open_in = Prefs::get(cx).expect("the prefs").open_in.clone();
                let primary = None;
                let found = OpenTargets { targets, primary };
                open_in.update(cx, |open_in, cx| open_in.receive(found, cx));
            });
        }
        let state = app.clone();
        let layout = cx.new(|_| Layout::in_memory());
        let made: Rc<RefCell<Option<Entity<MainWindow>>>> = Rc::default();
        let kept = Rc::clone(&made);
        let (_, cx) = cx.add_window_view(move |window, cx| {
            let chrome = Chrome::of(window);
            let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
            *kept.borrow_mut() = Some(main.clone());
            Root::new(main, window, cx)
        });
        let main = made.borrow_mut().take().expect("the Main window");
        let cited = [("src/a.rs:40".to_owned(), "/work/src/a.rs".into())];
        let attached: Rc<RefCell<Vec<String>>> = Rc::default();
        let given = Rc::clone(&attached);
        let lines: Rc<RefCell<Vec<Option<u32>>>> = Rc::default();
        let opened = Rc::clone(&lines);
        cx.update(|window, cx| {
            let detail = Some(fixtures::idle_detail());
            let timeline = cx.new(|_| {
                SessionTimeline::with_rows(fixtures::session(), rows, Vec::new(), detail)
                    .with_paths(TimelineSeq(2), cited)
            });
            let chat = main.read(cx).chat().clone();
            let tabs = chat.read(cx).current().cloned().expect("the tabs");
            tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx));
            chat.update(cx, |chat, cx| chat.build_views(window, cx));
            if let Some(composer) = chat.read(cx).composer_state(cx) {
                cx.subscribe(&composer, move |_, event: &ComposerEvent, _| {
                    if let ComposerEvent::Token { token, .. } = event {
                        given.borrow_mut().push(token.text().to_string());
                    }
                })
                .detach();
            }
            let review = main.read(cx).review().clone();
            cx.subscribe(&review, move |review, preview: &Preview, cx| {
                let line = review.update(cx, |review, _| review.take_reveal(preview));
                opened.borrow_mut().push(line);
            })
            .detach();
        });
        let mut shown = Self {
            app: state,
            main,
            attached,
            lines,
            cx,
        };
        shown.settle();
        shown
    }

    /// Draws the window until nothing is left to run.
    fn settle(&mut self) {
        for _ in 0..4 {
            self.cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            self.cx.run_until_parked();
        }
    }

    /// Runs `command` on the chat's tabs, as its key would.
    fn run(&mut self, command: ChatTabCommand) {
        let chat = self.main.read_with(self.cx, |main, _| main.chat().clone());
        crate::ui::chat::view::tests::run(&chat, command, self.cx);
        self.settle();
    }

    /// The path the `n`th row of the menu at the answer's chip copies; `None`
    /// when that row isn't Copy Path.
    fn copied_by(&mut self, n: usize) -> Option<String> {
        self.pick(chip("answer-path-chip"), &row(n));
        self.copied()
    }

    /// Clicks at `at`.
    fn click(&mut self, at: Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::default());
        self.settle();
    }

    /// Right-clicks at `at` and presses `keys` in the menu that opens.
    fn pick(&mut self, at: Point<Pixels>, keys: &str) {
        let none = Modifiers::default();
        self.cx.simulate_mouse_move(at, None, none);
        self.cx.simulate_mouse_down(at, MouseButton::Right, none);
        self.cx.simulate_mouse_up(at, MouseButton::Right, none);
        self.settle();
        self.cx.simulate_keystrokes(keys);
        self.settle();
    }

    /// Right-clicks the chip probed as `name` and leaves its menu open. Returns
    /// where the chip and the menu drew.
    fn hang(&mut self, name: &str) -> (Bounds<Pixels>, Bounds<Pixels>) {
        ensemblr_ui::probe::clear();
        self.settle();
        self.pick(chip(name), "");
        let drew = |name| ensemblr_ui::probe::bounds(name).unwrap_or_else(|| panic!("no {name}"));
        (drew(name), drew("open-menu"))
    }

    /// Whether a chip's menu is open in the chat.
    fn hanging(&mut self) -> bool {
        self.main.read_with(self.cx, |main, cx| {
            let view = main.chat().read(cx).timeline_view().expect("the timeline");
            view.read(cx).chip_menu.is_some()
        })
    }

    /// Presses `keys`.
    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.settle();
    }

    /// Turns the wheel by `up` over the transcript of a small window.
    fn wheel(&mut self, up: f32) {
        self.cx.simulate_event(ScrollEvent {
            position: point(px(600.), px(250.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(up))),
            ..ScrollEvent::default()
        });
        self.settle();
    }

    /// Makes the window as small as it gets.
    fn shrink(&mut self) {
        self.cx.simulate_resize(size(px(960.), px(600.)));
        self.settle();
    }

    /// The chat's preview tabs.
    fn previews(&mut self) -> Vec<PreviewTab> {
        let main = self.main.clone();
        self.cx.update(|_, cx| {
            let chat = main.read(cx).chat().read(cx);
            let tabs = chat.current().expect("the tabs").read(cx);
            tabs.previews().tabs().to_vec()
        })
    }

    /// The text selected in the window.
    fn selected(&mut self) -> String {
        self.cx.update(TextSelection::selected_text)
    }

    /// The clipboard's text.
    fn copied(&mut self) -> Option<String> {
        self.cx
            .update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
    }
}

/// The middle of the chip probed as `name`.
fn chip(name: &str) -> Point<Pixels> {
    ensemblr_ui::probe::bounds(name)
        .unwrap_or_else(|| panic!("no {name}"))
        .center()
}

/// The preview of the worktree's file at `path`.
fn previewed(path: &str) -> Preview {
    Preview::File {
        workspace: workspace_id(SELECTED),
        worktree: None,
        file: FileRef::Workspace {
            path: RepoPath::parse(path).expect("a repo path"),
        },
    }
}

/// The keys that pick a menu's `n`th row.
fn row(n: usize) -> String {
    format!("{}enter", "down ".repeat(n))
}

#[gpui::test]
fn a_right_click_on_an_answers_chip_opens_the_files_menu(cx: &mut TestAppContext) {
    let asked = prompt(AttachmentKind::File, "docs/notes.md", Vec::new());
    let mut shown = Shown::open(asked, "It is in `src/a.rs:40` now.", cx);

    shown.pick(chip("answer-path-chip"), &row(1));
    let opened = shown.previews();
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].preview, previewed("src/a.rs"));
    assert!(!opened[0].kept, "Open File takes the preview tab");
    assert_eq!(*shown.lines.borrow(), [Some(40)]);
    assert_eq!(shown.selected(), "", "the text's menu opened too");
}

#[gpui::test]
fn a_chips_rows_attach_copy_and_keep_its_file(cx: &mut TestAppContext) {
    let asked = prompt(AttachmentKind::File, "docs/notes.md", Vec::new());
    let mut shown = Shown::open(asked, "It is in `src/a.rs:40` now.", cx);

    shown.pick(chip("answer-path-chip"), &row(3));
    assert_eq!(*shown.attached.borrow(), ["a.rs"]);
    shown.pick(chip("answer-path-chip"), "up enter");
    assert_eq!(shown.copied().as_deref(), Some("src/a.rs"));
    shown.pick(chip("answer-path-chip"), &row(2));
    let opened = shown.previews();
    assert_eq!(opened.len(), 1);
    assert!(opened[0].kept, "Keep Open opens a tab that stays");
}

#[gpui::test]
fn a_chip_in_a_table_cell_opens_the_files_menu(cx: &mut TestAppContext) {
    let asked = prompt(AttachmentKind::File, "docs/notes.md", Vec::new());
    let table = "| Where | Why |\n| --- | --- |\n| `src/a.rs:40` | the guard |";
    let mut shown = Shown::open(asked, table, cx);

    shown.pick(chip("answer-path-chip"), &row(1));
    assert_eq!(shown.previews()[0].preview, previewed("src/a.rs"));
    assert_eq!(*shown.lines.borrow(), [Some(40)]);
}

#[gpui::test]
fn a_right_click_on_a_prompts_chip_opens_the_files_menu(cx: &mut TestAppContext) {
    let pinned = ".context/attachments/ab/log.txt";
    let tray = vec![file(AttachmentKind::Text, "log.txt", pinned)];
    let asked = prompt(AttachmentKind::File, "docs/notes.md", tray);
    let mut shown = Shown::open(asked, "Done.", cx);

    shown.pick(chip("prompt-word-chip"), "up enter");
    assert_eq!(shown.copied().as_deref(), Some("docs/notes.md"));
    shown.pick(chip("prompt-file-chip"), "up enter");
    assert_eq!(shown.copied().as_deref(), Some(pinned));
    shown.pick(chip("prompt-word-chip"), &row(1));
    assert_eq!(shown.previews()[0].preview, previewed("docs/notes.md"));
}

#[gpui::test]
fn a_pending_prompts_chip_opens_the_files_menu(cx: &mut TestAppContext) {
    let mut app = app(SessionState::Idle);
    let echo = (new_prompt_id(), EchoState::Sending);
    let key = TabKey::Session(fixtures::session());
    let message = fixtures::echoed_message();
    let carried = message.tokens[0].attachment.path.display().to_string();
    let pinned = message.tray[0].path.display().to_string();
    app.chat_mut().echo(key, message, echo);
    let mut shown = Shown::over(app, fixtures::before_echo(), Vec::new(), cx);

    shown.pick(chip("prompt-word-chip"), "up enter");
    assert_eq!(shown.copied(), Some(carried));
    shown.pick(chip("prompt-file-chip"), "up enter");
    assert_eq!(shown.copied(), Some(pinned));
}

#[gpui::test]
fn the_first_prompt_of_a_draft_has_the_files_menu_before_its_session_exists(
    cx: &mut TestAppContext,
) {
    let mut shown = Shown::over(app(SessionState::Idle), Vec::new(), Vec::new(), cx);
    shown.run(ChatTabCommand::NewTab);
    let message = fixtures::echoed_message();
    let carried = message.tokens[0].attachment.path.display().to_string();
    let pinned = message.tray[0].path.display().to_string();
    let app = shown.app.clone();
    shown.cx.update(|_, cx| {
        app.update(cx, |app, cx| {
            let tabs = &app.chat().workspaces[&workspace_id(SELECTED)];
            let key = tabs.active.expect("the draft tab");
            assert!(matches!(key, TabKey::Draft(_)), "{key:?}");
            let echo = (new_prompt_id(), EchoState::Failed("offline".to_owned()));
            app.chat_mut().echo(key, message, echo);
            cx.notify();
        });
    });
    shown.settle();

    shown.pick(chip("prompt-word-chip"), "up enter");
    assert_eq!(shown.copied(), Some(carried));
    shown.pick(chip("prompt-file-chip"), "up enter");
    assert_eq!(shown.copied(), Some(pinned));
}

#[gpui::test]
fn a_chips_menu_opens_under_it_and_never_covers_it(cx: &mut TestAppContext) {
    let pinned = ".context/attachments/ab/log.txt";
    let tray = vec![file(AttachmentKind::Text, "log.txt", pinned)];
    let asked = prompt(AttachmentKind::File, "docs/notes.md", tray);
    let mut shown = Shown::open(asked, "It is in `src/a.rs:40` now.", cx);

    for name in ["answer-path-chip", "prompt-word-chip", "prompt-file-chip"] {
        let (chip, menu) = shown.hang(name);
        let off = menu.origin - chip.bottom_left();
        assert!(
            off.x.abs() <= px(1.) && off.y.abs() <= px(1.),
            "{name}: {off:?}"
        );
        shown.press("escape");
    }
}

/// An answer long enough to scroll, which cites `src/a.rs:40` in its last
/// line.
fn long() -> Vec<Row> {
    let answer = "Some words.\n\n".repeat(40) + "It is in `src/a.rs:40` now.";
    vec![fixtures::text(2, 1, &answer)]
}

#[gpui::test]
fn a_menu_with_no_room_under_its_chip_opens_over_it(cx: &mut TestAppContext) {
    let targets = vec![target("kate.desktop", false)];
    let mut shown = Shown::over(sub_agents(), long(), targets, cx);
    shown.shrink();

    let mut over = 0;
    for _ in 0..8 {
        let (chip, menu) = shown.hang("answer-path-chip");
        let above = menu.bottom() <= chip.top() + px(1.);
        let below = menu.top() >= chip.bottom() - px(1.);
        assert!(above || below, "{menu:?} covers {chip:?}");
        over += usize::from(above);
        shown.press("escape");
        shown.wheel(6.);
    }
    assert!(over > 0, "no chip was near the bottom");
}

#[gpui::test]
fn the_wheel_leaves_the_transcript_put_under_an_open_menu(cx: &mut TestAppContext) {
    let mut shown = Shown::over(app(SessionState::Idle), long(), Vec::new(), cx);
    shown.shrink();

    let (at, _) = shown.hang("answer-path-chip");
    shown.wheel(20.);
    assert!(shown.hanging());
    assert_eq!(chip("answer-path-chip"), at.center());
    shown.press("escape");
    shown.wheel(20.);
    assert_ne!(chip("answer-path-chip"), at.center());
}

#[gpui::test]
fn a_key_that_moves_the_transcript_closes_the_menu(cx: &mut TestAppContext) {
    let mut shown = Shown::over(app(SessionState::Idle), long(), Vec::new(), cx);
    shown.shrink();
    shown.cx.update(|window, cx| {
        window.activate_window();
        crate::command::keys::bind(cx);
    });
    shown.hang("answer-path-chip");
    shown.press("escape");
    let back = shown.cx.update(|window, cx| window.focused(cx));

    for key in ["pageup", "home", "end"] {
        shown.run(ChatTabCommand::JumpToLatest);
        shown.hang("answer-path-chip");
        assert!(shown.hanging());
        shown.press(key);
        assert!(!shown.hanging(), "{key}");
        let focused = shown.cx.update(|window, cx| window.focused(cx));
        assert_eq!(focused, back, "{key} lost the keyboard");
    }
}

#[gpui::test]
fn a_second_right_click_gives_the_keyboard_back_as_the_first_does(cx: &mut TestAppContext) {
    let tray = vec![file(AttachmentKind::Text, "log.txt", "docs/log.txt")];
    let asked = prompt(AttachmentKind::File, "docs/notes.md", tray);
    let mut shown = Shown::open(asked, "Done.", cx);
    let mut after = |clicks: usize| {
        for _ in 0..clicks {
            shown.hang("prompt-file-chip");
        }
        shown.press("escape");
        shown.cx.update(|window, cx| window.focused(cx))
    };

    let once = after(1);
    assert!(once.is_some());
    assert_eq!(after(2), once);
}

#[gpui::test]
fn a_preview_in_front_closes_the_menu_for_good(cx: &mut TestAppContext) {
    let mut shown = Shown::over(app(SessionState::Idle), cited(), Vec::new(), cx);
    shown.click(chip("answer-path-chip"));
    shown.run(ChatTabCommand::GoToTab(1));

    shown.hang("answer-path-chip");
    let main = shown.main.clone();
    shown.cx.update(|_, cx| {
        let tabs = main.read(cx).chat().read(cx).current().cloned();
        tabs.expect("the tabs")
            .update(cx, |tabs, cx| tabs.show_preview(0, cx));
    });
    shown.settle();
    shown.run(ChatTabCommand::GoToTab(1));
    ensemblr_ui::probe::clear();
    shown.settle();
    assert!(ensemblr_ui::probe::bounds("answer-path-chip").is_some());
    assert_eq!(ensemblr_ui::probe::bounds("open-menu"), None);
}

#[gpui::test]
fn a_path_that_became_a_folder_has_a_folders_menu(cx: &mut TestAppContext) {
    let was = prompt(AttachmentKind::File, "docs", Vec::new());
    let is = prompt(AttachmentKind::Folder, "docs", Vec::new());
    let mut shown = Shown::over(app(SessionState::Idle), vec![was, is], Vec::new(), cx);

    shown.pick(chip("prompt-word-chip"), &row(1));
    assert_eq!(*shown.attached.borrow(), ["docs"]);
    assert_eq!(shown.previews(), []);
}

/// The answer that cites `src/a.rs:40`, alone in its chat.
fn cited() -> Vec<Row> {
    vec![fixtures::text(2, 1, "It is in `src/a.rs:40` now.")]
}

#[gpui::test]
fn open_in_sits_above_copy_path_for_a_workspace_here(cx: &mut TestAppContext) {
    let targets = vec![target("kate.desktop", false)];
    let mut shown = Shown::over(app(SessionState::Idle), cited(), targets, cx);
    assert_eq!(shown.copied_by(5).as_deref(), Some("src/a.rs"));
}

#[gpui::test]
fn a_remote_workspaces_chip_has_open_in_with_an_editor_that_opens_over_ssh(
    cx: &mut TestAppContext,
) {
    let targets = vec![target("code.desktop", true), target("kate.desktop", false)];
    let mut shown = Shown::over(remote(), cited(), targets, cx);
    assert_eq!(shown.copied_by(5).as_deref(), Some("src/a.rs"));
}

#[gpui::test]
fn a_remote_workspaces_chip_has_no_open_in_without_such_an_editor(cx: &mut TestAppContext) {
    let targets = vec![target("kate.desktop", false)];
    let mut shown = Shown::over(remote(), cited(), targets, cx);
    assert_eq!(shown.copied_by(4).as_deref(), Some("src/a.rs"));
}

#[gpui::test]
fn a_folders_chip_attaches_and_never_opens(cx: &mut TestAppContext) {
    let asked = prompt(AttachmentKind::Folder, "docs", Vec::new());
    let mut shown = Shown::open(asked, "Done.", cx);

    shown.pick(chip("prompt-word-chip"), &row(1));
    assert_eq!(*shown.attached.borrow(), ["docs"]);
    assert_eq!(shown.previews(), []);
}

#[gpui::test]
fn a_sub_agents_chat_has_no_attach_as_it_has_no_composer(cx: &mut TestAppContext) {
    let mut shown = Shown::over(sub_agents(), cited(), Vec::new(), cx);

    shown.pick(chip("answer-path-chip"), &row(3));
    assert_eq!(shown.copied().as_deref(), Some("src/a.rs"));
}

#[gpui::test]
fn a_click_on_a_chip_with_a_menu_opens_its_file_as_before(cx: &mut TestAppContext) {
    let asked = prompt(AttachmentKind::File, "docs/notes.md", Vec::new());
    let mut shown = Shown::open(asked, "It is in `src/a.rs:40` now.", cx);
    let words = chip("prompt-word-chip");

    shown.click(chip("answer-path-chip"));
    assert_eq!(shown.previews()[0].preview, previewed("src/a.rs"));
    assert_eq!(*shown.lines.borrow(), [Some(40)]);
    shown.run(ChatTabCommand::GoToTab(1));
    shown.click(words);
    assert_eq!(shown.previews()[0].preview, previewed("docs/notes.md"));
}

#[gpui::test]
fn the_words_beside_a_chip_keep_the_texts_menu(cx: &mut TestAppContext) {
    let asked = prompt(AttachmentKind::File, "docs/notes.md", Vec::new());
    let mut shown = Shown::open(asked, "Done.", cx);
    let chip = ensemblr_ui::probe::bounds("prompt-word-chip").expect("the chip");

    shown.pick(point(chip.left() - px(20.), chip.center().y), &row(1));
    assert!(shown.selected().starts_with("Look at this one here"));
    assert_eq!(shown.previews(), []);
}

#[gpui::test]
fn a_chip_that_is_no_file_keeps_the_texts_menu(cx: &mut TestAppContext) {
    let page = "https://github.com/acme/app/pull/42";
    let asked = prompt(AttachmentKind::PullRequest, page, Vec::new());
    let mut shown = Shown::open(asked, "Done.", cx);

    shown.pick(chip("prompt-word-chip"), &row(1));
    assert!(shown.selected().starts_with("Look at this one here"));
    assert_eq!(shown.previews(), []);
}
