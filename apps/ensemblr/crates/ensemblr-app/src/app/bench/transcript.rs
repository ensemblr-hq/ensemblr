//! The long transcript's steps (phase 8, Builder A; the plan's §4):
//! `OpenTranscript` opens the long Session's tab cold again and again,
//! timing each select to the first frame whose rows in view all show
//! their content and to the first present; `Fling` sends a synthetic
//! wheel event a frame through `Window::dispatch_event`, upward from the
//! newest entry, and counts frames, skeleton frames, pages read and the
//! entries the tab held.
//!
//! An open is cold: the tab before it is another Session's, so the long
//! one's timeline, its parsed text and its row heights are gone (a tab
//! off screen holds none), and the highlights are forgotten too. Its first
//! paint is the first frame drawn after the timeline said every row in
//! view shows its content, which is stricter than the frame that first
//! showed it by at most a frame.

use std::time::{Duration, Instant};

use ensemblr_client::SessionState;
use ensemblr_core::SessionId;
use gpui::base::Root;
use gpui::{AsyncApp, Entity, WindowHandle};

use super::report::{Phase, Stats, Step};
use super::{Frames, count, main_window, monotonic_ns, ms_of, painted, until, wait, wheel};
use crate::model::chat::TabKey;
use crate::state::app::AppState;
use crate::state::chat::tabs::TabsModel;
use crate::state::chat::timeline::SessionTimeline;
use ensemblr_ui::highlight::HighlightCache;

/// How long one open may take to show its content.
const PATIENCE: Duration = Duration::from_secs(10);

/// How long a tab opened for a streaming step gets to draw before the step
/// starts.
const SETTLE: Duration = Duration::from_secs(1);

/// How often an open is looked at while it loads.
const POLL: Duration = Duration::from_millis(1);

/// Plays `step`, an `OpenTranscript` or a `Fling`.
///
/// It acts on `app` and `main` through `cx`, counting `frames`.
pub(super) async fn play(
    step: &Step,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    match step {
        Step::OpenTranscript { session, repeat } => {
            open_transcript(*session, *repeat, app, main, frames, cx).await
        }
        Step::Fling {
            session,
            px_per_s,
            ms,
        } => fling(*session, *px_per_s, *ms, main, frames, cx).await,
        _ => Err("not a transcript step".to_owned()),
    }
}

/// The visible Workspace's tabs, from the Main window.
///
/// Read from `main` through `cx`.
fn tabs(main: WindowHandle<Root>, cx: &mut AsyncApp) -> Result<Entity<TabsModel>, String> {
    let view = main_window(main, cx)?;
    cx.update(|cx| view.read(cx).chat().read(cx).current().cloned())
        .ok_or_else(|| "the visible Workspace shows no tabs".to_owned())
}

/// A Session of the visible Workspace's other than `long`, for the tab
/// an open starts from.
fn other(long: SessionId, app: &Entity<AppState>, cx: &mut AsyncApp) -> Result<SessionId, String> {
    cx.update(|cx| {
        let app = app.read(cx);
        let workspace = app.selected()?;
        app.store()
            .sessions_of(workspace)
            .map(|session| session.id)
            .find(|id| *id != long)
    })
    .ok_or_else(|| "the visible Workspace has no other Session".to_owned())
}

/// Opens the tab of a Session of the visible Workspace whose turn runs, for a
/// step that measures streaming, unless the open tab is one. The window draws
/// it into `frames` for [`SETTLE`], which that step doesn't count.
///
/// The Workspace opens on its first tab, and that is the long transcript's:
/// setup made it before the load started its Sessions, and it is idle. The
/// steps that measure the long transcript leave its tab open too.
///
/// The tabs are in `main`, of `app`, reached through `cx`.
///
/// # Errors
///
/// When no turn runs there within [`PATIENCE`].
pub(super) async fn show_streaming(
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let tabs = tabs(main, cx)?;
    let open = cx.update(|cx| tabs.read(cx).active());
    let streaming = until(main, PATIENCE, cx, |_, cx| {
        let app = app.read(cx);
        let running: Vec<_> = app
            .store()
            .sessions_of(app.selected()?)
            .filter(|session| session.state == SessionState::Running)
            .map(|session| TabKey::Session(session.id))
            .collect();
        let first = running.first().copied();
        open.filter(|open| running.contains(open)).or(first)
    })
    .await?
    .ok_or("no Session of the visible Workspace streams")?;
    if open != Some(streaming) {
        activate(&tabs, streaming, cx);
        wait(SETTLE, frames, cx).await;
    }
    Ok(())
}

/// Opens `key`'s tab.
fn activate(tabs: &Entity<TabsModel>, key: TabKey, cx: &mut AsyncApp) {
    cx.update(|cx| tabs.update(cx, |tabs, cx| tabs.activate(key, cx)));
}

/// The open tab's timeline, if it is `session`'s.
fn timeline_of(
    tabs: &Entity<TabsModel>,
    session: SessionId,
    cx: &mut AsyncApp,
) -> Option<Entity<SessionTimeline>> {
    cx.update(|cx| {
        tabs.read(cx)
            .timeline()
            .filter(|timeline| timeline.read(cx).session() == session)
            .cloned()
    })
}

/// Whether `timeline` shows its content in view.
fn shows_content(timeline: Option<&Entity<SessionTimeline>>, cx: &mut AsyncApp) -> bool {
    timeline.is_some_and(|timeline| cx.update(|cx| timeline.read(cx).shows_content()))
}

/// `repeat` cold opens of `long`'s tab.
///
/// The tab is in `main`, of `app`; `frames` times each open, through `cx`.
async fn open_transcript(
    long: SessionId,
    repeat: u32,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let tabs = tabs(main, cx)?;
    let other = other(long, app, cx)?;
    let from = Instant::now();
    let (mut first_paint, mut any_paint) = (Vec::new(), Vec::new());
    for index in 0..repeat {
        activate(&tabs, TabKey::Session(other), cx);
        let away = Instant::now();
        frames.first_after(away, PATIENCE, cx).await?;
        cx.update(HighlightCache::forget);
        frames.drain();
        frames.take();
        let at = Instant::now();
        activate(&tabs, TabKey::Session(long), cx);
        let shown = frames
            .first_after(at, PATIENCE, cx)
            .await
            .map_err(|_| format!("open {index}: no frame was drawn"))?;
        any_paint.push(ms_of(shown.present.present_end.duration_since(at)));
        let ready = until_content(long, &tabs, at, cx).await?;
        let painted = painted(main, ready, PATIENCE, frames, cx).await?;
        first_paint.push(ms_of(painted.present.present_end.duration_since(at)));
    }
    let none = || "no transcript was opened".to_owned();
    Ok(Phase::OpenTranscript {
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(Instant::now()),
        repeats: u64::from(repeat),
        first_paint_ms: Stats::of(first_paint).ok_or_else(none)?,
        any_paint_ms: Stats::of(any_paint).ok_or_else(none)?,
    })
}

/// When `long`'s timeline, opened at `at`, first said its rows in view
/// show their content.
async fn until_content(
    long: SessionId,
    tabs: &Entity<TabsModel>,
    at: Instant,
    cx: &mut AsyncApp,
) -> Result<Instant, String> {
    loop {
        let timeline = timeline_of(tabs, long, cx);
        if shows_content(timeline.as_ref(), cx) {
            return Ok(Instant::now());
        }
        if at.elapsed() > PATIENCE {
            let awaits = timeline.map_or(Some("its timeline"), |timeline| {
                cx.update(|cx| timeline.read(cx).content_awaits())
            });
            return Err(format!(
                "the long transcript never showed its content: it waits for {}",
                awaits.unwrap_or("nothing any more")
            ));
        }
        cx.background_executor().timer(POLL).await;
    }
}

/// Flings up through `long`'s timeline from its newest entry at
/// `px_per_s` for `ms`, a wheel event a frame.
///
/// Drives `main` through `cx`, counting `frames`.
async fn fling(
    long: SessionId,
    px_per_s: u32,
    ms: u64,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let tabs = tabs(main, cx)?;
    activate(&tabs, TabKey::Session(long), cx);
    let timeline = timeline_of(&tabs, long, cx).ok_or("the long tab has no timeline")?;
    until_content(long, &tabs, Instant::now(), cx).await?;
    cx.update(|cx| timeline.update(cx, SessionTimeline::jump_to_latest));
    frames.drain();
    frames.take();
    let from = Instant::now();
    let end = from + Duration::from_millis(ms);
    let mut last = from;
    let mut skeleton_frames = 0_u64;
    while Instant::now() < end {
        frames.first_after(last, Duration::from_secs(1), cx).await?;
        let now = Instant::now();
        let step = f64::from(px_per_s) * now.duration_since(last).as_secs_f64();
        last = now;
        if !cx.update(|cx| timeline.read(cx).shows_content()) {
            skeleton_frames += 1;
        }
        let at = cx.update(|cx| timeline.read(cx).list().viewport_bounds().center());
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a frame's scroll is a few hundred pixels"
        )]
        wheel(main, at, step as f32, cx)?;
    }
    let to = Instant::now();
    frames.drain();
    let seen = frames.take();
    let frame_ms: Vec<f64> = seen
        .iter()
        .map(|frame| ms_of(frame.draw.draw_duration() + frame.present.present_duration()))
        .collect();
    let paging = cx.update(|cx| timeline.read(cx).paging().clone());
    Ok(Phase::Fling {
        from_ns: monotonic_ns(from),
        to_ns: monotonic_ns(to),
        frames: count(seen.len()),
        frame_ms: Stats::of(frame_ms).ok_or("no frame was drawn during the fling")?,
        skeleton_frames,
        pages_fetched: paging.pages,
        page_ms: Stats::of(paging.page_ms),
        cached_entries_max: count(paging.held_max),
    })
}
