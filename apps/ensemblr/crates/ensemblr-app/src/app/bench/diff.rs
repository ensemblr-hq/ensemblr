//! The diff steps (phase 10, plan §4). `DiffOpen` opens a big file's diff
//! in a preview tab again and again, timing each open from
//! `ReviewState::open`, what Open Diff does, to the end of presenting the
//! first frame drawn once the code surface's document has its rows. The
//! preview tab goes before each open, so every open makes its surface and
//! reads its diff again; a cold one first rewrites the file's last line,
//! so its content is new to the daemon's caches and the app's.
//! `DiffScroll` sends a wheel event a frame down the code surface, a page
//! more every second, and times every frame.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ensemblr_core::review::DiffSource;
use ensemblr_core::{RepoPath, WorkspaceId};
use gpui::base::Root;
use gpui::{
    AsyncApp, Entity, Modifiers, PlatformInput, ScrollDelta, ScrollEvent, TouchPhase, WindowHandle,
    point, px,
};

use super::report::{Phase, Stats, Step};
use super::{Frames, count, monotonic_ns, ms_of};
use crate::state::app::AppState;
use crate::state::review::code_doc::{CodeDoc, Content};
use crate::state::review::{Preview, ReviewState};
use crate::ui::chat::view::ChatTabsView;
use crate::ui::main_window::MainWindow;

/// How long one open may take to show its rows.
const PATIENCE: Duration = Duration::from_secs(10);

/// How often an open is looked at while it loads.
const POLL: Duration = Duration::from_millis(1);

/// How long an open waits for a frame once its rows are in, before it asks
/// the window to draw one.
const FRAME_WAIT: Duration = Duration::from_millis(50);

/// How often a scroll jumps a page on top of its flick.
const PAGE_EVERY: Duration = Duration::from_secs(1);

/// Plays `step`, a `DiffOpen` or a `DiffScroll`.
pub(super) async fn play(
    step: &Step,
    app: &Entity<AppState>,
    main: WindowHandle<Root>,
    frames: &mut Frames,
    cx: &mut AsyncApp,
) -> Result<Phase, String> {
    let target = Target::of(app, main, cx)?;
    match step {
        Step::DiffOpen {
            label,
            files,
            count,
            cold,
        } => {
            let files = files
                .iter()
                .map(|file| RepoPath::parse(file).map_err(|error| error.to_string()))
                .collect::<Result<Vec<_>, _>>()?;
            target
                .open_all(label, &files, *count, *cold, frames, cx)
                .await
        }
        Step::DiffScroll {
            label,
            file,
            ms,
            px_per_s,
            split,
        } => {
            let file = RepoPath::parse(file).map_err(|error| error.to_string())?;
            let scroll = Scroll {
                ms: *ms,
                px_per_s: *px_per_s,
                split: *split,
            };
            target.scroll(label, &file, scroll, frames, cx).await
        }
        _ => Err("not a diff step".to_owned()),
    }
}

/// How a scroll goes.
#[derive(Debug, Clone, Copy)]
struct Scroll {
    ms: u64,
    px_per_s: u32,
    split: bool,
}

/// What the steps act on: the Main window's chat tabs and review side, and
/// the visible Workspace's worktree.
struct Target {
    main: WindowHandle<Root>,
    chat: Entity<ChatTabsView>,
    review: Entity<ReviewState>,
    workspace: WorkspaceId,
    worktree: PathBuf,
}

impl Target {
    fn of(
        app: &Entity<AppState>,
        main: WindowHandle<Root>,
        cx: &mut AsyncApp,
    ) -> Result<Self, String> {
        let view = cx
            .update(|cx| {
                main.update(cx, |root, _, _| {
                    root.view().clone().downcast::<MainWindow>().ok()
                })
            })
            .map_err(|error| error.to_string())?
            .ok_or("the Main window isn't Ensemblr's")?;
        let (chat, review) = cx.update(|cx| {
            let view = view.read(cx);
            (view.chat().clone(), view.review().clone())
        });
        let (workspace, worktree) = cx
            .update(|cx| {
                let app = app.read(cx);
                let workspace = app.selected()?;
                let detail = app.model(workspace)?.read(cx).detail()?;
                Some((workspace, detail.path.clone()))
            })
            .ok_or("the visible Workspace has no detail yet")?;
        Ok(Self {
            main,
            chat,
            review,
            workspace,
            worktree,
        })
    }

    /// `count` opens round `files`.
    async fn open_all(
        &self,
        label: &str,
        files: &[RepoPath],
        count_of: u32,
        cold: bool,
        frames: &mut Frames,
        cx: &mut AsyncApp,
    ) -> Result<Phase, String> {
        let from = Instant::now();
        let (mut first_paint, mut rows_max) = (Vec::new(), 0);
        for (index, file) in (0..count_of).zip(files.iter().cycle()) {
            self.close_preview(frames, cx).await?;
            if cold {
                rewrite_last_line(&self.worktree.join(file.as_str()), index)?;
            }
            frames.drain();
            frames.take();
            let at = Instant::now();
            let (ready, rows) = self.open(file, at, cx).await?;
            rows_max = rows_max.max(rows);
            let painted = if let Ok(frame) = frames.first_after(ready, FRAME_WAIT, cx).await {
                frame
            } else {
                // Nothing changed after the rows landed: draw them again.
                self.refresh(cx);
                frames.first_after(ready, PATIENCE, cx).await?
            };
            first_paint.push(ms_of(painted.present.present_end.duration_since(at)));
        }
        self.close_preview(frames, cx).await?;
        Ok(Phase::DiffOpen {
            label: label.to_owned(),
            from_ns: monotonic_ns(from),
            to_ns: monotonic_ns(Instant::now()),
            opens: u64::from(count_of),
            cold,
            rows_max: count(rows_max),
            first_paint_ms: Stats::of(first_paint).ok_or("no diff was opened")?,
        })
    }

    /// Scrolls down `file`'s diff as `scroll` says.
    async fn scroll(
        &self,
        label: &str,
        file: &RepoPath,
        scroll: Scroll,
        frames: &mut Frames,
        cx: &mut AsyncApp,
    ) -> Result<Phase, String> {
        let split = scroll.split;
        cx.update(|cx| {
            self.review.update(cx, |review, cx| {
                review.set_prefs(|prefs| prefs.split = split, cx);
            });
        });
        self.close_preview(frames, cx).await?;
        self.open(file, Instant::now(), cx).await?;
        let doc = cx
            .update(|cx| self.doc(cx))
            .ok_or("the diff isn't on screen")?;
        frames.first_after(Instant::now(), PATIENCE, cx).await?;
        frames.drain();
        frames.take();
        let from = Instant::now();
        let end = from + Duration::from_millis(scroll.ms);
        let (mut last, mut paged) = (from, from);
        while Instant::now() < end {
            frames.first_after(last, Duration::from_secs(1), cx).await?;
            let now = Instant::now();
            let bounds = cx.update(|cx| doc.read(cx).list().viewport_bounds());
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a frame's scroll is a few hundred pixels"
            )]
            let mut step =
                (f64::from(scroll.px_per_s) * now.duration_since(last).as_secs_f64()) as f32;
            last = now;
            if now.duration_since(paged) >= PAGE_EVERY {
                step += f32::from(bounds.size.height);
                paged = now;
            }
            // Down the diff: the content moves up.
            let event = PlatformInput::Scroll(ScrollEvent {
                position: bounds.center(),
                delta: ScrollDelta::Pixels(point(px(0.), px(-step))),
                modifiers: Modifiers::default(),
                touch_phase: TouchPhase::Moved,
                ..Default::default()
            });
            cx.update(|cx| {
                self.main.update(cx, |_, window, cx| {
                    let _handled = window.dispatch_event(event, cx);
                })
            })
            .map_err(|error| error.to_string())?;
        }
        let to = Instant::now();
        frames.drain();
        let seen = frames.take();
        let shown_split = cx.update(|cx| split && doc.read(cx).can_split());
        cx.update(|cx| {
            self.review.update(cx, |review, cx| {
                review.set_prefs(|prefs| prefs.split = false, cx);
            });
        });
        self.close_preview(frames, cx).await?;
        let frame_ms = seen
            .iter()
            .map(|frame| ms_of(frame.draw.draw_duration() + frame.present.present_duration()))
            .collect();
        Ok(Phase::DiffScroll {
            label: label.to_owned(),
            from_ns: monotonic_ns(from),
            to_ns: monotonic_ns(to),
            frames: count(seen.len()),
            frame_ms: Stats::of(frame_ms).ok_or("no frame was drawn while scrolling")?,
            split: shown_split,
        })
    }

    /// Opens `file`'s diff at `at`, as Open Diff does; when its rows were
    /// in, and how many.
    async fn open(
        &self,
        file: &RepoPath,
        at: Instant,
        cx: &mut AsyncApp,
    ) -> Result<(Instant, usize), String> {
        let preview = Preview::Diff {
            worktree: None,
            workspace: self.workspace,
            source: DiffSource::AllChanges,
            path: file.clone(),
        };
        cx.update(|cx| {
            self.review
                .update(cx, |review, cx| review.open(preview, cx));
        });
        loop {
            let rows = cx.update(|cx| {
                let doc = self.doc(cx)?;
                let doc = doc.read(cx);
                (doc.content_is_diff() && doc.path() == Some(file))
                    .then(|| doc.rows().len())
                    .filter(|rows| *rows > 0)
            });
            if let Some(rows) = rows {
                return Ok((Instant::now(), rows));
            }
            if at.elapsed() > PATIENCE {
                let stood = cx.update(|cx| self.stood(file, cx));
                return Err(format!("{file}'s diff never showed its rows: {stood}"));
            }
            cx.background_executor().timer(POLL).await;
        }
    }

    /// Where an open of `file` that never showed its rows stood, and how
    /// busy the machine was: a miss on a starved machine reads as one.
    fn stood(&self, file: &RepoPath, cx: &gpui::App) -> String {
        let at = match self.doc(cx) {
            None => "no code surface in front".to_owned(),
            Some(doc) => {
                let doc = doc.read(cx);
                match doc.content() {
                    _ if doc.path() != Some(file) => format!("the surface shows {}", doc.title()),
                    Content::Loading => "its diff is still loading".to_owned(),
                    Content::Failed(why) => format!("its read failed: {why}"),
                    Content::Diff { .. } | Content::File { .. } => {
                        format!("{} rows", doc.rows().len())
                    }
                }
            }
        };
        let load = std::fs::read_to_string("/proc/loadavg").unwrap_or_default();
        let load = load.split_whitespace().next().unwrap_or("unknown");
        format!("{at}; load average {load}")
    }

    /// The document of the code surface in front, once drawn.
    fn doc(&self, cx: &gpui::App) -> Option<Entity<CodeDoc>> {
        let surface = self.chat.read(cx).surface()?;
        Some(surface.read(cx).doc().clone())
    }

    /// Closes the preview tab in front and waits for the chat's frame, so
    /// the next open makes its surface again.
    async fn close_preview(&self, frames: &mut Frames, cx: &mut AsyncApp) -> Result<(), String> {
        let closed = cx.update(|cx| {
            let tabs = self.chat.read(cx).current().cloned()?;
            let at = tabs.read(cx).previews().shown()?;
            tabs.update(cx, |tabs, cx| tabs.close_preview(at, cx));
            Some(())
        });
        if closed.is_some() {
            frames.first_after(Instant::now(), PATIENCE, cx).await?;
        }
        Ok(())
    }

    /// Asks the window to draw again.
    fn refresh(&self, cx: &mut AsyncApp) {
        let _gone = cx.update(|cx| self.main.update(cx, |_, window, _| window.refresh()));
    }
}

/// Rewrites `file`'s last line as the `index`th cold open's comment.
fn rewrite_last_line(file: &Path, index: u32) -> Result<(), String> {
    let failed = |error: std::io::Error| format!("{}: {error}", file.display());
    let text = std::fs::read_to_string(file).map_err(failed)?;
    let body = text
        .trim_end_matches('\n')
        .rsplit_once('\n')
        .map_or("", |(body, _)| body);
    std::fs::write(file, format!("{body}\n// Cold open {index}.\n")).map_err(failed)
}
