//! A Markdown table in Claude's answer, the one THE-276 was found with: a
//! column of short names and several wide ones. In the Main window at full
//! width and at a narrow one, and in the Quick panel, where the room is
//! smallest. Every name stays on one line, every column is there, and a
//! table that doesn't fit scrolls sideways in its own box, with a scrollbar
//! under it. In the Main window the wide table first grows past the reading
//! column into the room beside it, and a narrow one under it keeps the
//! column. And THE-280's table of prose in the Quick panel, which wraps
//! between words instead of scrolling.

use std::path::Path;

use concierge_client::{Author, ClaudeOptions, EntryKind, TaskState, TaskStatus, Update};
use gpui::{
    AppContext as _, Modifiers, PlatformInput, ScrollDelta, ScrollWheelEvent, TouchPhase, point,
    px, size,
};
use gpui_component::{Theme, ThemeMode};

use super::{entry, headless_app, projects, task_id, tasks};
use crate::state::task::{TaskFeed, TaskModel};
use crate::ui::main_window::MainWindow;
use crate::ui::quick_panel::{EXPANDED_HEIGHT, QuickPanel, WIDTH};

const QUESTION: &str = "Which name should the assistant get?";

/// Claude's answer: a table whose first column holds single words and whose
/// last one holds a long address, a word wider than any column's floor.
const ANSWER: &str = "Five names came up, all for a helper who does the work in the background.\n\n\
| Name | Origin | What it means | Tone | Domain | Source |\n\
| --- | --- | --- | --- | --- | --- |\n\
| Servan | Romandy folklore | A house spirit who tidies the farm at night and keeps the cattle | Warm, old-fashioned | servan.app is free | Dictionnaire du Jura |\n\
| Heinzel | Cologne | The Heinzelmännchen, little helpers who finish the town's work while it sleeps | Playful | heinzel.io is taken | August Kopisch |\n\
| Domovoi | Slavic | The guardian of a household, who looks after its people | Earthy, a little stern | domovoi.dev is free | Afanasyev |\n\
| Famulus | Latin, via Goethe | A scholar's assistant who runs his errands | Bookish | famulus.ai is parked | Faust I |\n\
| Factotum | Latin, \"do everything\" | Someone employed to do all kinds of work | Plain, slightly comic | npm: taken, crates.io: free | https://en.wiktionary.org/wiki/factotum#Etymology |\n\
| Keep \"assistant\" | - | 1. No new name to learn | # of users who mind: none | > 5 ms to type | - |\n\n\
Factotum says the most in the fewest words.";

/// A table that fits the reading column, under the wide one in the Main
/// window's answer: it stays the column's width.
const NARROW: &str = "And the two to choose between:\n\n\
| Name | Verdict |\n\
| --- | --- |\n\
| Factotum | Favourite |\n\
| Servan | Runner-up |";

/// Claude's answer: a table of nine columns, too many for the Quick panel
/// even with every column at its longest word.
const WIDE: &str = "Each name, by how it would wear.\n\n\
| Name | Origin | Tone | Domain | Syllables | Stress | Plural | Short form | Verdict |\n\
| --- | --- | --- | :-: | :-: | --- | --- | --- | --- |\n\
| Servan | Romandy | Warm | servan.app | 2 | SER-van | Servans | Serv | Friendly |\n\
| Heinzel | Cologne | Playful | heinzel.io | 2 | HEINT-sel | Heinzels | Heinz | Taken |\n\
| Famulus | Latin | Bookish | famulus.ai | 3 | FAM-u-lus | Famuli | Fam | Parked |\n\
| Factotum | Latin | Comic | factotum.dev | 3 | fac-TO-tum | Factotums | Fac | Favourite |\n\n\
Factotum is still the favourite.";

/// Claude's answer: a table of three columns of sentences, whose words are
/// all short, and a first row whose cells start like a list, which draw as
/// text.
const PROSE: &str = "Three ways to keep the receipts, from least work to most.\n\n\
| Way | What you do | What it costs you later |\n\
| --- | --- | --- |\n\
| Do nothing | - | 1. A shoebox, and an April spent hunting for it |\n\
| Scan as they come | Photograph each receipt the day you get it and drop it in the Receipts folder | Nothing at tax time, but a minute every day and a phone full of photos |\n\
| Monthly batch | Keep the paper in one envelope and scan the whole month on its last Sunday | An hour a month, and the odd faded receipt you can no longer read |\n\
| Bank export only | Skip the paper and export the card statement as a spreadsheet each quarter | A long evening in April matching lines to purchases you no longer remember |\n\n\
The monthly batch is the usual middle ground.";

/// Where the table is shown.
#[derive(Clone, Copy)]
enum Scene {
    /// The Main window at `width` by `height`, the history beside the
    /// sidebar.
    Main { width: f32, height: f32 },
    /// The Quick panel answering.
    Quick,
    /// The Quick panel answering with a table too wide for it, scrolled
    /// sideways to its last column.
    QuickScrolled,
    /// The Quick panel answering with the table of prose.
    QuickProse,
}

impl Scene {
    /// Claude's answer in this scene.
    fn answer(self) -> String {
        match self {
            Self::QuickProse => PROSE.to_owned(),
            Self::QuickScrolled => WIDE.to_owned(),
            Self::Main { .. } => format!("{ANSWER}\n\n{NARROW}"),
            Self::Quick => ANSWER.to_owned(),
        }
    }
}

/// The question, then Claude's `answer` with the table.
fn history(answer: &str) -> Vec<concierge_client::Entry> {
    let says = |author, text: &str| EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    };
    vec![
        entry(1, says(Author::User, QUESTION)),
        entry(2, says(Author::Claude, answer)),
    ]
}

fn attached(task: concierge_client::TaskInfo, answer: &str) -> TaskFeed {
    TaskFeed::Attached {
        history: history(answer),
        state: Box::new(TaskState {
            task,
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
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let (width, height) = match scene {
        Scene::Main { width, height } => (width, height),
        Scene::Quick | Scene::QuickScrolled | Scene::QuickProse => (WIDTH, EXPANDED_HEIGHT),
    };
    if matches!(scene, Scene::Main { .. }) {
        cx.update(|cx| {
            app.update(cx, |app, cx| {
                app.projects_loaded(projects(), cx);
                app.select(Some(task_id(1)), cx);
                app.toggle_outputs(task_id(1), cx);
            });
        });
    }
    let mut main = None;
    let mut panel = None;
    let window = cx
        .open_window(size(px(width), px(height)), |window, cx| match scene {
            Scene::Main { .. } => {
                let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
                main = Some(view.clone());
                cx.new(|cx| gpui::base::Root::new(view, window, cx))
            }
            Scene::Quick | Scene::QuickScrolled | Scene::QuickProse => {
                let view = cx.new(|cx| QuickPanel::new(app.clone(), window, cx));
                panel = Some(view.clone());
                cx.new(|cx| gpui::base::Root::new(view, window, cx))
            }
        })
        .unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    cx.update(|cx| {
        let idle = |task: concierge_client::TaskInfo| concierge_client::TaskInfo {
            status: TaskStatus::Idle,
            ..task
        };
        if let Some(main) = &main {
            let model = main
                .read(cx)
                .task_view()
                .map(|view| view.read(cx).model().clone())
                .unwrap();
            model.update(cx, |model, cx| {
                model.receive(attached(idle(tasks().remove(0)), &scene.answer()), cx);
                model.receive(
                    TaskFeed::Update(Update::Status {
                        status: TaskStatus::Idle,
                    }),
                    cx,
                );
            });
        }
        if let Some(panel) = &panel {
            let chat = cx.new(|cx| TaskModel::new(task_id(2), app.clone(), cx));
            chat.update(cx, |chat, cx| {
                chat.receive(attached(idle(tasks().remove(1)), &scene.answer()), cx);
            });
            let state = panel.read(cx).state().clone();
            state.update(cx, |state, cx| state.show(QUESTION, chat, cx));
        }
    });
    cx.run_until_parked();
    let _first = cx.capture_screenshot(window.into()).unwrap();
    // The table measures its columns as it draws; a second frame has them.
    if let Some(main) = &main {
        cx.update(|cx| main.update(cx, |_, cx| cx.notify()));
    }
    if let Some(panel) = &panel {
        cx.update(|cx| panel.update(cx, |_, cx| cx.notify()));
    }
    cx.run_until_parked();
    if matches!(scene, Scene::QuickScrolled) {
        // A sideways swipe over the table, far enough to reach its end.
        cx.update_window(window.into(), |_, window, cx| {
            window.dispatch_event(
                PlatformInput::ScrollWheel(ScrollWheelEvent {
                    position: point(px(300.), px(200.)),
                    delta: ScrollDelta::Pixels(point(px(-4000.), px(0.))),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                }),
                cx,
            );
        })
        .unwrap();
        cx.run_until_parked();
    }
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_tables() {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (
            Scene::Main {
                width: 1280.,
                height: 820.,
            },
            "table-main",
        ),
        (
            Scene::Main {
                width: 900.,
                height: 820.,
            },
            "table-narrow",
        ),
        // The Main window's smallest size (`app::main_window_options`).
        (
            Scene::Main {
                width: 760.,
                height: 520.,
            },
            "table-min",
        ),
        (Scene::Quick, "table-quick"),
        (Scene::QuickScrolled, "table-quick-scrolled"),
        (Scene::QuickProse, "table-quick-prose"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
