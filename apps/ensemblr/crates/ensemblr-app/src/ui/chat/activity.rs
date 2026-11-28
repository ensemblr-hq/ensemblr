//! The activity strip (phase 22): one line over the composer, drawn like
//! the queue's, that says what runs besides the turn. At its left, the
//! goal; at its right, the background work. Each opens a popover anchored
//! to it: the goal's holds its status and actions and the editor form,
//! the background's lists the tasks over the selected one's output tail.
//!
//! The strip is a view of its own, one per Session's timeline, made where
//! it is drawn ([`bar`]). It reads the Session's activity and the popover
//! the timeline keeps (`SessionTimeline::activity_ui`) and observes the
//! timeline, so a progress report draws it again inside the composer's
//! cached region. A sub-agent's tab draws the same strip over its
//! read-only strip, and so does an approval card's place.

mod background;
mod detail;
mod editor;
mod fit;
mod format;
mod goal;
mod plan;
mod status;
mod trigger;

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ensemblr_client::{ActivityBrief, BackgroundTaskView, GoalView, LiveStatus};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, RenderOnce,
    ScrollHandle, Styled as _, Subscription, Window, canvas, px,
};
use gpui_component::{h_flex, v_flex};

use crate::strings::chat::activity as words;

use self::editor::GoalEditor;
pub(crate) use self::format::kind_icon;
use crate::model::chat::activity::{Activity, ActivityUi};
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;

/// The strip's height: one dense control. The strip has no box of its own.
const HEIGHT: f32 = ensemblr_ui::parts::DENSE_CONTROL;

/// What a popover leaves of the window above the strip: the title band,
/// the chat tabs under it, and a margin. A popover opens upward from the
/// strip and reaches no higher than this.
const TOP_RESERVE: f32 = ensemblr_ui::title_bar::HEIGHT + ensemblr_ui::tab_strip::STRIP_HEIGHT + 8.;

/// The background popover's width.
const BACKGROUND_WIDTH: f32 = 460.;

/// The status popover's width.
const STATUS_WIDTH: f32 = 340.;

/// The goal popover's width.
const GOAL_WIDTH: f32 = 380.;

/// What a status word's mark and its gap add to the word, in px.
const MARK_ROOM: f32 = 16.;

/// Whether a strip `width` wide has room for the status's countdown.
fn roomy(width: Pixels) -> bool {
    f32::from(width) >= status::COUNTDOWN_ROOM
}

/// What the popovers' content needs from the strip.
#[derive(Clone)]
struct Handles {
    /// The Session's timeline, which holds the activity and its popover.
    timeline: Entity<SessionTimeline>,
    /// The task list's focus, which the background popover takes.
    list_focus: FocusHandle,
    /// The task list's scroll.
    list_scroll: ScrollHandle,
    /// The output tail's scroll.
    output_scroll: ScrollHandle,
    /// The selected task as the list last had it, which stays on show for
    /// the final read of its output after it leaves the list.
    last: Rc<RefCell<Option<BackgroundTaskView>>>,
    /// The task the list last scrolled to, and how many rows tall the list
    /// was then.
    scrolled: Rc<RefCell<Option<(String, u32)>>>,
    /// Where the strip's top edge last drew in the window, in px, which
    /// caps how tall a popover may be; zero before the first draw.
    top: Rc<Cell<f32>>,
}

impl Handles {
    /// How tall a popover may be: the height between the chat tabs' bottom
    /// edge and the strip's top edge, less the gap to the trigger. Before
    /// the strip has drawn, a share of the window's height.
    fn room(&self, window: &Window) -> f32 {
        let top = self.top.get();
        if top > 0. {
            (top - TOP_RESERVE - ensemblr_ui::parts::POPOVER_OFFSET).max(0.)
        } else {
            (f32::from(window.viewport_size().height) - 180.).max(0.)
        }
    }
}

/// What one draw of the strip reads.
struct Facts {
    goal: Option<GoalView>,
    /// Tasks that run.
    running: usize,
    /// Tasks whose stop is on its way.
    stopping: usize,
    /// Tasks that wait paused.
    paused: usize,
    stale: bool,
    /// The Harness's live status, if any.
    status: Option<LiveStatus>,
    /// The clock, in milliseconds since the Unix epoch.
    now: i64,
    popover: Option<ActivityPopover>,
    /// Whether the strip is drawn small, over an approval or a question
    /// that takes the composer's place: each trigger is its glyph and
    /// count, so the user's eye stays on the card.
    compact: bool,
}

impl Facts {
    /// The facts of `timeline` now, for a strip that is `compact` or not.
    fn of(timeline: &Entity<SessionTimeline>, compact: bool, cx: &App) -> Self {
        let held = timeline.read(cx);
        let activity = held.activity();
        let counted = format::tally(&activity.background, &held.activity_ui().stops);
        Self {
            goal: activity.goal.clone(),
            running: counted.running,
            stopping: counted.stopping,
            paused: counted.paused,
            stale: activity.stale,
            status: activity.status.clone(),
            now: i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX),
            popover: held.activity_ui().popover,
            compact,
        }
    }

    /// Every task counted.
    const fn tasks(&self) -> usize {
        self.running + self.stopping + self.paused
    }

    /// Whether the right half shows: tasks, a lost contact, or its popover
    /// open, which stays after the last task ends so its final output and
    /// Copy stay until the user closes it.
    fn has_background(&self) -> bool {
        self.tasks() > 0 || self.stale || self.popover == Some(ActivityPopover::Background)
    }

    /// The background trigger's line as drawn, or none when the right half
    /// doesn't show. The strip's fit calculation reads the same text.
    fn background_text(&self) -> Option<String> {
        if !self.has_background() {
            None
        } else if self.stale {
            Some(words::stale_label(
                self.running,
                self.stopping,
                self.paused,
                self.compact,
            ))
        } else if self.compact && self.tasks() > 0 {
            Some(words::tasks_label(self.tasks()))
        } else {
            Some(words::background_label(
                self.running,
                self.stopping,
                self.paused,
            ))
        }
    }

    /// Whether the status trigger shows: a status, or its popover open,
    /// which stays after the status ends until the user closes it.
    fn has_status(&self) -> bool {
        self.status.is_some() || self.popover == Some(ActivityPopover::Status)
    }

    /// Whether the left half shows: a goal, or its popover open to set one.
    fn has_goal(&self) -> bool {
        self.goal.is_some()
            || matches!(
                self.popover,
                Some(ActivityPopover::Goal | ActivityPopover::GoalEditor)
            )
    }
}

/// Whether `timeline` has anything for the strip: a goal, background work,
/// a lost contact, or a popover open to set a goal.
pub(crate) fn shown(timeline: &SessionTimeline) -> bool {
    let activity = timeline.activity();
    *timeline.activity_brief() != ActivityBrief::EMPTY
        || activity.goal.is_some()
        || !activity.background.is_empty()
        || activity.stale
        || activity.status.is_some()
        || timeline.activity_ui().popover.is_some()
}

/// The strip of `timeline`, to draw where [`shown`] says it has something.
pub(crate) fn bar(timeline: Entity<SessionTimeline>) -> ActivityBar {
    ActivityBar {
        timeline,
        compact: false,
    }
}

/// `below` with the strip of `timeline` over it, when the strip has
/// something to show: a sub-agent's read-only strip (`card` false), or the
/// approval or question that takes the composer's place (`card` true, where
/// the strip is compact and right-aligned, so it doesn't pull the eye from
/// the card).
pub(crate) fn over(
    timeline: Option<&Entity<SessionTimeline>>,
    below: AnyElement,
    card: bool,
    cx: &App,
) -> AnyElement {
    match timeline.filter(|timeline| shown(timeline.read(cx))) {
        Some(timeline) => v_flex()
            .w_full()
            .when(!card, gpui::Styled::gap_2)
            .child(ActivityBar {
                timeline: timeline.clone(),
                compact: card,
            })
            .child(below)
            .into_any_element(),
        None => below,
    }
}

/// What the strip and its popovers draw from: the Session's activity and
/// the popover's own state.
#[derive(Clone, PartialEq)]
struct Seen {
    activity: Activity,
    ui: ActivityUi,
}

impl Seen {
    /// What `timeline` holds now.
    fn of(timeline: &Entity<SessionTimeline>, cx: &App) -> Self {
        let held = timeline.read(cx);
        Self {
            activity: held.activity().clone(),
            ui: held.activity_ui().clone(),
        }
    }

    /// Whether `timeline` holds something other than what this holds. It
    /// compares against the timeline's own values in place and clones
    /// nothing, so a streamed delta that changed none of it costs a compare
    /// and no copy of the task list or the output tail.
    fn differs_from(&self, timeline: &Entity<SessionTimeline>, cx: &App) -> bool {
        let held = timeline.read(cx);
        *held.activity() != self.activity || *held.activity_ui() != self.ui
    }
}

/// The strip's place in a column: it finds or makes the view that keeps
/// the strip's state.
#[derive(IntoElement)]
pub(crate) struct ActivityBar {
    timeline: Entity<SessionTimeline>,
    /// Whether the strip draws small, over a card.
    compact: bool,
}

impl RenderOnce for ActivityBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let timeline = self.timeline;
        let compact = self.compact;
        let name = if compact {
            "activity-strip-compact"
        } else {
            "activity-strip"
        };
        window.use_keyed_state((name, timeline.entity_id()), cx, move |_, cx| {
            ActivityStrip::new(timeline, compact, cx)
        })
    }
}

/// The strip's view.
pub(crate) struct ActivityStrip {
    handles: Handles,
    /// What the strip last drew from, so a timeline notification that
    /// changed none of it draws nothing.
    seen: Seen,
    /// The goal editor, while its popover is in the form.
    editor: Option<Entity<GoalEditor>>,
    /// Whether it draws small: each trigger its glyph and count.
    compact: bool,
    /// Whether it drew wide enough for the goal's usage.
    wide: bool,
    /// How wide it last drew.
    width: Pixels,
    /// Draws it again in a second while a status counts.
    tick: Option<gpui::Task<()>>,
    _watch: Subscription,
}

impl ActivityStrip {
    /// The strip of `timeline`.
    fn new(timeline: Entity<SessionTimeline>, compact: bool, cx: &mut Context<'_, Self>) -> Self {
        let seen = Seen::of(&timeline, cx);
        let watch = cx.observe(&timeline, |this, timeline, cx| {
            if this.seen.differs_from(&timeline, cx) {
                this.seen = Seen::of(&timeline, cx);
                cx.notify();
            }
        });
        Self {
            seen,
            handles: Handles {
                timeline,
                list_focus: cx.focus_handle(),
                list_scroll: ScrollHandle::new(),
                output_scroll: ScrollHandle::new(),
                last: Rc::default(),
                scrolled: Rc::default(),
                top: Rc::default(),
            },
            editor: None,
            compact,
            wide: false,
            width: Pixels::ZERO,
            tick: None,
            _watch: watch,
        }
    }

    /// Makes the editor when the popover turns to it, and drops it when
    /// the popover leaves it, so the next opening starts from the goal as
    /// it then stands.
    fn sync_editor(
        &mut self,
        popover: Option<ActivityPopover>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let editing = popover == Some(ActivityPopover::GoalEditor);
        match (editing, self.editor.is_some()) {
            (true, false) => {
                let timeline = self.handles.timeline.clone();
                self.editor = Some(cx.new(|cx| GoalEditor::new(timeline, window, cx)));
            }
            (false, true) => self.editor = None,
            _ => {}
        }
    }

    /// Whether the goal's usage fits in a strip `width` px wide after the
    /// whole objective, the status and the background trigger.
    fn usage_fits(&self, width: f32, cx: &App) -> bool {
        let activity = &self.seen.activity;
        let Some(goal) = activity.goal.as_ref() else {
            return false;
        };
        let Some(usage) = format::goal_usage(goal) else {
            return false;
        };
        let facts = Facts::of(&self.handles.timeline, self.compact, cx);
        let background = facts
            .background_text()
            .map(|line| fit::text_width(&line, cx));
        fit::usage_fits(fit::Widths {
            strip: width,
            objective: fit::text_width(&goal::one_line(&goal.objective), cx),
            status: fit::text_width(&format!("· {}", words::goal_status(&goal.status)), cx)
                + MARK_ROOM,
            usage: fit::text_width(&format!("· {usage}"), cx),
            background,
        })
    }

    /// Draws the strip again in a second while a live `status` shows its
    /// countdown or silence, and lets go of the timer when none does.
    fn keep_time(&mut self, status: bool, cx: &mut Context<'_, Self>) {
        let frozen = matches!(
            cx.try_global::<ensemblr_ui::clock::Clock>(),
            Some(ensemblr_ui::clock::Clock::Frozen(_))
        );
        if !status || frozen {
            self.tick = None;
        } else if self.tick.is_none() {
            self.tick = Some(cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(1))
                    .await;
                let _gone = this.update(cx, |this, cx| {
                    this.tick = None;
                    cx.notify();
                });
            }));
        }
    }

    /// Says when the strip crossed the width that shows the usage, and
    /// where its top edge drew, which caps its popovers' height.
    fn measured(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<'_, Self>) {
        let wide = self.usage_fits(f32::from(bounds.size.width), cx);
        let crossed = roomy(self.width) != roomy(bounds.size.width);
        self.width = bounds.size.width;
        let top = f32::from(bounds.origin.y);
        let moved = (self.handles.top.get() - top).abs() > 0.5;
        self.handles.top.set(top);
        if wide != self.wide || crossed || (moved && self.seen.ui.popover.is_some()) {
            self.wide = wide;
            cx.notify();
        }
    }

    /// An element that tells the strip how wide it drew.
    fn gauge(cx: &Context<'_, Self>) -> impl IntoElement {
        let strip = cx.entity().downgrade();
        canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                // Read before writing: gpui-fast draws a view that read the
                // strip again after it is updated, changed or not.
                if let Some(strip) = strip.upgrade() {
                    let held = strip.read(cx);
                    let wide = held.usage_fits(f32::from(bounds.size.width), cx);
                    let moved = (held.handles.top.get() - f32::from(bounds.origin.y)).abs() > 0.5;
                    if held.wide != wide || moved || roomy(held.width) != roomy(bounds.size.width) {
                        strip.update(cx, |this, cx| this.measured(bounds, cx));
                    }
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

impl Render for ActivityStrip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let facts = Facts::of(&self.handles.timeline, self.compact, cx);
        self.sync_editor(facts.popover, window, cx);
        let status = facts.has_status().then(|| {
            let room = roomy(self.width) || f32::from(self.width) < 1.;
            status::status_half(&self.handles, &facts, room, cx).into_any_element()
        });
        self.keep_time(facts.status.is_some(), cx);
        let goal = facts.has_goal().then(|| {
            trigger::goal_half(&self.handles, &facts, self.editor.clone(), self.wide, cx)
                .into_any_element()
        });
        let background = facts
            .has_background()
            .then(|| trigger::background_half(&self.handles, &facts, cx).into_any_element());
        h_flex()
            .id("activity-strip")
            .debug_selector(|| "activity-strip".to_owned())
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .flex_none()
            .items_center()
            .gap_1()
            .when(self.compact, gpui::Styled::justify_end)
            .children(status.into_iter().chain(goal).chain(background))
            .child(Self::gauge(cx))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use ensemblr_client::{SessionActivity, SessionChange};
    use gpui::{Entity, TestAppContext};

    use super::*;
    use crate::state::chat::timeline::TimelineFeed;
    use crate::state::chat::timeline::tests::{feed, timeline};
    use crate::state::fake_daemon::activity::tasks;

    /// Delivers `activity` to `timeline` as the Session's live activity.
    fn deliver(
        timeline: &Entity<SessionTimeline>,
        activity: SessionActivity,
        cx: &mut TestAppContext,
    ) {
        feed(
            timeline,
            TimelineFeed::Changes(vec![SessionChange::Activity(activity)]),
            cx,
        );
    }

    fn facts(tasks: usize, stale: bool, popover: Option<ActivityPopover>) -> Facts {
        Facts {
            goal: None,
            running: tasks,
            stopping: 0,
            paused: 0,
            stale,
            status: None,
            now: 0,
            popover,
            compact: false,
        }
    }

    #[test]
    fn the_fit_counts_the_trigger_an_open_popover_keeps_after_the_last_task() {
        let open = facts(0, false, Some(ActivityPopover::Background));
        assert_eq!(
            open.background_text().as_deref(),
            Some(words::NONE_RUNNING.get())
        );
        assert_eq!(facts(0, false, None).background_text(), None);
    }

    #[test]
    fn a_lost_contact_trigger_keeps_what_was_counted() {
        let lost = facts(2, true, None);
        assert_eq!(
            lost.background_text().as_deref(),
            Some("Last seen 2 running")
        );
        assert_eq!(
            facts(0, true, None).background_text().as_deref(),
            Some(words::STATUS_UNKNOWN.get())
        );
    }

    #[gpui::test]
    fn the_background_trigger_stays_for_an_open_popover_after_the_last_task_ends(
        cx: &mut TestAppContext,
    ) {
        let timeline = timeline(cx);
        deliver(&timeline, tasks(1), cx);
        timeline.update(cx, |timeline, cx| {
            timeline.set_activity_popover(Some(ActivityPopover::Background), cx);
        });
        let facts = cx.read(|cx| Facts::of(&timeline, false, cx));
        assert!(facts.has_background());
        assert_eq!(facts.running, 1);

        deliver(
            &timeline,
            SessionActivity {
                capabilities: tasks(1).capabilities,
                ..SessionActivity::default()
            },
            cx,
        );
        let facts = cx.read(|cx| Facts::of(&timeline, false, cx));
        assert_eq!(facts.tasks(), 0);
        assert!(
            facts.has_background(),
            "the open popover keeps its trigger, so the final output and Copy stay"
        );
        assert!(cx.read(|cx| shown(timeline.read(cx))));

        timeline.update(cx, |timeline, cx| timeline.set_activity_popover(None, cx));
        let facts = cx.read(|cx| Facts::of(&timeline, false, cx));
        assert!(!facts.has_background(), "closed, the strip lets go of it");
        assert!(!cx.read(|cx| shown(timeline.read(cx))));
    }

    #[gpui::test]
    fn the_strip_draws_again_only_when_what_it_draws_from_changed(cx: &mut TestAppContext) {
        let timeline = timeline(cx);
        deliver(&timeline, tasks(2), cx);
        let strip = cx.new(|cx| ActivityStrip::new(timeline.clone(), false, cx));
        let drawn = Rc::new(Cell::new(0_usize));
        let counter = drawn.clone();
        let _watching =
            cx.update(|cx| cx.observe(&strip, move |_, _| counter.set(counter.get() + 1)));

        timeline.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(drawn.get(), 0, "a streamed delta changes nothing it draws");

        deliver(&timeline, tasks(3), cx);
        cx.run_until_parked();
        assert_eq!(drawn.get(), 1, "a task more is a change");

        timeline.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(drawn.get(), 1);

        timeline.update(cx, |timeline, cx| {
            timeline.set_activity_popover(Some(ActivityPopover::Goal), cx);
        });
        cx.run_until_parked();
        assert_eq!(drawn.get(), 2, "its popover opening is a change");
    }
}
