//! The shared timeline's gallery (ADR 0131, `docs/timeline.md`): every
//! entry kind and state, drawn through `ensemblr_ui::timeline` with
//! Concierge's preset, and one Ensemblr session with Ensemblr's preset as
//! climb 4's target. Each scene renders light and dark, at the Main
//! window's usual size and at its smallest, as
//! `timeline-<scene>-<size>-<mode>.png`.

mod fixtures;

use std::path::Path;

use std::rc::Rc;

use ensemblr_ui::timeline::actions::{OnChoice, OnLine};
use ensemblr_ui::timeline::{Actions, CallState, Column, Line, Preset};
use gpui::{
    AppContext as _, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div,
    px, size,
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
const SIZES: [(&str, f32, f32); 2] = [("main", 1280., 820.), ("min", 760., 520.)];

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
        ("notes", concierge, fixtures::notes()),
        ("working-rows", concierge, fixtures::working()),
        ("ensemblr", Preset::ensemblr(), fixtures::ensemblr()),
    ]
}

/// Callbacks that do nothing, so every control a line offers shows.
fn actions() -> Actions {
    let line: OnLine = Rc::new(|_, _, _| {});
    let choice: OnChoice = Rc::new(|_, _, _, _| {});
    Actions {
        toggle: Some(line.clone()),
        copy: Some(line.clone()),
        copy_plain: Some(line.clone()),
        branch: Some(line.clone()),
        restore: Some(line.clone()),
        act: Some(line),
        recover: Some(choice.clone()),
        answer: Some(choice),
        ..Actions::default()
    }
}

/// Renders `lines` with `preset` at `width` × `height` in `mode` to `path`.
fn render(
    preset: Preset,
    lines: Vec<Line>,
    (width, height): (f32, f32),
    mode: ThemeMode,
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
    for (name, preset, lines) in scenes() {
        for (size_name, width, height) in SIZES {
            for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
                let path = directory.join(format!("timeline-{name}-{size_name}-{suffix}.png"));
                render(preset, lines.clone(), (width, height), mode, &path);
            }
        }
    }
}
