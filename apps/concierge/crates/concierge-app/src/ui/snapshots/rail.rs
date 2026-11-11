//! The history's rail of prompts (`ensemblr_ui::timeline::rail`): a few
//! prompts at rest, the ticks soft against the left edge; the same with the
//! pointer on the rail's strip, the ticks lifted and the last one current;
//! the same with the pointer on a tick
//! and its card showing; a long conversation scrolled to its middle, the
//! ticks that fit around the current one and the cut ends faded; and a
//! window too narrow for the rail, which draws none.

use std::path::Path;

use concierge_client::{Author, ClaudeOptions, Entry, EntryKind, TaskState, TaskStatus};
use gpui::{AppContext as _, Entity, HeadlessAppContext, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{entry, headless_app, projects, settle, task_id, tasks};
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

/// What the scene shows.
#[derive(Clone, Copy)]
struct Scene {
    width: f32,
    /// The four turns about invoices, or a long run of short ones.
    long: bool,
    /// The prompt whose tick the pointer is on.
    hovered: Option<usize>,
    /// Whether the pointer is on the rail's strip.
    awake: bool,
    /// The prompt the history is scrolled to; at its end without one.
    at: Option<usize>,
}

impl Scene {
    const fn few(width: f32) -> Self {
        Self {
            width,
            long: false,
            hovered: None,
            awake: false,
            at: None,
        }
    }
}

/// The turns of a Task about a month's invoices.
const TURNS: [(&str, &str); 4] = [
    (
        "Sort the March invoices into one summary I can send to my accountant.",
        "I found **four invoices** for March: ACME GmbH, Figma, Hetzner and Linear, \
         €1,419.12 in all. The summary is in `march-summary.md`, next to the PDFs.",
    ),
    (
        "Can you add the VAT on each one as its own column?",
        "Done. ACME and Hetzner charge German VAT at 19%. Figma and Linear invoice under \
         the reverse charge, so their VAT is 0 and the note says why.",
    ),
    (
        "Draft an email to Marta with the summary attached.\nKeep it short.",
        "Here is a draft. *Hi Marta, the March invoices are attached as one summary, \
         €1,419.12 with VAT broken out per vendor. Let me know if you need the PDFs too.*",
    ),
    (
        "Now do the same for April, and flag anything that costs more than in March.",
        "April comes to €1,502.40. Hetzner went up by €12.30 after the new server, and \
         Linear added a seat. Everything else matches March.",
    ),
];

fn message(sequence: u64, author: Author, text: String) -> Entry {
    entry(
        sequence,
        EntryKind::Message {
            author,
            text,
            attachments: Vec::new(),
            mentions: Vec::new(),
            sender: None,
        },
    )
}

/// The scene's history: the four turns, or 120 short ones.
fn history(long: bool) -> Vec<Entry> {
    let turns: Vec<(String, String)> = if long {
        (1..=120)
            .map(|day| {
                (
                    format!("Rename the photos from day {day} of the trip by place and time."),
                    format!(
                        "Renamed 24 photos from day {day}, from `IMG_0{day:03}` on, by the town \
                         each was taken in and the hour."
                    ),
                )
            })
            .collect()
    } else {
        TURNS
            .iter()
            .map(|(prompt, answer)| ((*prompt).to_owned(), (*answer).to_owned()))
            .collect()
    };
    (0..)
        .zip(turns)
        .flat_map(|(turn, (prompt, answer))| {
            [
                message(2 * turn + 1, Author::User, prompt),
                message(2 * turn + 2, Author::Claude, answer),
            ]
        })
        .collect()
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.projects_loaded(projects(), cx);
            app.select(Some(task_id(1)), cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(scene.width), px(720.)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    attach(&main, history(scene.long), &mut cx);
    settle(&main, &mut cx);
    let rail = cx.update(|cx| main.read(cx).task_view().unwrap().read(cx).rail().clone());
    if let Some(at) = scene.at {
        cx.update_window(window.into(), |_, window, cx| {
            rail.update(cx, |rail, cx| rail.jump_to(at, window, cx));
        })
        .unwrap();
        settle(&main, &mut cx);
    }
    if scene.awake {
        cx.update(|cx| rail.update(cx, |rail, cx| rail.wake(true, cx)));
    }
    if let Some(hovered) = scene.hovered {
        cx.update(|cx| rail.update(cx, |rail, cx| rail.hover(hovered, true, cx)));
    }
    settle(&main, &mut cx);
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

/// Opens the Task on `history`, its turns over.
fn attach(main: &Entity<MainWindow>, history: Vec<Entry>, cx: &mut HeadlessAppContext) {
    cx.update(|cx| {
        let model = main.read(cx).task_view().unwrap().read(cx).model().clone();
        model.update(cx, |model, cx| {
            model.receive(
                TaskFeed::Attached {
                    history,
                    state: Box::new(TaskState {
                        task: concierge_client::TaskInfo {
                            status: TaskStatus::Idle,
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
                    }),
                },
                cx,
            );
        });
    });
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_rail() {
    super::render_scenes(
        &[
            (Scene::few(1440.), "rail"),
            (
                Scene {
                    awake: true,
                    ..Scene::few(1440.)
                },
                "rail-awake",
            ),
            (
                Scene {
                    hovered: Some(2),
                    ..Scene::few(1440.)
                },
                "rail-hover",
            ),
            (
                Scene {
                    long: true,
                    awake: true,
                    at: Some(60),
                    ..Scene::few(1440.)
                },
                "rail-long",
            ),
            (Scene::few(760.), "rail-narrow"),
        ],
        render,
    );
}
