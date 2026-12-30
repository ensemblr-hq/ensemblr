//! `--bench <scenario.json> --bench-report <file>` (phase 7 §3; feature
//! `bench`, compiled out of every other build, ADR 0108): plays the
//! scenario `ensemblr-bench` wrote in the real Main window and reports
//! what GPUI's profiler saw.
//!
//! - Frame time is a frame's `Window::draw` plus its present: the UI
//!   thread's work, not the GPU's or the compositor's.
//! - Input latency runs from a synthetic key's dispatch
//!   (`dispatch_keystroke`, which skips the OS's delivery) to the end of
//!   presenting the frame that shows it, from the window's own histogram.
//! - A switch runs from `AppState::select` to the end of presenting the
//!   first frame drawn after it. Phase 7 shows no Workspace detail, so that
//!   frame is the settled one; phase 8 moves the end to the timeline's.
//! - Interactive is the end of presenting the first frame drawn once the
//!   app is connected, its summaries applied and its window open, on
//!   `CLOCK_MONOTONIC`, which the bench reads before it spawns the app.
//!
//! The bench samples the app's CPU and RSS from the operating system, in
//! the steps' windows and after them, while the window stays open idle.

mod diff;
mod dock;
mod report;
mod settings;
mod transcript;
mod typing;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::base::Root;
use gpui::{
    App, AppContext as _, AsyncApp, Entity, FrameEvent, FrameTiming, FrameTimingCollector,
    InputLatencySnapshot, Keystroke, Modifiers, Pixels, PlatformInput, Point, PresentTiming,
    ScrollDelta, ScrollEvent, TouchPhase, WindowHandle, point, px,
};
use report::{Phase, Report, Scenario, Stats, Step, ViewName};

use super::{Ensemblr, show_main};
use crate::model::{Connection, View};
use crate::state::app::AppState;
use crate::state::layout::SavedWindow;
use crate::ui::main_window::MainWindow;

/// How often the frame events are drained, so the profiler's ring never
/// wraps.
const DRAIN_EVERY: Duration = Duration::from_millis(250);

/// How long the app gets to connect and draw its first frame.
const PATIENCE: Duration = Duration::from_secs(30);

/// How often the start is checked on while the app connects.
const STARTING_POLL: Duration = Duration::from_millis(5);

/// The keys typed, in turn: a letter, then taking it back, so the filter
/// keeps changing and never empties the list for long.
const KEYS: [&str; 2] = ["a", "backspace"];

/// `--bench` and `--bench-report`.
#[derive(Debug, Default)]
pub(super) struct Args {
    scenario: Option<PathBuf>,
    report: Option<PathBuf>,
}

impl Args {
    /// Takes `flag`'s `value`.
    pub(super) fn set(&mut self, flag: &str, value: PathBuf) {
        match flag {
            "--bench" => self.scenario = Some(value),
            _ => self.report = Some(value),
        }
    }

    /// Both files, or neither.
    pub(super) fn finish(self) -> Result<Option<Self>, String> {
        match (&self.scenario, &self.report) {
            (Some(_), Some(_)) => Ok(Some(self)),
            (None, None) => Ok(None),
            _ => Err("--bench and --bench-report go together".to_owned()),
        }
    }
}

/// Plays `args`' scenario in the Main window, then writes the report and
/// quits, or stays open when the scenario says. A run that can't measure
/// logs why and quits without a report.
pub(super) fn start(args: &Args, cx: &mut App) {
    let (Some(scenario), Some(report)) = (args.scenario.clone(), args.report.clone()) else {
        return;
    };
    let scenario: Scenario = match read(&scenario) {
        Ok(scenario) => scenario,
        Err(error) => return fail(&error, cx),
    };
    let ensemblr = cx.global::<Ensemblr>();
    let (app, layout) = (ensemblr.app.clone(), ensemblr.layout.clone());
    let size = scenario.window;
    layout.update(cx, |layout, cx| {
        layout.update(
            |saved| {
                saved.window = Some(SavedWindow {
                    width: size.width,
                    height: size.height,
                    x: None,
                    y: None,
                    maximized: false,
                });
            },
            cx,
        );
    });
    gpui::profiler::set_trace_enabled(true);
    let ready = Rc::new(Cell::new(None));
    let stamp = Rc::clone(&ready);
    let others = scenario.environments;
    let watching = cx.observe(&app, move |app, cx| {
        let app = app.read(cx);
        if stamp.get().is_none()
            && app.connection() == Connection::Ready
            && app.store().revision() > 0
            && app.project_stores().len() > others
        {
            stamp.set(Some(Instant::now()));
        }
    });
    let Some(main) = show_main(cx) else {
        return fail("the Main window didn't open", cx);
    };
    cx.spawn(async move |cx| {
        let played = play(&scenario, &app, main, &ready, cx).await;
        drop(watching);
        let written = played.and_then(|played| write(&played, &report));
        cx.update(|cx| match written {
            // Idle from here; the bench measures it.
            Ok(()) if scenario.stay_open => {
                let _was_on = gpui::profiler::set_trace_enabled(false);
            }
            Ok(()) => cx.quit(),
            Err(error) => fail(&error, cx),
        });
    })
    .detach();
}

/// The scenario in `file`.
fn read(file: &Path) -> Result<Scenario, String> {
    let text =
        std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))?;
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", file.display()))
}

/// Writes `report` to `file` whole: beside it first, then renamed over it,
/// so the bench never reads half of one.
fn write(report: &Report, file: &Path) -> Result<(), String> {
    let json = serde_json::to_string(report).map_err(|error| error.to_string())?;
    let partial = file.with_extension("partial");
    std::fs::write(&partial, json)
        .and_then(|()| std::fs::rename(&partial, file))
        .map_err(|error| format!("{}: {error}", file.display()))
}

/// Says why the run couldn't measure, and quits.
fn fail(error: &str, cx: &App) {
    tracing::error!(%error, "the bench run couldn't measure");
    cx.quit();
}

/// Plays `scenario` in `main` once `ready` is stamped.
async fn play(
    scenario: &Scenario,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    ready: &Cell<Option<Instant>>,
    cx: &mut AsyncApp,
) -> Result<Report, String> {
    let mut frames = Frames::new();
    let ready = wait_until_ready(ready, cx).await?;
    let interactive = frames.first_after(ready, PATIENCE, cx).await?;
    let window = cx
        .update(|cx| {
            main.update(cx, |_, window, _| {
                let size = window.viewport_size();
                report::Window {
                    width: f32::from(size.width),
                    height: f32::from(size.height),
                    scale: window.scale_factor(),
                }
            })
        })
        .map_err(|error| error.to_string())?;
    let visible = scenario.visible_workspace;
    cx.update(|cx| app.update(cx, |app, cx| app.select(visible, cx)));
    wait(Duration::from_millis(scenario.warmup_ms), &mut frames, cx).await;
    frames.take();
    let mut phases = Vec::new();
    for step in &scenario.steps {
        frames.restart();
        phases.extend(play_step(step, scenario, app, main, &mut frames, cx).await?);
    }
    Ok(Report {
        interactive_at_monotonic_ns: monotonic_ns(interactive.present.present_end),
        window,
        phases,
    })
}

/// Plays one of `scenario`'s steps: its phase, if it measures one.
async fn play_step(
    step: &Step,
    scenario: &Scenario,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Option<Phase>, String> {
    Ok(match step {
        Step::Stream { label, ms } => {
            let hz = scenario.refresh_hz;
            Some(stream_shown((label, *ms, hz), app, main, frames, cx).await?)
        }
        Step::Typing { ms, keys_per_s } => Some(typing(*ms, *keys_per_s, main, cx).await?),
        Step::Switch {
            count,
            every_ms,
            workspaces,
        } => Some(switch(*count, *every_ms, workspaces, app, frames, cx).await?),
        Step::View { view } => {
            let view = view_of(*view);
            cx.update(|cx| app.update(cx, |app, cx| app.show(view, cx)));
            None
        }
        step @ (Step::OpenTranscript { .. } | Step::Fling { .. }) => {
            Some(transcript::play(step, app, main, frames, cx).await?)
        }
        step @ Step::ComposerTyping { .. } => Some(typing::play(step, main, frames, cx).await?),
        Step::Dock { open, tab } => {
            dock::show(scenario.visible_workspace, *open, *tab, cx);
            None
        }
        Step::TerminalsHidden { ms } => Some(dock::hidden(*ms, frames, cx).await),
        step @ (Step::DiffOpen { .. } | Step::DiffScroll { .. }) => {
            Some(diff::play(step, app, main, frames, cx).await?)
        }
        step @ (Step::OpenSettings { .. } | Step::PaletteTyping { .. }) => {
            Some(settings::play(step, app, main, frames, cx).await?)
        }
    })
}

/// The view a step names.
const fn view_of(name: ViewName) -> View {
    match name {
        ViewName::Workspace => View::Workspace,
        ViewName::Board => View::Board,
        ViewName::History => View::History,
    }
}

/// When the app was first connected with its summaries applied.
async fn wait_until_ready(
    ready: &Cell<Option<Instant>>,
    cx: &mut AsyncApp,
) -> Result<Instant, String> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(at) = ready.get() {
            return Ok(at);
        }
        if Instant::now() > deadline {
            return Err("the app didn't connect to the bench's daemon in 30 s".to_owned());
        }
        cx.background_executor().timer(STARTING_POLL).await;
    }
}

/// Plays the stream step `label`, `ms` long on a screen of `refresh_hz`. On
/// the Workspace view, a Session that streams is in the open tab of `main`, of
/// `app`, first. It counts `frames` through `cx` and returns the phase.
///
/// # Errors
///
/// When no Session streams there, or no frame was drawn.
async fn stream_shown(
    (label, ms, refresh_hz): (&str, u64, f64),
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    if cx.update(|cx| app.read(cx).view()) == View::Workspace {
        transcript::show_streaming(app, main, frames, cx).await?;
    }
    stream(label, ms, refresh_hz, frames, cx).await
}

/// A `ms` long stream step.
async fn stream(
    label: &str,
    ms: u64,
    refresh_hz: f64,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    frames.drain();
    frames.take();
    let from = Instant::now();
    wait(Duration::from_millis(ms), frames, cx).await;
    let to = Instant::now();
    let seen = frames.take();
    let period = Duration::from_secs_f64(1.0 / refresh_hz);
    let dropped = seen
        .iter()
        .filter_map(|frame| frame.present.animation_interval)
        .filter(|interval| interval.as_secs_f64() > 1.5 * period.as_secs_f64())
        .count();
    let frame_ms = seen
        .iter()
        .map(|frame| ms_of(frame.draw.draw_duration() + frame.present.present_duration()))
        .collect();
    let dirty_ms = seen
        .iter()
        .filter_map(|frame| {
            let dirty = frame.draw.dirty_at?;
            Some(ms_of(frame.present.present_end.duration_since(dirty)))
        })
        .collect();
    let none = || format!("no frame was drawn during {label}");
    Ok(Phase::Stream {
        label: label.to_owned(),
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        frames: count(seen.len()),
        frame_ms: Stats::of(frame_ms).ok_or_else(none)?,
        dirty_to_present_ms: Stats::of(dirty_ms).ok_or_else(none)?,
        dropped: count(dropped),
    })
}

/// What `ready` finds in `main` within `patience`, if it finds it. The
/// window draws meanwhile, so what its next frame does has happened: the
/// keyboard coming back after a blur, a view made in its parent's render.
async fn until<T>(
    main: WindowHandle<Root>,
    patience: Duration,
    cx: &mut AsyncApp,
    ready: impl Fn(&mut gpui::Window, &mut App) -> Option<T>,
) -> Result<Option<T>, String> {
    let deadline = Instant::now() + patience;
    loop {
        let found = cx
            .update_window(main.into(), |_, window, cx| ready(window, cx))
            .map_err(|error| error.to_string())?;
        if found.is_some() || Instant::now() > deadline {
            return Ok(found);
        }
        cx.background_executor().timer(STARTING_POLL).await;
    }
}

/// Waits `duration`, draining frames meanwhile.
async fn wait(duration: Duration, frames: &mut Frames, cx: &mut AsyncApp) {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        cx.background_executor()
            .timer(DRAIN_EVERY.min(end - Instant::now()))
            .await;
        frames.drain();
    }
}

/// How long an open waits for a frame once its content is in, before it
/// asks the window to draw one.
const FRAME_WAIT: Duration = Duration::from_millis(50);

/// Runs `act` on `main`'s window alone, in `cx`.
///
/// Not through `main.update`: that would hold the root view, and a keystroke
/// draws the window first, which renders that view again.
fn in_window(
    main: WindowHandle<Root>,
    cx: &mut AsyncApp,
    act: &dyn Fn(&mut gpui::Window, &mut App),
) -> Result<(), String> {
    cx.update_window(main.into(), |_, window, cx| act(window, cx))
        .map_err(|error| error.to_string())
}

/// The Main window's view, from `main` through `cx`.
fn main_window(main: WindowHandle<Root>, cx: &mut AsyncApp) -> Result<Entity<MainWindow>, String> {
    cx.update(|cx| {
        main.update(cx, |root, _, _| {
            root.view().clone().downcast::<MainWindow>().ok()
        })
    })
    .map_err(|error| error.to_string())?
    .ok_or_else(|| "the Main window isn't Ensemblr's".to_owned())
}

/// The input latency `main`'s window has recorded so far, read in `cx`.
fn input_latency(
    main: WindowHandle<Root>,
    cx: &mut AsyncApp,
) -> Result<InputLatencySnapshot, String> {
    cx.update(|cx| main.update(cx, |_, window, _| window.input_latency_snapshot()))
        .map_err(|error| error.to_string())
}

/// How long the input `main`'s window got since `before` took to reach a
/// frame, read in `cx`.
///
/// # Errors
/// `unreached` when no input reached one, or why the window couldn't be read.
fn input_since(
    main: WindowHandle<Root>,
    before: &InputLatencySnapshot,
    unreached: &str,
    cx: &mut AsyncApp,
) -> Result<Stats, String> {
    let mut latency = input_latency(main, cx)?.latency_histogram;
    latency
        .subtract(&before.latency_histogram)
        .map_err(|error| error.to_string())?;
    if latency.is_empty() {
        return Err(unreached.to_owned());
    }
    Ok(Stats {
        p50: ns_ms(latency.value_at_quantile(0.5)),
        p99: ns_ms(latency.value_at_quantile(0.99)),
        max: ns_ms(latency.max()),
    })
}

/// Sends `main`'s window, through `cx`, a wheel event at `position` that
/// moves the content `by` pixels, down when positive.
fn wheel(
    main: WindowHandle<Root>,
    position: Point<Pixels>,
    by: f32,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let event = PlatformInput::Scroll(ScrollEvent {
        position,
        delta: ScrollDelta::Pixels(point(px(0.), px(by))),
        modifiers: Modifiers::default(),
        touch_phase: TouchPhase::Moved,
        ..Default::default()
    });
    cx.update(|cx| {
        main.update(cx, |_, window, cx| {
            let _handled = window.dispatch_event(event, cx);
        })
    })
    .map_err(|error| error.to_string())
}

/// Asks `main`'s window to draw again, through `cx`.
fn refresh(main: WindowHandle<Root>, cx: &mut AsyncApp) {
    let _gone = cx.update(|cx| main.update(cx, |_, window, _| window.refresh()));
}

/// The frame of `frames` that painted what `main`'s window had in at
/// `ready`, drawn anew when nothing changed after it landed.
///
/// The frame must be drawn within `patience` of `ready`, the caller's own
/// bound on one open. It waits through `cx`.
async fn painted(
    main: WindowHandle<Root>,
    ready: Instant,
    patience: Duration,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Frame, String> {
    if let Ok(frame) = frames.first_after(ready, FRAME_WAIT, cx).await {
        return Ok(frame);
    }
    refresh(main, cx);
    frames.first_after(ready, patience, cx).await
}

/// A `ms` long typing step into the sidebar's filter, `keys_per_s` keys a
/// second. The filter loses focus after it, so the idle window has no
/// caret blinking.
///
/// It types into `main` through `cx`.
async fn typing(
    ms: u64,
    keys_per_s: u32,
    main: WindowHandle<Root>,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let keys = KEYS
        .iter()
        .map(|key| Keystroke::parse(key).map_err(|error| error.to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    let view = main_window(main, cx)?;
    in_window(main, cx, &|window, cx| {
        let sidebar = view.read(cx).sidebar().clone();
        sidebar.update(cx, |sidebar, cx| sidebar.focus_filter(window, cx));
    })?;
    let before = input_latency(main, cx)?;
    let every = Duration::from_secs_f64(1.0 / f64::from(keys_per_s.max(1)));
    let from = Instant::now();
    let end = from + Duration::from_millis(ms);
    let mut sent = 0_usize;
    while Instant::now() < end {
        let key = keys[sent % keys.len()].clone();
        in_window(main, cx, &move |window, cx| {
            let _handled = window.dispatch_keystroke(key.clone(), cx);
        })?;
        sent += 1;
        cx.background_executor().timer(every).await;
    }
    let to = Instant::now();
    in_window(main, cx, &|window, cx| window.blur(cx))?;
    let input_ms = input_since(main, &before, "no key reached a frame", cx)?;
    Ok(Phase::Typing {
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        keys: count(sent),
        input_ms,
    })
}

/// `made` switches round `workspaces`, one every `every_ms`.
async fn switch(
    made: u32,
    every_ms: u64,
    workspaces: &[ensemblr_core::WorkspaceId],
    app: &Entity<AppState>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let every = Duration::from_millis(every_ms);
    let from = Instant::now();
    let mut switches = Vec::new();
    let made = usize::try_from(made).unwrap_or(usize::MAX);
    for (index, workspace) in workspaces.iter().cycle().take(made).enumerate() {
        frames.drain();
        frames.take();
        let at = Instant::now();
        let workspace = *workspace;
        cx.update(|cx| app.update(cx, |app, cx| app.select(workspace, cx)));
        let shown = frames
            .first_after(at, every, cx)
            .await
            .map_err(|_| format!("no frame showed switch {index} within {every_ms} ms"))?;
        switches.push(ms_of(shown.present.present_end.duration_since(at)));
        let next = at + every;
        if let Some(rest) = next.checked_duration_since(Instant::now()) {
            cx.background_executor().timer(rest).await;
        }
    }
    let to = Instant::now();
    Ok(Phase::Switch {
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        switches: count(switches.len()),
        switch_ms: Stats::of(switches).ok_or("no switch was made")?,
    })
}

/// One frame: its draw and the present that showed it.
#[derive(Debug, Clone, Copy)]
struct Frame {
    draw: FrameTiming,
    present: PresentTiming,
}

/// The frames GPUI's profiler recorded, each draw paired with its present.
struct Frames {
    collector: FrameTimingCollector,
    drawn: Option<FrameTiming>,
    seen: Vec<Frame>,
}

impl Frames {
    fn new() -> Self {
        Self {
            collector: FrameTimingCollector::new(),
            drawn: None,
            seen: Vec::new(),
        }
    }

    /// Starts again with nothing recorded, and empties GPUI's profiler: it
    /// keeps every thread's task timings, which the bench never reads, up
    /// to 16 MiB a thread while tracing is on, and over a soak they were
    /// counted as the app's own RSS.
    fn restart(&mut self) {
        let _off = gpui::profiler::set_trace_enabled(false);
        let _on = gpui::profiler::set_trace_enabled(true);
        *self = Self::new();
    }

    /// Pairs what the profiler recorded since the last drain.
    fn drain(&mut self) {
        for event in self.collector.collect_unseen() {
            match event {
                FrameEvent::Draw(draw) => self.drawn = Some(draw),
                FrameEvent::Present(present) => {
                    if let Some(draw) = self
                        .drawn
                        .take()
                        .filter(|draw| draw.window_id == present.window_id)
                    {
                        self.seen.push(Frame { draw, present });
                    }
                }
            }
        }
    }

    /// The frames paired since the last take.
    fn take(&mut self) -> Vec<Frame> {
        std::mem::take(&mut self.seen)
    }

    /// The first frame drawn after `at`, within `patience`.
    async fn first_after(
        &mut self,
        at: Instant,
        patience: Duration,
        cx: &mut AsyncApp,
    ) -> Result<Frame, String> {
        let deadline = at + patience;
        loop {
            self.drain();
            if let Some(frame) = self.seen.iter().find(|frame| frame.draw.draw_start >= at) {
                return Ok(*frame);
            }
            if Instant::now() > deadline {
                return Err("no frame was drawn".to_owned());
            }
            cx.background_executor().timer(STARTING_POLL).await;
        }
    }
}

/// `at` on `CLOCK_MONOTONIC`, in nanoseconds: `Instant` and the clock run
/// together, so it is now's reading less the time since `at`.
fn monotonic_ns(at: Instant) -> u64 {
    let now = Instant::now();
    let clock = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    let now_ns = u128::from(u64::try_from(clock.tv_sec).unwrap_or(0)) * 1_000_000_000
        + u128::from(u64::try_from(clock.tv_nsec).unwrap_or(0));
    let at_ns = now_ns.saturating_sub(now.saturating_duration_since(at).as_nanos())
        + at.saturating_duration_since(now).as_nanos();
    u64::try_from(at_ns).unwrap_or(u64::MAX)
}

/// `duration` in milliseconds.
fn ms_of(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1e3
}

/// `nanos` in milliseconds.
#[expect(
    clippy::cast_precision_loss,
    reason = "a latency in nanoseconds is far below 2^52"
)]
fn ns_ms(nanos: u64) -> f64 {
    nanos as f64 / 1e6
}

/// `len` as a count.
fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}
