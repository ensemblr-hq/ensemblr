//! The Task's history in the states a person should look at: a finished
//! Task, its work folded and its Outputs previewed; the same Task with the
//! last turn's work and a text file's first lines opened; Claude's last
//! answer selected whole, with the button that copies it; the menu a right
//! click on a message opens; Claude at work on a turn; a message the
//! daemon refused, with what to do about it; and the finished Task with its
//! Outputs panel, its Work files folded under the Outputs.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use concierge_client::{
    Author, ClaudeOptions, Entry, EntryId, EntryKind, TaskState, TaskStatus, Update,
};
use concierge_core::{MachineId, OutputChange};
use gpui::{
    AppContext as _, Context, Entity, HeadlessAppContext, IntoElement, ParentElement as _, Render,
    Styled as _, Window, div, px, size,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};
use image::{Rgba, RgbaImage};

use super::{MACHINE, headless_app, projects, task_id, tasks};
use crate::state::dictation;
use crate::state::task::{Refused, TaskFeed, TaskModel};
use crate::ui::main_window::MainWindow;
use crate::ui::parts::now_ms;
use crate::ui::task_view::transcript_items;

/// What the history shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Both turns over: the work folded, the answers and Outputs in view.
    Done,
    /// The same, with the last turn's work and the write-up's first lines
    /// opened.
    Opened,
    /// The same as `Done`, with Claude's last answer selected whole, as
    /// Select All leaves it.
    Selected,
    /// Claude running a command in the last turn.
    Working,
    /// The same as `Done`, with a message after it that couldn't go out.
    Unsent,
    /// The same as `Done`, with the Outputs panel shown and the browser's
    /// snapshots and logs Claude kept folded under the Outputs.
    WorkFiles,
    /// Both turns over with no Outputs, so the last turn's folded work and
    /// its answer fit in view.
    Words,
    /// The same with the last turn's work opened: Claude's words between
    /// its calls keep their room from the rows.
    WordsOpened,
}

/// A bar chart in `colour`, `width` × `height`, as a picture a Task might
/// make.
fn chart(colour: [u8; 3], bars: &[u32], (width, height): (u32, u32)) -> RgbaImage {
    let slot = width / u32::try_from(bars.len()).unwrap();
    RgbaImage::from_fn(width, height, |x, y| {
        let bar = bars[usize::try_from(x / slot).unwrap()];
        let inside = x % slot > slot / 5 && x % slot < slot * 4 / 5;
        if inside && height - y < bar * height / 100 {
            Rgba([colour[0], colour[1], colour[2], 255])
        } else if y % 100 == 0 {
            Rgba([226, 228, 232, 255])
        } else {
            Rgba([248, 249, 251, 255])
        }
    })
}

/// The files the Task made, written into `directory`.
fn files(directory: &Path) -> Vec<PathBuf> {
    let paths: Vec<PathBuf> = [
        "whiteboard.png",
        "revenue.png",
        "costs.png",
        "margin.png",
        "march-summary.md",
        "totals.csv",
        "stand.stl",
        "receipt.png",
    ]
    .iter()
    .map(|name| directory.join(name))
    .collect();
    let pictures = [
        ([90, 90, 96], [30, 55, 40, 70, 45, 60]),
        ([232, 128, 52], [35, 48, 62, 58, 74, 88]),
        ([64, 120, 220], [70, 64, 58, 61, 52, 47]),
        ([60, 170, 110], [12, 22, 28, 25, 38, 44]),
    ];
    for (path, (colour, bars)) in paths.iter().zip(pictures) {
        chart(colour, &bars, (960, 600)).save(path).unwrap();
    }
    // Taller than its tile, so it has to be cropped to fit.
    chart([150, 90, 200], &[20, 45, 70, 95], (600, 900))
        .save(&paths[7])
        .unwrap();
    std::fs::write(
        &paths[4],
        "# March\n\nRevenue grew 14% on February.\n\n| Vendor | Amount |\n| --- | ---: |\n| ACME GmbH | €1,240.00 |\n",
    )
    .unwrap();
    std::fs::write(
        &paths[5],
        "month,revenue,costs,margin\njan,35200,21900,13300\nfeb,48100,22400,25700\nmar,54800,23100,31700\n",
    )
    .unwrap();
    std::fs::write(&paths[6], [0_u8; 2_048]).unwrap();
    paths
}

/// The snapshots and logs a browser Claude drove kept in `directory`, in a
/// hidden folder of their own, as Work files.
fn work_files(directory: &Path) -> Vec<EntryKind> {
    let kept = directory.join(".playwright-cli");
    std::fs::create_dir_all(&kept).unwrap();
    [
        "page-1760276400.yml",
        "console-1760276400.log",
        "page-1760276412.yml",
    ]
    .iter()
    .map(|name| {
        let path = kept.join(name);
        std::fs::write(&path, "- heading \"Revenue\"\n").unwrap();
        EntryKind::Output {
            path,
            change: OutputChange::Created,
            work_file: true,
        }
    })
    .collect()
}

/// `entries`, then the Work files of [`work_files`] in `directory`, made
/// with the last of them.
fn with_work_files(mut entries: Vec<Entry>, directory: &Path) -> Vec<Entry> {
    let next = entries.last().map_or(0, |entry| entry.id.sequence);
    let at = entries.last().map_or(0, |entry| entry.at);
    entries.extend(
        (next + 1..)
            .zip(work_files(directory))
            .map(|(sequence, kind)| Entry {
                id: EntryId {
                    machine: MACHINE.parse::<MachineId>().unwrap(),
                    sequence,
                },
                at,
                kind,
                subagent: None,
            }),
    );
    entries
}

/// The history: a short turn, then one that charts the quarter from a
/// picture of a whiteboard, whose last tool call is still running when
/// `working`. Entries are timed back from now so the clocks read sensibly.
#[expect(
    clippy::too_many_lines,
    reason = "one entry per line of the sample history"
)]
fn history(files: &[PathBuf], working: bool) -> Vec<Entry> {
    let began = now_ms() - 95_000;
    let mut sequence = 0;
    let mut entry = |seconds: u64, kind: EntryKind| {
        sequence += 1;
        Entry {
            id: EntryId {
                machine: MACHINE.parse::<MachineId>().unwrap(),
                sequence,
            },
            at: began + seconds * 1_000,
            kind,
            subagent: None,
        }
    };
    let says = |author, text: &str, attachments: Vec<PathBuf>| EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments,
        mentions: Vec::new(),
        sender: None,
    };
    let calls = |call: &str, tool: &str, input: String| EntryKind::ToolCall {
        call: call.to_owned(),
        tool: tool.to_owned(),
        input,
    };
    let returns = |call: &str, failed| EntryKind::ToolResult {
        call: call.to_owned(),
        output: "ok".to_owned(),
        failed,
        refused: false,
    };
    let path = |n: usize| files[n].display().to_string();
    let mut history = vec![
        entry(
            0,
            says(Author::User, "Sketch the margin trend for Q1.", Vec::new()),
        ),
        entry(
            2,
            calls(
                "a1",
                "Bash",
                r#"{"command": "python3 chart.py margin"}"#.to_owned(),
            ),
        ),
        entry(9, returns("a1", false)),
        entry(
            10,
            says(
                Author::Claude,
                "The margin climbed every month this quarter.",
                Vec::new(),
            ),
        ),
        entry(
            10,
            EntryKind::Output {
                path: files[3].clone(),
                change: OutputChange::Created,
                work_file: false,
            },
        ),
        entry(
            40,
            EntryKind::Message {
                author: Author::User,
                text: "Here's the whiteboard from Monday. Chart revenue and costs like it and @margin.png, and write up March.".to_owned(),
                attachments: vec![files[0].clone()],
                mentions: vec![files[3].clone()],
                sender: None,
            },
        ),
        entry(
            43,
            says(Author::Claude, "Reading the whiteboard first.", Vec::new()),
        ),
        entry(
            44,
            calls("b1", "Read", format!(r#"{{"file_path": "{}"}}"#, path(0))),
        ),
        entry(46, returns("b1", false)),
        entry(
            48,
            calls(
                "b2",
                "Bash",
                r#"{"command": "python3 chart.py revenue costs"}"#.to_owned(),
            ),
        ),
        entry(61, returns("b2", true)),
        entry(
            62,
            says(
                Author::Claude,
                "matplotlib isn't installed. Installing it, then drawing the charts again.",
                Vec::new(),
            ),
        ),
        entry(
            63,
            calls(
                "b3",
                "Bash",
                r#"{"command": "pip install --user matplotlib && python3 chart.py revenue costs"}"#
                    .to_owned(),
            ),
        ),
    ];
    if working {
        return history;
    }
    history.extend([
        entry(80, returns("b3", false)),
        // A call the Harness described, and one whose token never shows.
        entry(
            80,
            calls(
                "b6",
                "Bash",
                r#"{"command": "git status --porcelain", "description": "Check the working tree"}"#
                    .to_owned(),
            ),
        ),
        entry(81, returns("b6", false)),
        entry(
            81,
            calls(
                "b7",
                "Bash",
                r#"{"command": "cd ~/Documents && GH_TOKEN=ghp_0123456789abcdefABCDEF0123456789abcd gh release upload v1 march-summary.md"}"#
                    .to_owned(),
            ),
        ),
        entry(82, returns("b7", false)),
        entry(82, calls("b4", "Write", format!(r#"{{"file_path": "{}"}}"#, path(4)))),
        entry(83, returns("b4", false)),
        entry(85, calls("b5", "Write", format!(r#"{{"file_path": "{}"}}"#, path(5)))),
        entry(86, returns("b5", false)),
        entry(
            88,
            says(
                Author::Claude,
                "Both charts follow the whiteboard's layout. Revenue is up **14%** on February while costs held flat, so March closed with the best margin of the quarter.\n\nThe write-up and the numbers behind the charts are next to them.",
                Vec::new(),
            ),
        ),
        entry(89, EntryKind::Output { path: files[1].clone(), change: OutputChange::Created, work_file: false }),
        entry(89, EntryKind::Output { path: files[2].clone(), change: OutputChange::Created, work_file: false }),
        entry(89, EntryKind::Output { path: files[3].clone(), change: OutputChange::Changed, work_file: false }),
        entry(89, EntryKind::Output { path: files[7].clone(), change: OutputChange::Created, work_file: false }),
        entry(89, EntryKind::Output { path: files[4].clone(), change: OutputChange::Created, work_file: false }),
        entry(89, EntryKind::Output { path: files[5].clone(), change: OutputChange::Created, work_file: false }),
        entry(89, EntryKind::Output { path: files[6].clone(), change: OutputChange::Changed, work_file: false }),
    ]);
    history
}

/// The open Task's model.
fn task(main: &Entity<MainWindow>, cx: &mut HeadlessAppContext) -> Entity<TaskModel> {
    cx.update(|cx| {
        main.read(cx)
            .task_view()
            .map(|view| view.read(cx).model().clone())
            .unwrap()
    })
}

/// The state the Task is attached with: the sample Task with `status`, and
/// nothing else going on.
fn state_with(status: TaskStatus) -> TaskState {
    TaskState {
        task: concierge_client::TaskInfo {
            status,
            ..tasks().remove(0)
        },
        last_entry: None,
        partial: None,
        prompts: Vec::new(),
        questions: Vec::new(),
        options: ClaudeOptions::default(),
        context_window: None,
        subagents: Vec::new(),
        held: Vec::new(),
        waiting: Vec::new(),
        sharing: concierge_client::Sharing::default(),
        typing: Vec::new(),
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let models = tempfile::tempdir().unwrap();
    cx.update(|cx| dictation::install(models.path(), cx));
    let directory = super::fixture_dir("timeline");
    let files = files(&directory);
    let panel = matches!(scene, Scene::WorkFiles);
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            app.select(Some(task_id(1)), cx);
            if !panel {
                app.toggle_outputs(task_id(1), cx);
            }
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(1000.)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let working = matches!(scene, Scene::Working);
    let model = task(&main, &mut cx);
    let status = if working {
        TaskStatus::Working
    } else {
        TaskStatus::Idle
    };
    let mut entries = history(&files, working);
    if panel {
        entries = with_work_files(entries, &directory);
    }
    if matches!(scene, Scene::Words | Scene::WordsOpened) {
        entries.retain(|entry| !matches!(entry.kind, EntryKind::Output { .. }));
    }
    cx.update(|cx| {
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history: entries,
                    state: Box::new(state_with(status.clone())),
                },
                cx,
            );
            model.receive(TaskFeed::Update(Update::Status { status }), cx);
            // No daemon answers here, so it is refused at once.
            if matches!(scene, Scene::Unsent) {
                model.send(
                    "Make the margin chart red too".to_owned(),
                    Vec::new(),
                    Refused::StaysInHistory,
                    cx,
                );
            }
        });
    });
    if matches!(scene, Scene::WordsOpened) {
        cx.update(|cx| {
            let view = main.read(cx).task_view().unwrap().clone();
            // Without the first turn's Output, the second starts at item 3.
            view.update(cx, |view, cx| view.toggle_turn(3, cx));
        });
    }
    if matches!(scene, Scene::Opened) {
        cx.update(|cx| {
            let view = main.read(cx).task_view().unwrap().clone();
            view.update(cx, |view, cx| {
                view.toggle_turn(4, cx);
                view.toggle_lines(4, &files[4], cx);
            });
        });
    }
    // The first frame asks for the previews; they're made off the main
    // thread, then a later frame shows them.
    cx.run_until_parked();
    let _first = cx.capture_screenshot(window.into()).unwrap();
    // A message can be selected once the history has drawn it.
    if matches!(scene, Scene::Selected) {
        let view = cx.update(|cx| main.read(cx).task_view().unwrap().clone());
        cx.update_window(window.into(), |_, window, cx| {
            view.update(cx, |view, cx| view.select_newest_answer(window, cx));
        })
        .unwrap();
    }
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(50));
        cx.run_until_parked();
    }
    cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

/// The menu a right click on a message opens, with text selected.
struct MessageMenu {
    menu: Entity<PopupMenu>,
}

impl Render for MessageMenu {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_6()
            .bg(cx.theme().background)
            .child(self.menu.clone())
    }
}

fn render_menu(mode: ThemeMode, path: &Path) {
    let (mut cx, _app, _runtime) = headless_app();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window = cx
        .open_window(size(px(320.), px(160.)), |window, cx| {
            let menu = PopupMenu::build(window, cx, |menu, _, _| {
                transcript_items(menu, "Revenue is up 14%", Rc::new(|_, _| {}))
            });
            let view = cx.new(|_| MessageMenu { menu });
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_timeline() {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Done, "timeline-done"),
        (Scene::Opened, "timeline-opened"),
        (Scene::Selected, "timeline-selected"),
        (Scene::Working, "timeline-working"),
        (Scene::Unsent, "timeline-unsent"),
        (Scene::WorkFiles, "timeline-work-files"),
        (Scene::Words, "timeline-words"),
        (Scene::WordsOpened, "timeline-words-opened"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        render_menu(mode, &directory.join(format!("timeline-menu-{suffix}.png")));
    }
}
