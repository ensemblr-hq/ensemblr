//! The compute queue's panel, in the sidebar above its footer (DL §3.5;
//! 0.2 guide 09): absent while the queue is empty; a header with the count,
//! then a virtualized row per job, its label and Workspace, `Queued #n` or
//! `m:ss`, and Start now, Cancel and Open log. A running job's
//! clock ticks once a second while the panel is drawn and the clock runs.
//! Resting on a row opens the job's card beside it (`card`): the command
//! whole, who queued it, its timing and place, how earlier runs went, what
//! it uses. The row's actions keep their own tips, which stand alone where
//! the pointer is on one (`docs/gpui.md` §Tooltips).

mod card;

use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Context, Entity, FontWeight, Pixels, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, ScrollStrategy, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, UniformListScrollHandle, Window, canvas, div, px, uniform_list,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use ensemblr_core::activity::Mark;
use gpui_component::IconName;

use super::icon_button;
use crate::model::agent::job_card::{Card, Fetch, Target};
use crate::model::agent::modes::{QueueRow, Waiting, rows};
use crate::state::agent::job_card::JobCard;
use crate::state::agent::modes::{self as state, Queue, Reveal};
use crate::state::app::AppState;
use crate::strings::agent::modes as words;
use crate::ui::chat::timeline::row::tabular;
use crate::ui::status_mark::{self, status_mark};

/// A row's height: two lines (DL §2.8, the workspace rows').
const ROW: f32 = ensemblr_ui::space::rows::TWO_LINE;

/// The rows shown before the list scrolls.
const SHOWN: usize = 4;

/// The space under each row, so the hover fill of one never touches the
/// next, in px. A `uniform_list` item has one height: the row plus this.
const ROW_GAP: f32 = ensemblr_ui::space::TIGHT;

/// One list item's height: a row and the gap under it.
const ITEM: f32 = ROW + ROW_GAP;

/// The header's height, a nav row's.
const HEADER: f32 = 28.;

/// How far the first row is under the panel's top edge: the solid edge, the
/// padding and the header. The card's bridge over them keeps it open.
const HEAD: f32 = 1. + 4. + HEADER;

/// An action's slot, so every row's actions and figures share one edge.
const SLOT: f32 = 22.;

/// How wide the fade is that the actions' backing starts with, so the
/// text it covers trails off rather than being cut, as a Workspace row's.
const ACTION_FADE: f32 = 16.;

/// How often a running job's clock moves.
const TICK: Duration = Duration::from_secs(1);

/// The compute queue's panel, in the sidebar above its footer: absent
/// while the queue is empty; a row per job with its label, Workspace,
/// `Queued #n` or `m:ss`, Start now, Cancel and Open log.
pub(crate) struct QueuePanel {
    app: Entity<AppState>,
    queue: Entity<Queue>,
    card: Entity<JobCard>,
    rows: Rc<[QueueRow]>,
    scroll: UniformListScrollHandle,
    tick: Option<Task<()>>,
    _subscriptions: [Subscription; 4],
}

impl QueuePanel {
    /// Builds the panel for `app` in `cx`, following the job cards and
    /// refreshing rows as the queue or Workspace names change.
    pub(crate) fn new(app: Entity<AppState>, cx: &mut Context<'_, Self>) -> Self {
        let queue = Queue::of(&app, cx);
        let card = JobCard::follow(&app, cx);
        let subscriptions = [
            cx.observe(&card, |_, _, cx| cx.notify()),
            cx.observe(&queue, |panel, _, cx| panel.refresh(cx)),
            cx.observe(&app, |panel, _, cx| panel.refresh(cx)),
            cx.subscribe(&queue, |panel, _, _: &Reveal, cx| {
                panel.scroll.scroll_to_item(0, ScrollStrategy::Top);
                cx.notify();
            }),
        ];
        let mut panel = Self {
            app,
            queue,
            card,
            rows: Rc::from(Vec::new()),
            scroll: UniformListScrollHandle::new(),
            tick: None,
            _subscriptions: subscriptions,
        };
        panel.refresh(cx);
        panel
    }

    /// Works the rows out again; draws again only when they changed.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let jobs = self.queue.read(cx).jobs();
        if jobs.is_empty() && self.rows.is_empty() {
            return;
        }
        let app = self.app.read(cx);
        // Each Machine numbers its own queue: its name tells two #1s apart.
        let rows: Vec<QueueRow> = rows(jobs, app.store())
            .into_iter()
            .map(|row| match app.environment_mark(row.workspace) {
                Some(machine) => QueueRow {
                    place: words::on_machine(&row.place, &machine),
                    ..row
                },
                None => row,
            })
            .collect();
        if *rows != *self.rows {
            self.rows = rows.into();
            let jobs: Vec<_> = self.rows.iter().map(|row| row.id).collect();
            self.card
                .update(cx, |card, cx| card.retain(|job| jobs.contains(&job), cx));
            cx.notify();
        }
    }

    /// Closes the open card when its row has scrolled out of the list, since
    /// a row that isn't drawn can't tell that the pointer left it. Reads the
    /// card first and writes only to close it: a write on every frame would
    /// draw every reader again on the next.
    fn close_scrolled_away(&self, cx: &mut Context<'_, Self>) {
        let Some(open) = self.card.read(cx).open() else {
            return;
        };
        let top = -self.scroll.0.borrow().base_handle.offset().y;
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a scroll offset in px turned into the index of the first row in view"
        )]
        let first = (top.max(Pixels::ZERO) / px(ITEM)).floor() as usize;
        let shown: Vec<_> = self
            .rows
            .iter()
            .skip(first)
            .take(SHOWN + 1)
            .map(|row| row.id)
            .collect();
        if !shown.contains(&open.job) {
            self.card
                .update(cx, |card, cx| card.retain(|job| shown.contains(&job), cx));
        }
    }
}

impl Render for QueuePanel {
    /// The panel: nothing while the queue is empty; else a header with the
    /// count over the virtualized rows, under a solid top edge so a row the
    /// sidebar's list cuts reads as scrolled under, not as half a row. A
    /// running job's clock ticks once a second until nothing runs.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if self.rows.is_empty() {
            self.tick = None;
            return div().into_any_element();
        }
        self.close_scrolled_away(cx);
        let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
        let frozen = matches!(
            cx.try_global::<ensemblr_ui::clock::Clock>(),
            Some(ensemblr_ui::clock::Clock::Frozen(_))
        );
        let running = self
            .rows
            .iter()
            .any(|row| matches!(row.waiting, Waiting::Running(_)));
        self.tick = (running && !frozen).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(TICK).await;
                let _gone = this.update(cx, |_, cx| cx.notify());
            })
        });
        let count = self.rows.len();
        let (rows, app) = (Rc::clone(&self.rows), self.app.clone());
        let top = Rc::new(Cell::new(None));
        let hover = Hover {
            panel_top: Rc::clone(&top),
            handle: self.card.clone(),
            open: self.card.read(cx).open(),
            fetch: self.card.read(cx).fetch().clone(),
        };
        let theme = cx.theme();
        v_flex()
            .id("compute-queue")
            .debug_selector(|| "compute-queue".to_owned())
            .relative()
            .flex_none()
            .border_t_1()
            .border_color(theme.sidebar_border)
            .pt_1()
            .px_2()
            .child(
                canvas(move |bounds, _, _| top.set(Some(bounds.top())), |_, (), _, _| {})
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
            )
            .child(header(count, cx))
            .child(
                div()
                    .relative()
                    .child(
                        uniform_list("compute-queue-rows", count, move |range, _, cx| {
                            let first = range.start;
                            rows.get(range)
                                .unwrap_or_default()
                                .iter()
                                .enumerate()
                                .map(|(offset, row)| {
                                    div().w_full().h(px(ITEM)).pb(px(ROW_GAP)).child(job_row(
                                        row,
                                        first + offset,
                                        now,
                                        &app,
                                        &hover,
                                        cx,
                                    ))
                                })
                                .collect()
                        })
                        .track_scroll(&self.scroll)
                        .h(px(
                            ITEM * f32::from(u8::try_from(count.min(SHOWN)).unwrap_or(1))
                        )),
                    )
                    .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll)),
            )
            .into_any_element()
    }
}

/// The panel's header: its name and the count of jobs in a badge.
fn header(count: usize, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    h_flex()
        .h(px(HEADER))
        .px_2()
        .gap_2()
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.muted_foreground)
        .child(div().flex_1().min_w_0().truncate().child(words::QUEUE))
        .child(
            tabular(div())
                .id("compute-queue-count")
                .flex_none()
                .h(px(20.))
                .min_w(px(20.))
                .px_2()
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(theme.foreground.opacity(0.06))
                .text_color(theme.sidebar_foreground)
                .aria_label(words::jobs(count))
                .child(count.to_string()),
        )
}

/// What a row needs to open its card and show it.
struct Hover {
    /// The window y of the panel's top edge, written by a canvas in the
    /// frame; `None` before the first one.
    panel_top: Rc<Cell<Option<Pixels>>>,
    /// The card's state, told where the pointer is.
    handle: Entity<JobCard>,
    /// The card that is open.
    open: Option<Target>,
    /// What the daemon said of the open card's job.
    fetch: Fetch,
}

/// One job, the `index`th of the queue: its mark (Working, or the idle
/// ring while it waits) and label over its Workspace and where it stands,
/// on one right edge; its actions in two fixed slots: Start now while it
/// waits or Open log while it runs, then Cancel.
///
/// Resting on the row opens its card (`card`) when `hover` says this row's is
/// the open one; the pointer's moves on the row and on its actions tell the
/// card's state, which decides. Each action has a tip of its own, and the
/// card gives way to it where the pointer rests on one. The `index` names
/// the row and its Cancel slot for the snapshot scenes.
fn job_row(
    row: &QueueRow,
    index: usize,
    now: i64,
    app: &Entity<AppState>,
    hover: &Hover,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let key = row.id.uuid().as_u64_pair().1;
    let (state, ink, mark) = match row.waiting {
        Waiting::Queued(position) => (words::queued(position), theme.muted_foreground, Mark::Idle),
        Waiting::Running(since) => (
            words::running((now - since) / 1000),
            theme.sidebar_foreground,
            Mark::Working,
        ),
    };
    let group = SharedString::from(format!("compute-job-{key}"));
    let state_group = group.clone();
    let fill = ensemblr_ui::nav_row::hover_bg(cx);
    let target = Target {
        job: row.id,
        workspace: row.workspace,
    };
    let actions = actions(row, index, key, fill, app, hover);
    let opened = (hover.open == Some(target)).then(|| Card::of(row, &hover.fetch, now));
    let held = opened.is_some();
    let panel_top = Rc::clone(&hover.panel_top);
    let handle = hover.handle.clone();
    let tell = hover.handle.clone();
    h_flex()
        .id(("compute-job", key))
        .probe(format!("compute-job-{index}"))
        .group(group.clone())
        .relative()
        .w_full()
        .h(px(ROW))
        .px_2()
        .gap_2()
        .rounded_md()
        .when(held, |row| row.bg(fill))
        .hover(move |row| row.bg(fill))
        .on_hover(move |on, _, cx| {
            tell.update(cx, |card, cx| card.row_hover(target, *on, cx));
        })
        .when_some(opened, |row, card| {
            row.child(card::anchor(
                card,
                handle.clone(),
                Rc::clone(&panel_top),
                px(HEAD),
            ))
        })
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    h_flex().gap_2().child(status_mark(mark, cx)).child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.sidebar_foreground)
                            .child(row.label.clone()),
                    ),
                )
                .child(
                    h_flex()
                        .pl(px(status_mark::SIZE + 7.5))
                        .gap_2()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(div().flex_1().min_w_0().truncate().child(row.place.clone()))
                        .child(
                            tabular(div())
                                .flex_none()
                                .text_color(ink)
                                .when(held, |state| state.opacity(0.))
                                .group_hover(state_group, |state| state.opacity(0.))
                                .child(state),
                        ),
                ),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .flex()
                .items_center()
                .child(
                    crate::ui::reveal::Reveal::new(("compute-job-actions", key), group, actions)
                        .held(held),
                ),
        )
}

/// A job's actions in two fixed slots: Start now while it waits or Open
/// log while it runs, then Cancel. The Workspace and the state get the
/// row's width; the actions show on hover or under the keyboard, laid
/// over the row's end on the row's hover `fill`, which fades in over the
/// lines' ends as a Workspace row's pin and menu do. Opaque, so a
/// translucent sidebar can't show through. The Cancel slot of the
/// `index`th row is probed for the snapshot scenes.
///
/// A queued job has no Open log, since its log file is made when it
/// starts. The backing's inner end is rounded as the row's own corners
/// are, because a rounded row clips none of its children.
fn actions(
    row: &QueueRow,
    index: usize,
    key: u64,
    fill: gpui::Hsla,
    app: &Entity<AppState>,
    hover: &Hover,
) -> gpui::Div {
    let queued = matches!(row.waiting, Waiting::Queued(_));
    let (job, workspace, log) = (row.id, row.workspace, row.log.clone());
    let handle = hover.handle.clone();
    let slot = || {
        div()
            .flex_none()
            .size(px(SLOT))
            .flex()
            .items_center()
            .justify_center()
    };
    let start = queued.then(|| {
        let app = app.clone();
        icon_button(("job-start", key), IconName::Play, words::START_NOW.get()).on_click(
            move |_, window, cx| {
                state::start_job_now(&app, workspace, job, window.window_handle(), cx);
            },
        )
    });
    let cancel = {
        let app = app.clone();
        icon_button(("job-cancel", key), IconName::Close, words::CANCEL.get()).on_click(
            move |_, window, cx| {
                state::cancel_job(&app, workspace, job, window.window_handle(), cx);
            },
        )
    };
    let open = (!queued).then(|| {
        let app = app.clone();
        icon_button(("job-log", key), IconName::FileText, words::OPEN_LOG.get()).on_click(
            move |_, window, cx| {
                super::open_file(&app, workspace, &log, window.window_handle(), cx);
            },
        )
    });
    h_flex()
        .flex_none()
        .h(px(ROW))
        .child(div().w(px(ACTION_FADE)).h_full().bg(gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(fill.opacity(0.), 0.),
            gpui::linear_color_stop(fill, 1.),
        )))
        .child(
            h_flex()
                .id(("job-actions", key))
                .h_full()
                .pr_2()
                .rounded_r_md()
                .bg(fill)
                .on_hover(move |on, _, cx| {
                    handle.update(cx, |card, cx| card.action_hover(job, *on, cx));
                })
                .child(slot().children(start).children(open))
                .child(
                    slot()
                        .probe(format!("compute-job-{index}-cancel"))
                        .child(cancel),
                ),
        )
}
