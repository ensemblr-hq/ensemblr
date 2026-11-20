//! The shared timeline's gallery (ADR 0131, `docs/timeline.md`): every
//! entry kind and state, drawn through `ensemblr_ui::timeline` with
//! Concierge's preset, and one Ensemblr session with Ensemblr's preset as
//! climb 4's target. Each scene renders light and dark, at the Main
//! window's usual size and at its smallest, as
//! `timeline-<scene>-<size>-<mode>.png`.

mod files;
mod fixtures;
mod image_reads;
mod stacks;

use std::path::Path;

use std::rc::Rc;

use ensemblr_ui::timeline::actions::{OnChoice, OnLine};
use ensemblr_ui::timeline::{Actions, CallState, Column, Line, Preset};
use gpui::{
    AppContext as _, Context, IntoElement, Modifiers, MouseMoveEvent, ParentElement as _, Point,
    Render, Styled as _, Window, div, px, size,
};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode, v_flex};

use super::snapshot_app;

/// A column of fixture lines on the history's surface.
struct Gallery {
    column: Column,
    lines: Vec<Line>,
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let (column, lines) = (self.column.clone(), self.lines.clone());
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                v_flex()
                    .w_full()
                    .children((0..lines.len()).map(|index| column.row(&lines, index, cx))),
            )
    }
}

/// The sizes each scene renders at: the Main window's usual and its least.
const SIZES: [(&str, f32, f32); 2] = [
    ("main", 1280., 820.),
    ("min", crate::app::MIN_SIZE.0, crate::app::MIN_SIZE.1),
];

/// The size a `-narrow` scene renders at: its column, 572 wide past the
/// gutters, holds two picture tiles where 712 would hold three.
const NARROW: (&str, f32, f32) = ("narrow", 620., 520.);

/// Each scene, by its name, with the preset it draws in and its lines.
fn scenes() -> Vec<(&'static str, Preset, Vec<Line>)> {
    let concierge = Preset::concierge();
    let calls = |state: CallState, extra: Option<Line>| {
        let mut lines = vec![fixtures::prompt("p", "Sum up March's invoices")];
        lines.extend(fixtures::every_kind(&state));
        lines.extend(extra);
        lines
    };
    vec![
        ("prompts", concierge, fixtures::prompts()),
        ("answers", concierge, fixtures::answers()),
        ("thinking", concierge, fixtures::thinking()),
        ("calls-running", concierge, calls(CallState::Running, None)),
        (
            "calls-done",
            concierge,
            calls(CallState::Done, Some(fixtures::opened_call())),
        ),
        (
            "calls-failed",
            concierge,
            calls(
                CallState::Failed { reason: None },
                Some(fixtures::failed_opened()),
            ),
        ),
        (
            "calls-waiting",
            concierge,
            calls(CallState::AwaitingApproval, None),
        ),
        ("calls-stopped", concierge, calls(CallState::Stopped, None)),
        ("calls-refused", concierge, calls(CallState::Refused, None)),
        ("settled", concierge, fixtures::settled(false)),
        ("settled-open", concierge, fixtures::settled(true)),
        ("subagents", concierge, fixtures::sub_agents()),
        ("tasks", concierge, fixtures::tasks()),
        ("approvals", concierge, fixtures::approvals()),
        ("questions", concierge, fixtures::questions()),
        (
            "changes",
            concierge,
            vec![
                fixtures::answer("a", "Here are the charts and the totals."),
                fixtures::tiles(),
            ],
        ),
        ("files-three", concierge, files::three()),
        ("files-twelve", concierge, files::twelve(false)),
        ("files-twelve-narrow", concierge, files::twelve(false)),
        ("files-twelve-all", concierge, files::twelve(true)),
        ("files-many", concierge, files::many()),
        ("prompt-links", concierge, files::linked_prompts()),
        ("notes", concierge, fixtures::notes()),
        ("working-rows", concierge, fixtures::working()),
        ("ensemblr", Preset::ensemblr(), fixtures::ensemblr()),
        ("image-read", concierge, image_reads::landscape(false)),
        ("image-read-portrait", concierge, image_reads::portrait()),
        (
            "image-read-placeholders",
            concierge,
            image_reads::placeholders(),
        ),
        (
            "image-read-ensemblr",
            Preset::ensemblr(),
            image_reads::landscape(true),
        ),
        ("subagent-table", concierge, image_reads::sub_agent_table()),
        ("nested-hover", concierge, image_reads::nested(false)),
        (
            "nested-hover-ensemblr",
            Preset::ensemblr(),
            image_reads::nested(true),
        ),
        ("stacked-cards", concierge, stacks::three()),
        (
            "stacked-cards-ensemblr",
            Preset::ensemblr(),
            stacks::three(),
        ),
        ("stacked-cards-open", concierge, stacks::two_one_open()),
        (
            "stacked-cards-open-ensemblr",
            Preset::ensemblr(),
            stacks::two_one_open(),
        ),
    ]
}

/// Where the pointer rests in a scene that shows a hover, at the column's
/// middle: on the first step under a card in a `nested-*` scene, on the
/// middle of three stacked cards, or on the first of two when the second
/// is open.
fn hover_of(name: &str, width: f32) -> Option<(f32, f32)> {
    let y = if name.starts_with("nested-hover") {
        NESTED_STEP_Y
    } else if name.starts_with("stacked-cards-open") {
        FIRST_CARD_Y
    } else if name.starts_with("stacked-cards") {
        FIRST_CARD_Y + CARD
    } else {
        return None;
    };
    Some((width / 2., y))
}

/// The room a scene of a file grid shown whole adds under the window's.
const TALL: f32 = 720.;

/// How far down a `nested-*` scene the first step under the card sits.
const NESTED_STEP_Y: f32 = 78.;
/// The middle of a scene's first card, which starts 24 px down.
const FIRST_CARD_Y: f32 = 40.;
/// A sub-agent card's height.
const CARD: f32 = 32.;

/// Callbacks that do nothing, so every control a line offers shows.
fn actions() -> Actions {
    let line: OnLine = Rc::new(|_, _, _| {});
    let choice: OnChoice = Rc::new(|_, _, _, _| {});
    Actions {
        files: Some(Rc::new(|_, _, _, _| {})),
        toggle: Some(line.clone()),
        copy: Some(line.clone()),
        copy_plain: Some(line.clone()),
        branch: Some(line.clone()),
        restore: Some(line.clone()),
        act: Some(line.clone()),
        details: Some(line),
        recover: Some(choice.clone()),
        answer: Some(choice),
        ..Actions::default()
    }
}

/// Renders `lines` with `preset` at `width` × `height` in `mode` to `path`,
/// the pointer at `hover` when the scene shows one.
fn render(
    (preset, lines): (Preset, Vec<Line>),
    (width, height): (f32, f32),
    mode: ThemeMode,
    hover: Option<(f32, f32)>,
    path: &Path,
) {
    let mut cx = snapshot_app();
    let window = cx
        .open_window(size(px(width), px(height)), |window, cx| {
            let view = cx.new(|_| Gallery {
                column: Column::new(preset, actions()),
                lines,
            });
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    cx.run_until_parked();
    // A table measures its columns as it draws; a second frame has them.
    let _first = cx.capture_screenshot(window.into()).unwrap();
    cx.update(gpui::App::refresh_windows);
    cx.run_until_parked();
    if let Some((x, y)) = hover {
        let before = cx.capture_screenshot(window.into()).unwrap();
        cx.update_window(window.into(), |_, window, cx| {
            let event = MouseMoveEvent {
                position: Point::new(px(x), px(y)),
                pressed_button: None,
                modifiers: Modifiers::default(),
            };
            window.dispatch_event(gpui::InputEvent::to_platform_input(event), cx);
        })
        .unwrap();
        cx.run_until_parked();
        let hovered = cx.capture_screenshot(window.into()).unwrap();
        assert!(
            hovered != before,
            "{}: the pointer at ({x}, {y}) lit nothing; has the nested step moved?",
            path.display()
        );
    }
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_timeline_kinds() {
    let directory = super::directory();
    std::fs::create_dir_all(&directory).unwrap();
    // `CONCIERGE_TIMELINE=image-read,nested` renders only the scenes
    // whose names start so.
    let only = std::env::var("CONCIERGE_TIMELINE").unwrap_or_default();
    let wanted = |name: &str| only.is_empty() || only.split(',').any(|pick| name.starts_with(pick));
    for (name, preset, lines) in scenes().into_iter().filter(|(name, ..)| wanted(name)) {
        // A narrow scene renders only at a width whose column holds two
        // picture tiles; the others at the Main window's sizes.
        let sizes: &[(&str, f32, f32)] = if name.ends_with("-narrow") {
            &[NARROW]
        } else {
            &SIZES
        };
        for &(size_name, width, height) in sizes {
            // A grid shown whole runs on past the window: room for its end.
            let height = if name == "files-twelve-all" {
                height + TALL
            } else {
                height
            };
            for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
                let path = directory.join(format!("timeline-{name}-{size_name}-{suffix}.png"));
                let hover = hover_of(name, width);
                render((preset, lines.clone()), (width, height), mode, hover, &path);
            }
        }
    }
}
