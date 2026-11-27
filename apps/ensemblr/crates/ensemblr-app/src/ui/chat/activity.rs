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
mod format;
mod goal;
mod trigger;

use std::cell::RefCell;
use std::rc::Rc;

use ensemblr_client::{ActivityBrief, BackgroundTaskView, GoalView};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render, RenderOnce,
    ScrollHandle, Styled as _, Subscription, Window, canvas, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use self::editor::GoalEditor;
use crate::state::chat::activity::ActivityPopover;
use crate::state::chat::timeline::SessionTimeline;

/// The strip's height: a dense control and the strip's two edges.
const HEIGHT: f32 = ensemblr_ui::parts::DENSE_CONTROL + 2.;

/// The background popover's width.
const BACKGROUND_WIDTH: f32 = 460.;

/// The goal popover's width.
const GOAL_WIDTH: f32 = 380.;

/// How wide the strip must be for the goal's usage to show beside it.
const WIDE: f32 = 640.;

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
    /// The task the list last scrolled to.
    scrolled: Rc<RefCell<Option<String>>>,
}

/// What one draw of the strip reads.
struct Facts {
    goal: Option<GoalView>,
    running: usize,
    stale: bool,
    popover: Option<ActivityPopover>,
}

impl Facts {
    /// The facts of `timeline` now.
    fn of(timeline: &Entity<SessionTimeline>, cx: &App) -> Self {
        let held = timeline.read(cx);
        let activity = held.activity();
        Self {
            goal: activity.goal.clone(),
            running: activity.background.len(),
            stale: activity.stale,
            popover: held.activity_ui().popover,
        }
    }

    /// Whether the right half shows.
    fn has_background(&self) -> bool {
        self.running > 0 || self.stale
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
        || timeline.activity_ui().popover.is_some()
}

/// The strip of `timeline`, to draw where [`shown`] says it has something.
pub(crate) fn bar(timeline: Entity<SessionTimeline>) -> ActivityBar {
    ActivityBar { timeline }
}

/// `below` with the strip of `timeline` over it, when the strip has
/// something to show: a sub-agent's read-only strip, or the card that
/// takes the composer's place.
pub(crate) fn over(
    timeline: Option<&Entity<SessionTimeline>>,
    below: AnyElement,
    cx: &App,
) -> AnyElement {
    match timeline.filter(|timeline| shown(timeline.read(cx))) {
        Some(timeline) => v_flex()
            .w_full()
            .gap_2()
            .child(bar(timeline.clone()))
            .child(below)
            .into_any_element(),
        None => below,
    }
}

/// The strip's place in a column: it finds or makes the view that keeps
/// the strip's state.
#[derive(IntoElement)]
pub(crate) struct ActivityBar {
    timeline: Entity<SessionTimeline>,
}

impl RenderOnce for ActivityBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let timeline = self.timeline;
        window.use_keyed_state(("activity-strip", timeline.entity_id()), cx, |_, cx| {
            ActivityStrip::new(timeline, cx)
        })
    }
}

/// The strip's view.
pub(crate) struct ActivityStrip {
    handles: Handles,
    /// The goal editor, while its popover is in the form.
    editor: Option<Entity<GoalEditor>>,
    /// Whether it drew wide enough for the goal's usage.
    wide: bool,
    _watch: Subscription,
}

impl ActivityStrip {
    /// The strip of `timeline`.
    fn new(timeline: Entity<SessionTimeline>, cx: &mut Context<'_, Self>) -> Self {
        let watch = cx.observe(&timeline, |_, _, cx| cx.notify());
        Self {
            handles: Handles {
                timeline,
                list_focus: cx.focus_handle(),
                list_scroll: ScrollHandle::new(),
                output_scroll: ScrollHandle::new(),
                last: Rc::default(),
                scrolled: Rc::default(),
            },
            editor: None,
            wide: false,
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

    /// Says when the strip crossed the width that shows the usage.
    fn measured(&mut self, width: f32, cx: &mut Context<'_, Self>) {
        let wide = width >= WIDE;
        if wide != self.wide {
            self.wide = wide;
            cx.notify();
        }
    }

    /// An element that tells the strip how wide it drew.
    fn gauge(cx: &Context<'_, Self>) -> impl IntoElement {
        let strip = cx.entity().downgrade();
        canvas(
            move |bounds: Bounds<Pixels>, _, cx| {
                let wide = f32::from(bounds.size.width) >= WIDE;
                // Read before writing: gpui-fast draws a view that read the
                // strip again after it is updated, changed or not.
                if let Some(strip) = strip.upgrade()
                    && strip.read(cx).wide != wide
                {
                    strip.update(cx, |this, cx| {
                        this.measured(f32::from(bounds.size.width), cx)
                    });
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
        let facts = Facts::of(&self.handles.timeline, cx);
        self.sync_editor(facts.popover, window, cx);
        let theme = cx.theme();
        let goal = facts.has_goal().then(|| {
            div()
                .flex_1()
                .min_w_0()
                .child(trigger::goal_half(
                    &self.handles,
                    &facts,
                    self.editor.clone(),
                    self.wide,
                    cx,
                ))
                .into_any_element()
        });
        let background = facts.has_background().then(|| {
            div()
                .flex_none()
                .when(goal.is_none(), gpui::Styled::ml_auto)
                .child(trigger::background_half(&self.handles, &facts, cx))
                .into_any_element()
        });
        h_flex()
            .id("activity-strip")
            .debug_selector(|| "activity-strip".to_owned())
            .relative()
            .w_full()
            .h(px(HEIGHT))
            .flex_none()
            .items_center()
            .gap_1()
            .px_1()
            .rounded_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .children(goal.into_iter().chain(background))
            .child(Self::gauge(cx))
    }
}
