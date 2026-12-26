use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ensemblr_chart::Marker;
use gpui::base::Root;
use gpui::{
    App, AppContext as _, Context, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, TestAppContext, VisualTestContext, Window, div,
};
use gpui_component::text::TextView;

use super::plot::{self, Mark};
use super::{Answers, Media, Resolver, Resolving, Shown, store};
use crate::markdown::tests::settle;
use crate::test_support::click;

thread_local! {
    /// Every file the renderer asked to read, in order.
    pub(crate) static DRAWN: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
}

/// A resolver that answers from a script: each reference's answers in
/// turn, the last one again once they run out. It counts what it is asked.
#[derive(Default)]
struct Fake {
    answers: Mutex<HashMap<String, VecDeque<Media>>>,
    loads: Mutex<HashMap<String, Media>>,
    asked: Mutex<Vec<(String, bool)>>,
}

impl Fake {
    fn new(script: Vec<(&str, Vec<Media>)>) -> Arc<Self> {
        let fake = Self::default();
        *fake.answers.lock().unwrap() = script
            .into_iter()
            .map(|(reference, answers)| (reference.to_owned(), answers.into()))
            .collect();
        Arc::new(fake)
    }

    fn asked(&self, reference: &str) -> usize {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|(asked, _)| asked == reference).count()
    }
}

impl Resolver for Fake {
    fn scope(&self) -> SharedString {
        "fake".into()
    }

    fn resolve(&self, reference: &str, link: bool, _: &mut App) -> Resolving {
        self.asked
            .lock()
            .unwrap()
            .push((reference.to_owned(), link));
        let mut answers = self.answers.lock().unwrap();
        let queue = answers.entry(reference.to_owned()).or_default();
        let media = if queue.len() > 1 {
            queue.pop_front()
        } else {
            queue.front().cloned()
        };
        Box::pin(std::future::ready(media.unwrap_or(Media::Link)))
    }

    fn load_once(&self, url: &str, _: &mut App) -> Resolving {
        let media = self.loads.lock().unwrap().get(url).cloned();
        Box::pin(std::future::ready(media.unwrap_or(Media::Pending)))
    }
}

fn blocked(name: &str, load: bool) -> Media {
    Media::Blocked {
        name: name.to_owned().into(),
        reason: "Pictures from the web are off".into(),
        load,
    }
}

fn look(
    resolver: &Arc<dyn Resolver>,
    reference: &str,
    link: bool,
    cx: &mut TestAppContext,
) -> Media {
    cx.update(|cx| store::media(resolver, reference, link, None, cx))
}

#[gpui::test]
fn a_blocked_picture_is_asked_once_and_stays_blocked(cx: &mut TestAppContext) {
    let fake = Fake::new(vec![(
        "https://x.test/a.png",
        vec![blocked("x.test", true)],
    )]);
    let resolver: Arc<dyn Resolver> = fake.clone();
    assert_eq!(
        look(&resolver, "https://x.test/a.png", false, cx),
        Media::Pending
    );
    cx.run_until_parked();
    assert_eq!(
        look(&resolver, "https://x.test/a.png", false, cx),
        blocked("x.test", true)
    );
    let _again = look(&resolver, "https://x.test/a.png", false, cx);
    assert_eq!(fake.asked("https://x.test/a.png"), 1);
}

#[gpui::test]
fn forgetting_the_answers_asks_a_blocked_picture_again(cx: &mut TestAppContext) {
    let fake = Fake::new(vec![(
        "https://x.test/a.png",
        vec![blocked("x.test", true), Media::file("/cache/a.png")],
    )]);
    let resolver: Arc<dyn Resolver> = fake.clone();
    let _first = look(&resolver, "https://x.test/a.png", false, cx);
    cx.run_until_parked();
    cx.update(super::forget_answers);
    let _again = look(&resolver, "https://x.test/a.png", false, cx);
    cx.run_until_parked();
    assert_eq!(fake.asked("https://x.test/a.png"), 2);
    assert_eq!(
        look(&resolver, "https://x.test/a.png", false, cx),
        Media::file("/cache/a.png")
    );
}

/// A resolver whose first answer comes ten seconds late, as a fetch that
/// started before the web setting flipped does; later ones are at once.
struct Slow {
    asked: Mutex<usize>,
}

impl Resolver for Slow {
    fn scope(&self) -> SharedString {
        "slow".into()
    }

    fn resolve(&self, _: &str, _: bool, cx: &mut App) -> Resolving {
        let first = std::mem::replace(&mut *self.asked.lock().unwrap(), 1) == 0;
        if first {
            let wait = cx
                .background_executor()
                .timer(std::time::Duration::from_secs(10));
            Box::pin(async move {
                wait.await;
                Media::file("/cache/old.png")
            })
        } else {
            Box::pin(std::future::ready(blocked("x.test", true)))
        }
    }

    fn load_once(&self, _: &str, _: &mut App) -> Resolving {
        Box::pin(std::future::ready(Media::Pending))
    }
}

#[gpui::test]
fn an_answer_asked_before_forgetting_doesnt_land_over_the_one_after(cx: &mut TestAppContext) {
    let resolver: Arc<dyn Resolver> = Arc::new(Slow {
        asked: Mutex::new(0),
    });
    let url = "https://x.test/a.png";
    let _old = look(&resolver, url, false, cx);
    cx.update(super::forget_answers);
    let _new = look(&resolver, url, false, cx);
    cx.run_until_parked();
    assert_eq!(look(&resolver, url, false, cx), blocked("x.test", true));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(11));
    cx.run_until_parked();
    assert_eq!(look(&resolver, url, false, cx), blocked("x.test", true));
}

#[gpui::test]
fn a_pending_picture_is_asked_again_until_its_file_comes(cx: &mut TestAppContext) {
    let fake = Fake::new(vec![(
        "chart.png",
        vec![Media::Pending, Media::file("/task/chart.png")],
    )]);
    let resolver: Arc<dyn Resolver> = fake.clone();
    assert_eq!(look(&resolver, "chart.png", false, cx), Media::Pending);
    cx.run_until_parked();
    // Still pending until the retry: asked once so far.
    assert_eq!(look(&resolver, "chart.png", false, cx), Media::Pending);
    assert_eq!(fake.asked("chart.png"), 1);
    cx.executor().advance_clock(store::RETRY);
    cx.run_until_parked();
    assert_eq!(look(&resolver, "chart.png", false, cx), Media::Pending);
    cx.run_until_parked();
    assert_eq!(
        look(&resolver, "chart.png", false, cx),
        Media::file("/task/chart.png")
    );
    assert_eq!(fake.asked("chart.png"), 2);
}

#[gpui::test]
fn a_view_is_kept_to_redraw_only_until_its_picture_is_answered(cx: &mut TestAppContext) {
    let fake = Fake::new(vec![(
        "chart.png",
        vec![Media::Pending, Media::file("/task/chart.png")],
    )]);
    let resolver: Arc<dyn Resolver> = fake.clone();
    let view = cx.update(|cx| cx.new(|_| ()).entity_id());
    let look_in_view = |cx: &mut TestAppContext| {
        cx.update(|cx| store::media(&resolver, "chart.png", false, Some(view), cx))
    };
    assert_eq!(look_in_view(cx), Media::Pending);
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| store::watched(cx)), 1, "pending: kept");
    cx.executor().advance_clock(store::RETRY);
    cx.run_until_parked();
    assert_eq!(look_in_view(cx), Media::Pending);
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| store::watched(cx)), 0, "answered: let go");
    assert_eq!(look_in_view(cx), Media::file("/task/chart.png"));
    assert_eq!(
        cx.update(|cx| store::watched(cx)),
        0,
        "a known picture names no view"
    );
}

#[gpui::test]
fn a_link_alone_on_its_line_maps_to_a_card_or_stays_a_link(cx: &mut TestAppContext) {
    let card = Media::LinkCard {
        title: "A talk".into(),
        thumbnail: Some("/cache/thumb.jpg".into()),
        host: "youtube.com".into(),
        url: "https://youtube.com/watch?v=1".into(),
    };
    let fake = Fake::new(vec![
        ("https://youtube.com/watch?v=1", vec![card.clone()]),
        ("https://example.com/notes", vec![Media::Link]),
    ]);
    let resolver: Arc<dyn Resolver> = fake.clone();
    let _ = look(&resolver, "https://youtube.com/watch?v=1", true, cx);
    let _ = look(&resolver, "https://example.com/notes", true, cx);
    cx.run_until_parked();
    assert_eq!(
        look(&resolver, "https://youtube.com/watch?v=1", true, cx),
        card
    );
    assert_eq!(
        look(&resolver, "https://example.com/notes", true, cx),
        Media::Link
    );
    // Asked as links, never as pictures.
    assert!(fake.asked.lock().unwrap().iter().all(|(_, link)| *link));
}

#[gpui::test]
fn load_image_fetches_a_blocked_picture_once(cx: &mut TestAppContext) {
    let url = "http://x.test/a.png";
    let fake = Fake::new(vec![(url, vec![blocked("x.test", true)])]);
    fake.loads
        .lock()
        .unwrap()
        .insert(url.to_owned(), Media::file("/cache/a.png"));
    let resolver: Arc<dyn Resolver> = fake.clone();
    let _ = look(&resolver, url, false, cx);
    cx.run_until_parked();
    cx.update(|cx| store::load_once(&resolver, url, None, cx));
    cx.run_until_parked();
    assert_eq!(look(&resolver, url, false, cx), Media::file("/cache/a.png"));
}

#[gpui::test]
fn no_resolver_shows_every_picture_as_its_placeholder(cx: &mut TestAppContext) {
    let resolver: Arc<dyn Resolver> = Arc::new(super::NoMedia);
    let Media::Blocked { name, load, .. } = look(&resolver, "https://x.test/p/a.png", false, cx)
    else {
        panic!("not a placeholder");
    };
    assert_eq!((name.as_ref(), load), ("x.test", false));
    assert_eq!(look(&resolver, "https://x.test/v", true, cx), Media::Link);
}

#[test]
fn a_reference_is_named_by_its_host_or_its_file() {
    assert_eq!(
        super::name_of("https://Example.com/a/b.png?x=1"),
        "Example.com"
    );
    assert_eq!(super::name_of("file:///home/me/receipt.jpg"), "receipt.jpg");
    assert_eq!(super::name_of("./out/chart.png#top"), "chart.png");
    assert!(super::is_web("HTTPS://x.test") && !super::is_web("/tmp/a.png"));
    assert!(
        super::parse::is_video("clip.MP4") && super::parse::is_video("https://x.test/a.webm?t=1")
    );
    assert!(!super::parse::is_video("photo.png"));
}

#[test]
fn a_picture_fits_the_column_and_its_height_cap_keeping_its_shape() {
    assert_eq!(super::picture::fit((400., 300.), Some(720.)), (400., 300.));
    assert_eq!(super::picture::fit((1440., 600.), Some(720.)), (720., 300.));
    assert_eq!(super::picture::fit((600., 1200.), Some(720.)), (180., 360.));
    assert_eq!(super::picture::fit((0., 10.), Some(720.)), (0., 0.));
}

const BAR: &str = r#"{"mark":"bar","title":"Spend by month","data":{"values":[
    {"month":"Jan","spend":1240},{"month":"Feb","spend":980},{"month":"Mar","spend":1105}]},
    "encoding":{"x":{"field":"month","type":"ordinal","title":"Month"},
    "y":{"field":"spend","type":"quantitative","title":"Spend","unit":"€"}}}"#;

const LINES: &str = r#"{"mark":"line","data":{"values":[
    {"day":1,"visits":3,"site":"Shop"},{"day":2,"visits":5,"site":"Shop"},{"day":3,"visits":4,"site":"Shop"},
    {"day":1,"visits":2,"site":"Blog"},{"day":2,"visits":6,"site":"Blog"},{"day":3,"visits":7,"site":"Blog"}]},
    "encoding":{"x":{"field":"day","type":"quantitative"},
    "y":{"field":"visits","type":"quantitative"},"color":{"field":"site"}}}"#;

/// A label's width at 7 px a character.
fn measure(text: &str) -> f32 {
    #[expect(clippy::cast_precision_loss, reason = "a label is short")]
    let width = text.chars().count() as f32 * 7.;
    width
}

#[test]
fn a_bar_chart_draws_a_bar_per_point_inside_its_box() {
    let spec = ensemblr_chart::parse(BAR).unwrap();
    let drawing = plot::draw(&spec, (0., 0., 600., plot::HEIGHT), &measure);
    let bars: Vec<_> = drawing
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Bar { bounds, .. } => Some(*bounds),
            _ => None,
        })
        .collect();
    assert_eq!(bars.len(), 3);
    for (x, y, width, height) in bars {
        assert!(x >= drawing.left && x + width <= drawing.right + 0.5);
        assert!(y >= 0. && y + height <= plot::HEIGHT && height > 0.);
    }
    let labels: Vec<&str> = drawing
        .labels
        .iter()
        .map(|label| label.text.as_str())
        .collect();
    for month in ["Jan", "Feb", "Mar"] {
        assert!(labels.contains(&month), "{labels:?}");
    }
    assert_ne!(drawing.grid, Vec::<f32>::new());
}

#[test]
fn a_line_chart_of_two_series_draws_two_lines_with_their_own_markers() {
    let spec = ensemblr_chart::parse(LINES).unwrap();
    let drawing = plot::draw(&spec, (0., 0., 600., plot::HEIGHT), &measure);
    let lines = drawing
        .marks
        .iter()
        .filter(|mark| matches!(mark, Mark::Line { .. }))
        .count();
    assert_eq!(lines, 2);
    let markers: Vec<(usize, Marker)> = drawing
        .marks
        .iter()
        .filter_map(|mark| match mark {
            Mark::Dot { series, marker, .. } => Some((*series, *marker)),
            _ => None,
        })
        .collect();
    assert_eq!(markers.len(), 6);
    let first = markers.iter().find(|(series, _)| *series == 0).unwrap().1;
    let second = markers.iter().find(|(series, _)| *series == 1).unwrap().1;
    assert_ne!(first, second);
    assert_eq!(spec.series_names().len(), 2);
}

#[test]
fn a_time_axis_reads_as_the_system_writes_dates() {
    let spec = ensemblr_chart::parse(
        r#"{"mark":"line","data":{"values":[{"d":"2026-03-01","v":1},{"d":"2026-03-09","v":2}]},
        "encoding":{"x":{"field":"d","type":"temporal"},"y":{"field":"v","type":"quantitative"}}}"#,
    )
    .unwrap();
    let drawing = plot::draw(&spec, (0., 0., 600., plot::HEIGHT), &measure);
    let labels: Vec<&str> = drawing
        .labels
        .iter()
        .map(|label| label.text.as_str())
        .collect();
    let first = crate::clock::date(chrono::NaiveDate::from_ymd_opt(2026, 3, 1).unwrap());
    assert!(labels.contains(&first.as_str()), "{labels:?}");
    assert!(
        !labels.iter().any(|label| label.contains("Mar 1")),
        "{labels:?}"
    );
}

/// An answer drawn in the shared renderer, its pictures through `media`.
struct Answer {
    markdown: &'static str,
    media: Option<Arc<dyn Resolver>>,
}

impl Render for Answer {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().w(gpui::px(720.)).child(
            TextView::markdown("answer", self.markdown)
                .selectable(true)
                .plugin(
                    Answers::answer(Shown {
                        link_cards: true,
                        ..Shown::DEFAULT
                    })
                    .media(self.media.clone()),
                ),
        )
    }
}

/// Opens a window showing `markdown`, its pictures through `media`, drawn until
/// it has settled, and returns its context from `cx`.
fn open<'a>(
    markdown: &'static str,
    media: Option<Arc<dyn Resolver>>,
    cx: &'a mut TestAppContext,
) -> &'a mut VisualTestContext {
    cx.update(gpui_component::init);
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|_| Answer { markdown, media });
        Root::new(view, window, cx)
    });
    settle(cx, 3);
    cx
}

const CHART: &str = concat!(
    "```chart\n",
    r#"{"mark":"bar","title":"Spend","data":{"values":[{"m":"Jan","s":1},{"m":"Feb","s":2}]},"encoding":{"x":{"field":"m","type":"ordinal"},"y":{"field":"s","type":"quantitative"}}}"#,
    "\n```\n"
);

#[gpui::test]
fn view_data_swaps_the_chart_for_its_table_and_back(cx: &mut TestAppContext) {
    let cx = open(CHART, None, cx);
    assert!(cx.debug_bounds("chart-0").is_some());
    assert!(cx.debug_bounds("chart-table-0").is_none());
    click("chart-data-0", cx);
    assert!(cx.debug_bounds("chart-table-0").is_some());
    click("chart-data-0", cx);
    assert!(cx.debug_bounds("chart-table-0").is_none());
}

#[gpui::test]
fn copy_puts_the_charts_data_on_the_clipboard_as_tsv(cx: &mut TestAppContext) {
    let cx = open(CHART, None, cx);
    click("chart-copy-0", cx);
    let copied = cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("m\ts\nJan\t1\nFeb\t2\n"));
}

#[gpui::test]
fn a_charts_copied_mark_goes_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let cx = open(CHART, None, cx);
    click("chart-copy-0", cx);
    assert!(cx.debug_bounds("chart-copied-0").is_some());
    cx.simulate_mouse_move(
        gpui::point(gpui::px(900.), gpui::px(900.)),
        None,
        gpui::Modifiers::default(),
    );
    cx.update(|window, cx| {
        let _drawn = window.draw(cx);
    });
    assert!(cx.debug_bounds("chart-copied-0").is_none());
}

#[test]
fn a_chart_cut_short_is_unfinished_only_until_its_fence_closes() {
    assert!(!super::chart::closed("```chart\n{\"mark\": "));
    assert!(!super::chart::closed("```chart"));
    assert!(super::chart::closed("```chart\n{\"mark\": \n```\n"));
    assert!(super::chart::closed("~~~chart\n{\"mark\": \n  ~~~"));
}

#[gpui::test]
fn a_chart_that_doesnt_parse_keeps_its_code_and_says_so(cx: &mut TestAppContext) {
    let cx = open("```chart\n{\"mark\": \"pie\", \n```\n", None, cx);
    assert!(cx.debug_bounds("chart-failed-0").is_some());
    assert!(cx.debug_bounds("chart-0").is_none());
}

#[gpui::test]
fn the_renderer_reads_only_files_the_resolver_returned(cx: &mut TestAppContext) {
    DRAWN.with(|drawn| drawn.borrow_mut().clear());
    let fake = Fake::new(vec![
        ("shown.png", vec![Media::file("/task/shown.png")]),
        ("/etc/secret.png", vec![blocked("secret.png", false)]),
        ("https://x.test/a.png", vec![blocked("x.test", true)]),
    ]);
    let markdown = "![ok](shown.png)\n\n![no](/etc/secret.png)\n\n![web](https://x.test/a.png)\n\n\
        Inline ![pixel](https://tracker.test/p.gif) in a line.\n\n<img src=\"/home/me/raw.png\">\n";
    let cx = open(markdown, Some(fake.clone()), cx);
    let drawn = DRAWN.with(|drawn| drawn.borrow().clone());
    assert!(!drawn.is_empty(), "the shown picture was never read");
    assert!(
        drawn
            .iter()
            .all(|path| path == &PathBuf::from("/task/shown.png")),
        "{drawn:?}"
    );
    // The blocked web picture offers Load image; the one inside a line of
    // text was never even asked about.
    assert!(cx.debug_bounds("load-image-42-0").is_some());
    assert_eq!(fake.asked("https://x.test/a.png"), 1);
    assert_eq!(fake.asked("https://tracker.test/p.gif"), 0);
}

#[gpui::test]
fn a_local_document_alone_on_its_line_is_never_a_card(cx: &mut TestAppContext) {
    let fake = Fake::new(vec![]);
    let markdown = "[report](/home/me/report.pdf)\n\n[notes](https://example.com/notes)\n";
    let _cx = open(markdown, Some(fake.clone()), cx);
    // The web link is asked about for a card; the document stays a plain
    // link of the outer view, with the app's handler.
    assert_eq!(fake.asked("https://example.com/notes"), 1);
    assert_eq!(fake.asked("/home/me/report.pdf"), 0);
}

#[test]
fn only_a_picture_or_a_video_goes_to_the_systems_app() {
    use std::path::Path;
    assert!(super::media::openable(Path::new("/task/chart.PNG")));
    assert!(super::media::openable(Path::new("/task/clip.mp4")));
    assert!(!super::media::openable(Path::new("/task/run.command")));
    assert!(!super::media::openable(Path::new("/task/drawing.svg")));
    assert!(!super::media::openable(Path::new("/task/no-extension")));
}

#[test]
fn a_video_swapped_for_a_link_to_a_script_never_opens() {
    let task = tempfile::tempdir().unwrap();
    let (clip, script) = (
        task.path().join("clip.mp4"),
        task.path().join("run.command"),
    );
    std::fs::write(&clip, b"video").unwrap();
    std::fs::write(&script, b"#!/bin/sh").unwrap();
    assert_eq!(
        super::media::openable_file(&clip),
        Some(std::fs::canonicalize(&clip).unwrap())
    );

    std::fs::remove_file(&clip).unwrap();
    std::os::unix::fs::symlink(&script, &clip).unwrap();
    assert_eq!(super::media::openable_file(&clip), None);
    // Nor a directory called as a video is.
    std::fs::create_dir(task.path().join("folder.mp4")).unwrap();
    assert_eq!(
        super::media::openable_file(&task.path().join("folder.mp4")),
        None
    );
}

#[test]
fn a_reference_style_picture_is_its_alt_text_never_a_picture() {
    use gpui_component::text::markdown_ast::{ImageReference, Node, ReferenceKind};
    let node = Node::ImageReference(ImageReference {
        position: None,
        alt: "chart".to_owned(),
        reference_kind: ReferenceKind::Full,
        identifier: "x".to_owned(),
        label: Some("x".to_owned()),
    });
    let words = super::parse::inline(&node).expect("a reference picture is guarded");
    assert_eq!(words.as_text(), "chart");
}
