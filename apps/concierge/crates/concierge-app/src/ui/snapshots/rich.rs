//! Rich answers (ADR 0132) in Concierge's history: a picture, a picture
//! the daemon refused with *Load image*, a video's tile, a link card, a bar
//! chart, a line chart of two series, a chart with *View data* pressed, and
//! a chart that doesn't parse, each as the one answer of a Task, at the Main
//! window's full and smallest sizes. The pictures come from a resolver that
//! stands in for the daemon. Then a chart through the shared timeline with
//! Ensemblr's preset.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use concierge_client::{
    Author, BlockReason, ClaudeOptions, EntryKind, TaskState, TaskStatus, Update,
};
use ensemblr_ui::markdown::{Media, Resolver, Resolving};
use ensemblr_ui::timeline::{Actions, Answer, Column, Entry, Id, Line, Preset, Prompt};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, IntoElement, Modifiers, ParentElement as _,
    PlatformInput, Render, ScrollDelta, ScrollEvent, SharedString, Styled as _, TouchPhase, Window,
    point, px, size,
};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode, v_flex};
use image::{Rgba, RgbaImage};

use super::surfaces::Opened;
use super::{entry, headless_app, projects, task_id, tasks};
use crate::state::pictures::why;
use crate::state::task::TaskFeed;
use crate::ui::main_window::MainWindow;

/// The pictures the stand-in daemon hands back, made for the scene.
struct Fixtures {
    photo: PathBuf,
    thumbnail: PathBuf,
}

const PHOTO: &str = "receipt.jpg";
const REFUSED: &str = "https://cdn.example.com/q3/totals.png";
const VIDEO: &str = "walkthrough.mp4";
const PAGE: &str = "https://www.youtube.com/watch?v=dQw4w9WgXcQ";

impl Resolver for Fixtures {
    fn scope(&self) -> SharedString {
        "snapshots".into()
    }

    fn resolve(&self, reference: &str, link: bool, _: &mut App) -> Resolving {
        let media = self.known(reference, link).unwrap_or(Media::Link);
        Box::pin(std::future::ready(media))
    }

    fn load_once(&self, url: &str, cx: &mut App) -> Resolving {
        self.resolve(url, false, cx)
    }

    fn known(&self, reference: &str, _: bool) -> Option<Media> {
        Some(match reference {
            PHOTO => Media::file(&self.photo),
            REFUSED => Media::Blocked {
                name: "cdn.example.com".into(),
                reason: why(BlockReason::WebOff).into(),
                load: true,
            },
            VIDEO => Media::File {
                path: "/home/me/Videos/walkthrough.mp4".into(),
                poster: None,
                duration: Some(Duration::from_secs(83)),
            },
            PAGE => Media::LinkCard {
                title: "How the quarterly close works, in ten minutes".into(),
                thumbnail: Some(self.thumbnail.clone()),
                host: "youtube.com".into(),
                url: PAGE.into(),
            },
            _ => Media::Link,
        })
    }
}

/// Writes a soft two-tone picture `width` by `height` to `path`.
fn make_picture(path: &Path, (width, height): (u32, u32), tint: [u8; 3]) {
    let picture = RgbaImage::from_fn(width, height, |x, y| {
        let shade = |base: u8, along: u32, of: u32| {
            let lift = u8::try_from(along * 60 / of.max(1)).unwrap_or(0);
            base.saturating_add(lift)
        };
        Rgba([
            shade(tint[0], x, width),
            shade(tint[1], y, height),
            tint[2],
            255,
        ])
    });
    picture.save(path).unwrap();
}

const BAR: &str = "```chart\n{\"mark\": \"bar\", \"title\": \"Spend by month\", \"data\": {\"values\": [\
{\"month\": \"Jan\", \"spend\": 1240}, {\"month\": \"Feb\", \"spend\": 980}, {\"month\": \"Mar\", \"spend\": 1105}, \
{\"month\": \"Apr\", \"spend\": 1430}, {\"month\": \"May\", \"spend\": 1190}, {\"month\": \"Jun\", \"spend\": 1560}]}, \
\"encoding\": {\"x\": {\"field\": \"month\", \"type\": \"ordinal\", \"title\": \"Month\"}, \
\"y\": {\"field\": \"spend\", \"type\": \"quantitative\", \"title\": \"Spend\", \"unit\": \"€\"}}}\n```";

const LINES: &str = "```chart\n{\"mark\": \"line\", \"title\": \"Visits a week\", \"data\": {\"values\": [\
{\"week\": 1, \"visits\": 320, \"site\": \"Shop\"}, {\"week\": 2, \"visits\": 410, \"site\": \"Shop\"}, \
{\"week\": 3, \"visits\": 380, \"site\": \"Shop\"}, {\"week\": 4, \"visits\": 520, \"site\": \"Shop\"}, \
{\"week\": 5, \"visits\": 610, \"site\": \"Shop\"}, {\"week\": 1, \"visits\": 150, \"site\": \"Blog\"}, \
{\"week\": 2, \"visits\": 240, \"site\": \"Blog\"}, {\"week\": 3, \"visits\": 330, \"site\": \"Blog\"}, \
{\"week\": 4, \"visits\": 300, \"site\": \"Blog\"}, {\"week\": 5, \"visits\": 450, \"site\": \"Blog\"}]}, \
\"encoding\": {\"x\": {\"field\": \"week\", \"type\": \"quantitative\", \"title\": \"Week\"}, \
\"y\": {\"field\": \"visits\", \"type\": \"quantitative\", \"title\": \"Visits\"}, \"color\": {\"field\": \"site\"}}}\n```";

const MALFORMED: &str = "```chart\n{\"mark\": \"pie\", \"data\": {\"values\": [{\"slice\": \"A\", \"share\": 3}]}}\n```";

/// One rich piece, as the one answer of a Task.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Piece {
    Picture,
    Refused,
    Video,
    LinkCard,
    Bar,
    Lines,
    ViewData,
    Malformed,
}

impl Piece {
    fn answer(self) -> String {
        let (before, piece, after) = match self {
            Self::Picture => (
                "Here is the receipt you scanned.",
                format!("![The March receipt from Migros]({PHOTO})"),
                "The total matches the bank line.",
            ),
            Self::Refused => (
                "The chart on the vendor's page:",
                format!("![Q3 totals]({REFUSED})"),
                "Its numbers are also in the table they sent.",
            ),
            Self::Video => (
                "The screen recording is in your Videos folder:",
                format!("![]({VIDEO})"),
                "It shows each step of the export.",
            ),
            Self::LinkCard => (
                "This talk explains the close step by step:",
                format!("<{PAGE}>"),
                "The part about accruals starts at minute four.",
            ),
            Self::Bar | Self::ViewData => (
                "Spending peaked in June.",
                BAR.to_owned(),
                "April and June both had the insurance bill.",
            ),
            Self::Lines => (
                "The shop grew faster than the blog.",
                LINES.to_owned(),
                "Both rose after the newsletter in week 4.",
            ),
            Self::Malformed => (
                "I tried to draw the shares:",
                MALFORMED.to_owned(),
                "A pie chart isn't one the app draws, so here is the spec.",
            ),
        };
        format!("{before}\n\n{piece}\n\n{after}")
    }

    const fn name(self) -> &'static str {
        match self {
            Self::Picture => "picture",
            Self::Refused => "refused",
            Self::Video => "video",
            Self::LinkCard => "link-card",
            Self::Bar => "bar",
            Self::Lines => "lines",
            Self::ViewData => "view-data",
            Self::Malformed => "malformed",
        }
    }
}

/// The Main window's sizes: full, and its smallest.
const SIZES: [(f32, f32, &str); 2] = [(1280., 820., "main"), (760., 520., "min")];

/// Where *View data* is in the window at each size: the chart's header,
/// at the column's right.
const VIEW_DATA_AT: [(f32, f32); 2] = [(1052., 220.), (648., 220.)];

fn attached(answer: &str) -> TaskFeed {
    let says = |author, text: &str| EntryKind::Message {
        author,
        text: text.to_owned(),
        attachments: Vec::new(),
        mentions: Vec::new(),
        sender: None,
    };
    TaskFeed::Attached {
        history: vec![
            entry(1, says(Author::User, "Show me what you found")),
            entry(2, says(Author::Claude, answer)),
        ],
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
    }
}

fn render(piece: Piece, at: usize, mode: ThemeMode, fixtures: &Arc<Fixtures>, path: &Path) {
    let (width, height, _) = SIZES[at];
    let (mut cx, app, runtime) = headless_app();
    let resolver: Arc<dyn Resolver> = fixtures.clone();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.override_pictures(resolver);
            app.projects_loaded(projects(), cx);
            app.select(Some(task_id(1)), cx);
        });
    });
    let mut main = None;
    let window: AnyWindowHandle = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap()
        .into();
    let main = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
        let model = main
            .read(cx)
            .task_view()
            .map(|view| view.read(cx).model().clone())
            .unwrap();
        model.update(cx, |model, cx| {
            model.receive(attached(&piece.answer()), cx);
            model.receive(
                TaskFeed::Update(Update::Status {
                    status: TaskStatus::Idle,
                }),
                cx,
            );
        });
    });
    let mut opened = Opened::new(cx, app, main, window, runtime);
    // Pictures and tables measure their column as they draw; a few frames
    // have it.
    for _ in 0..3 {
        opened.redraw();
    }
    if piece == Piece::ViewData {
        // The history opens at its end; the chart's header is at its top.
        let window = opened.window;
        opened
            .cx
            .update_window(window, |_, window, cx| {
                window.dispatch_event(
                    PlatformInput::Scroll(ScrollEvent {
                        position: point(px(width / 2.), px(height / 3.)),
                        delta: ScrollDelta::Pixels(point(px(0.), px(4000.))),
                        modifiers: Modifiers::default(),
                        touch_phase: TouchPhase::Moved,
                        ..Default::default()
                    }),
                    cx,
                );
            })
            .unwrap();
        opened.redraw();
        let (x, y) = VIEW_DATA_AT[at];
        opened.click(x, y);
    }
    opened.save(path);
}

/// The lines of the Ensemblr-preset scene: a prompt and an answer with a
/// chart.
struct EnsemblrChart;

impl Render for EnsemblrChart {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let column = Column::new(Preset::ensemblr(), Actions::default());
        let lines = vec![
            Line::new(
                Id::new("p", 0),
                Entry::Prompt(Prompt {
                    text: "How long does each crate take to build?".into(),
                    ..Prompt::default()
                }),
            ),
            Line::new(
                Id::new("a", 1),
                Entry::Answer(Answer {
                    markdown: format!("Timings from `cargo build --timings`:\n\n{BAR_SECONDS}\n\n`ensemblr-app` dominates.").into(),
                    last: true,
                    latest: true,
                    ..Answer::default()
                }),
            ),
        ];
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .children((0..lines.len()).map(|index| column.row(&lines, index, cx)))
    }
}

const BAR_SECONDS: &str = "```chart\n{\"mark\": \"bar\", \"title\": \"Build time by crate\", \"data\": {\"values\": [\
{\"crate\": \"ensemblr-ui\", \"seconds\": 41}, {\"crate\": \"ensemblr-daemon\", \"seconds\": 58}, \
{\"crate\": \"ensemblr-app\", \"seconds\": 96}, {\"crate\": \"ensemblr-chart\", \"seconds\": 7}]}, \
\"encoding\": {\"x\": {\"field\": \"crate\", \"type\": \"nominal\", \"title\": \"Crate\"}, \
\"y\": {\"field\": \"seconds\", \"type\": \"quantitative\", \"title\": \"Time\", \"unit\": \"s\"}}}\n```";

fn render_ensemblr(mode: ThemeMode, path: &Path) {
    let (mut cx, _app, _runtime) = headless_app();
    let window = cx
        .open_window(size(px(1280.), px(820.)), |window, cx| {
            ensemblr_ui::theme::init_with(ensemblr_ui::theme::Look::Ensemblr, cx);
            let view = cx.new(|_| EnsemblrChart);
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    for _ in 0..3 {
        cx.run_until_parked();
        let _first = cx.capture_screenshot(window.into()).unwrap();
    }
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_rich_answers() {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    let pictures = tempfile::tempdir().unwrap();
    let fixtures = Arc::new(Fixtures {
        photo: pictures.path().join("receipt.png"),
        thumbnail: pictures.path().join("thumbnail.png"),
    });
    make_picture(&fixtures.photo, (960, 640), [196, 170, 140]);
    make_picture(&fixtures.thumbnail, (320, 180), [40, 60, 110]);
    let pieces = [
        Piece::Picture,
        Piece::Refused,
        Piece::Video,
        Piece::LinkCard,
        Piece::Bar,
        Piece::Lines,
        Piece::ViewData,
        Piece::Malformed,
    ];
    let names: Vec<((Piece, usize), String)> = pieces
        .iter()
        .flat_map(|&piece| {
            SIZES.iter().enumerate().map(move |(at, (_, _, size))| {
                ((piece, at), format!("rich-{}-{size}", piece.name()))
            })
        })
        .collect();
    let scenes: Vec<((Piece, usize), &str)> = names
        .iter()
        .map(|(scene, name)| (*scene, name.as_str()))
        .collect();
    super::surfaces::render_each(&scenes, |(piece, at), mode, path| {
        render(piece, at, mode, &fixtures, path);
    });
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        render_ensemblr(
            mode,
            &directory.join(format!("rich-ensemblr-chart-{suffix}.png")),
        );
    }
}
