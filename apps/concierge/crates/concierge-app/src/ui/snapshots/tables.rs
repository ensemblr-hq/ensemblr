//! Markdown tables in Claude's answer, never wider than the reading column
//! (ADR 0135). The owner's table, a sentence between a name and a rating
//! and a price, and a table of figures, in the Main window at its smallest,
//! at 1280 and at 2560, and in the Quick panel: the sentence wraps, the
//! figures stay on one line. A year of prices, too many columns for the
//! column, scrolls sideways in its own box, with a scrollbar under it and
//! the edge faded. THE-276's table of short names and wide columns at a
//! narrow Main window, every name on one line; and THE-280's table of prose
//! in the Quick panel, which wraps between words instead of scrolling.

use std::path::Path;

use concierge_client::{Author, ClaudeOptions, EntryKind, TaskState, TaskStatus, Update};
use ensemblr_ui::snapshots::tables::{BOARDS, FIGURES, MONTHS, QUESTION as BOARDS_QUESTION};
use gpui::{
    AppContext as _, Modifiers, PlatformInput, ScrollDelta, ScrollEvent, TouchPhase, point, px,
    size,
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

/// Which answer a scene shows.
#[derive(Clone, Copy)]
enum Shows {
    /// The owner's table alone, for a window too short for two.
    Owner,
    /// The owner's table and the table of figures.
    Boards,
    /// The year of prices, which scrolls.
    Months,
    /// THE-276's names and the narrow table under them.
    Names,
}

/// Where the table is shown.
#[derive(Clone, Copy)]
enum Scene {
    /// The Main window at `width` by `height`, the history beside the
    /// sidebar.
    Main {
        width: f32,
        height: f32,
        shows: Shows,
    },
    /// The Quick panel answering with the owner's table and the figures.
    Quick,
    /// The Quick panel answering with the year of prices, scrolled sideways
    /// to its last column.
    QuickScrolled,
    /// The Quick panel answering with the table of prose.
    QuickProse,
}

impl Scene {
    /// What the scene shows.
    fn shows(self) -> Option<Shows> {
        match self {
            Self::Main { shows, .. } => Some(shows),
            Self::Quick => Some(Shows::Boards),
            Self::QuickScrolled => Some(Shows::Months),
            Self::QuickProse => None,
        }
    }

    /// The user's question in this scene.
    fn question(self) -> &'static str {
        match self.shows() {
            Some(Shows::Owner | Shows::Boards | Shows::Months) => BOARDS_QUESTION,
            Some(Shows::Names) | None => QUESTION,
        }
    }

    /// Claude's answer in this scene.
    fn answer(self) -> String {
        match self.shows() {
            Some(Shows::Owner) => BOARDS.to_owned(),
            Some(Shows::Boards) => format!("{BOARDS}\n\n{FIGURES}"),
            Some(Shows::Months) => MONTHS.to_owned(),
            Some(Shows::Names) => format!("{ANSWER}\n\n{NARROW}"),
            None => PROSE.to_owned(),
        }
    }
}

/// The `question`, then Claude's `answer` with the table.
fn history(question: &str, answer: &str) -> Vec<concierge_client::Entry> {
    let says = |author, text: &str| EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    };
    vec![
        entry(1, says(Author::User, question)),
        entry(2, says(Author::Claude, answer)),
    ]
}

fn attached(task: concierge_client::TaskInfo, scene: Scene) -> TaskFeed {
    TaskFeed::Attached {
        history: history(scene.question(), &scene.answer()),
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
        Scene::Main { width, height, .. } => (width, height),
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
                model.receive(attached(idle(tasks().remove(0)), scene), cx);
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
                chat.receive(attached(idle(tasks().remove(1)), scene), cx);
            });
            let state = panel.read(cx).state().clone();
            state.update(cx, |state, cx| state.show(scene.question(), chat, cx));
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
                PlatformInput::Scroll(ScrollEvent {
                    position: point(px(300.), px(200.)),
                    delta: ScrollDelta::Pixels(point(px(-4000.), px(0.))),
                    modifiers: Modifiers::default(),
                    touch_phase: TouchPhase::Moved,
                    ..Default::default()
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
    let main = |width, height, shows| Scene::Main {
        width,
        height,
        shows,
    };
    for (scene, name) in [
        // The Main window's smallest size (`app::main_window_options`).
        (main(760., 520., Shows::Owner), "table-min"),
        (main(1280., 820., Shows::Boards), "table-main"),
        (main(2560., 1440., Shows::Boards), "table-wide"),
        (main(1280., 820., Shows::Months), "table-scrolls"),
        (main(900., 820., Shows::Names), "table-narrow"),
        (Scene::Quick, "table-quick"),
        (Scene::QuickScrolled, "table-quick-scrolled"),
        (Scene::QuickProse, "table-quick-prose"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
