//! The virtualized timeline (phase 8; the plan's §3.3): a GPUI `list`
//! over [`SessionTimeline`]'s rows, bottom aligned, each row drawn as its
//! lines of the shared timeline (ADR 0131, `docs/timeline.md`) in the
//! reading column, ≤ 720 wide and centred; scrolling near the top asks for
//! the next older page; Jump to latest, with the count of new entries,
//! shows while the user is scrolled up. Keys in the `Timeline` context:
//! `PgUp`, `PgDn`, Home, End. The list's root is an accessibility `Log`.
//!
//! The rows' lines are laid out once per change to what they show
//! (`model::chat::timeline::lines`), never once a frame; streamed text
//! alone changes only the live row.
//!
//! The view takes no keyboard of its own (`docs/gpui.md` §Text selection):
//! a click into a message gives that message the keyboard, and the keys
//! here work from there. End is the Jump to latest command's chord; `PgUp`,
//! `PgDn` and Home scroll, as a text view's keys do, and aren't commands.
//!
//! The shared rail (`ensemblr_ui::timeline::rail`) sits in the left gutter
//! with a tick per prompt; Previous and Next Prompt jump between them.

mod column;
pub(crate) mod empty;
mod menu;
mod pictures;
pub(crate) mod row;
mod text;

use std::rc::Rc;
use std::time::Duration;

use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::clock::{self, Clock};
use ensemblr_ui::timeline::rail::{Rail, Step};
use ensemblr_ui::timeline::{Column, Entry};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, Window, div, list, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, IconName};

use self::pictures::Pictures;
use crate::command::chat::{ChatTabCommand, TIMELINE_CONTEXT};
use crate::command::{self, CommandId};
#[cfg(test)]
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::lines::{self, Built, Facts};
use crate::model::chat::timeline::prompts::rail_prompts;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings;

/// How far above the timeline's bottom Jump to latest sits.
const JUMP_INSET: f32 = ensemblr_ui::space::STACK;

/// How tall the fade over Jump to latest is.
const JUMP_FADE: f32 = ensemblr_ui::space::SECTION;

/// How often what shows the time draws again: a Subagent at work, the
/// working row, a rate limit's countdown.
const TICK: Duration = Duration::from_secs(1);

/// What draws a row in a test that needs rows of a known height.
#[cfg(test)]
type RowFn = fn(&Row, &Entity<SessionTimeline>, &mut Window, &mut App) -> AnyElement;

/// One on-screen tab's timeline.
pub(crate) struct TimelineView {
    timeline: Entity<SessionTimeline>,
    column: Column,
    /// The tick per prompt in the left gutter.
    rail: Entity<Rail>,
    /// What its image reads show.
    pictures: Pictures,
    /// The rows' lines, and what they were laid out from: the timeline's
    /// revision, the second when a line reads the clock, and the
    /// pictures' revision.
    built: Rc<Built>,
    built_from: Option<(u64, Option<i64>, u64)>,
    /// The answer copied a moment ago, which shows its check.
    copied: Option<TimelineSeq>,
    uncopy: Option<Task<()>>,
    tick: Option<Task<()>>,
    #[cfg(test)]
    render_row: Option<RowFn>,
    _changed: Subscription,
}

impl TimelineView {
    /// The view of `timeline`.
    pub(crate) fn new(timeline: Entity<SessionTimeline>, cx: &mut Context<'_, Self>) -> Self {
        let changed = cx.observe(&timeline, |_, _, cx| cx.notify());
        let column = column::column(&timeline.downgrade(), &cx.weak_entity());
        let rail = {
            let timeline = timeline.downgrade();
            cx.new(|_| {
                Rail::new(move |row, _, cx| {
                    // The timeline is gone only with its view.
                    let _gone = timeline.update(cx, |timeline, cx| timeline.scroll_to_row(row, cx));
                })
            })
        };
        let pictures = Pictures::new(&timeline, cx);
        Self {
            timeline,
            column,
            rail,
            pictures,
            built: Rc::default(),
            built_from: None,
            copied: None,
            uncopy: None,
            tick: None,
            #[cfg(test)]
            render_row: None,
            _changed: changed,
        }
    }

    /// The view drawing each row with `render_row`, for the tests that
    /// need rows of a known height.
    #[cfg(test)]
    pub(crate) fn drawing_rows_with(mut self, render_row: RowFn) -> Self {
        self.render_row = Some(render_row);
        self
    }

    /// The answer `seq` was copied: its Copy shows the check for `shown`.
    fn copied(&mut self, seq: TimelineSeq, shown: Duration, cx: &mut Context<'_, Self>) {
        self.copied = Some(seq);
        self.uncopy = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(shown).await;
            let _gone = this.update(cx, |this, cx| {
                this.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// Lays the rows' lines out again when what they show changed, and
    /// measures again each row whose lines changed.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let now = i64::try_from(clock::now_ms(cx)).unwrap_or(i64::MAX);
        let timeline = self.timeline.read(cx);
        let from = (
            timeline.revision(),
            self.built.timed.then_some(now / 1_000),
            self.pictures.revision,
        );
        if self.built_from == Some(from) {
            return;
        }
        let state = row::state(timeline, cx);
        let root = row::root(timeline, cx);
        let facts = Facts {
            running: row::running_turn(timeline, state),
            detail: timeline.detail(),
            agent: row::agent(timeline, cx),
            root: root.as_deref(),
            now,
            calls_open: timeline.calls_open(),
            flipped: timeline.toggled(),
            turns_flipped: timeline.toggled_turns(),
            branch: timeline.branch(),
        };
        let built = lines::build(timeline.rows(), &facts);
        let prompts = rail_prompts(timeline.rows());
        let list = timeline.list().clone();
        let built = Built {
            lines: self.pictures.show(built.lines, cx),
            ..built
        };
        for (index, range) in built.rows.iter().enumerate() {
            let old = self.built.lines.get(self.built.of_row(index));
            if old != built.lines.get(range.clone()) {
                list.remeasure_items(index..index + 1);
            }
        }
        self.built_from = Some((from.0, built.timed.then_some(now / 1_000), from.2));
        self.built = Rc::new(built);
        self.rail
            .update(cx, |rail, cx| rail.set_prompts(prompts, cx));
    }

    /// Opens or folds the raw Details of the image read on line `id`.
    fn toggle_read_details(&mut self, id: &ensemblr_ui::timeline::Id, cx: &mut Context<'_, Self>) {
        self.pictures.toggle_details(id);
        cx.notify();
    }

    /// Previous or Next Prompt: scrolls to the prompt before the one at the
    /// top, or the one after.
    pub(crate) fn jump_prompt(&self, step: Step, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.rail.update(cx, |rail, cx| {
            rail.jump(step, window, cx);
        });
    }

    /// Draws again in a second while something on screen shows the time
    /// and the clock runs.
    fn keep_time(&mut self, cx: &mut Context<'_, Self>) {
        let frozen = matches!(cx.try_global::<Clock>(), Some(Clock::Frozen(_)));
        let now = clock::now_ms(cx);
        let timeline = self.timeline.read(cx);
        let working = row::state(timeline, cx).is_some_and(row::at_work);
        let counting = self.built.lines.iter().any(|line| {
            matches!(&line.entry, Entry::Failure(failure) if failure.resets_at.is_some_and(|at| at > now))
        });
        let ticks = !frozen && (self.built.timed || working || counting);
        if !ticks {
            self.tick = None;
        } else if self.tick.is_none() {
            self.tick = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(TICK).await;
                let _gone = this.update(cx, |this, cx| {
                    this.tick = None;
                    cx.notify();
                });
            }));
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<'_, Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.modified() {
            return;
        }
        let timeline = &self.timeline;
        match keystroke.key.as_str() {
            "pageup" => timeline.update(cx, |timeline, cx| timeline.scroll_pages(-1., cx)),
            "pagedown" => timeline.update(cx, |timeline, cx| timeline.scroll_pages(1., cx)),
            "home" => timeline.update(cx, SessionTimeline::scroll_to_top),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// What draws each row.
    fn rows(&self, cx: &App) -> impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static {
        let (timeline, column, built, copied) = (
            self.timeline.clone(),
            self.column.clone(),
            self.built.clone(),
            self.copied,
        );
        // The rail measures where the reader is from each row laid out.
        let probe = self.rail.read(cx).probe();
        #[cfg(test)]
        let render_row = self.render_row;
        move |index, window, cx| {
            #[cfg(test)]
            if let Some(render_row) = render_row {
                let row = timeline.read(cx).rows().get(index).cloned();
                let drawn = row.map_or_else(
                    || gpui::Empty.into_any_element(),
                    |row| render_row(&row, &timeline, window, cx),
                );
                return probe.row(index, drawn).into_any_element();
            }
            #[cfg(not(test))]
            let _ = window;
            probe
                .row(
                    index,
                    row::draw(&column, &built, index, &timeline, copied, cx),
                )
                .into_any_element()
        }
    }
}

impl TimelineView {
    /// Its rail, for scenes that draw it awake.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn rail(&self) -> &Entity<Rail> {
        &self.rail
    }
}

impl Render for TimelineView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.refresh(cx);
        self.keep_time(cx);
        let (state, following, unseen) = {
            let shown = self.timeline.read(cx);
            (shown.list().clone(), shown.following(), shown.unseen())
        };
        let rows = list(state, self.rows(cx)).size_full();
        let probe = self.rail.read(cx).probe();
        div()
            .id("timeline")
            .key_context(TIMELINE_CONTEXT)
            .role(Role::Log)
            .aria_label(strings::chat::timeline::TIMELINE)
            .relative()
            .size_full()
            .min_h_0()
            .on_key_down(cx.listener(Self::key_down))
            // The viewport first, so the rail measures it before the rows.
            .child(probe.viewport())
            .child(rows)
            .child(self.rail.clone())
            .when(!following, |this| this.child(jump(unseen, cx)))
    }
}

/// Jump to latest, bottom centre over the timeline, with how many entries
/// came since the view stopped following.
fn jump(unseen: u32, cx: &App) -> impl IntoElement {
    let command = CommandId::ChatTab(ChatTabCommand::JumpToLatest);
    // Full height, not small: a target that floats over moving text.
    let button = Button::new("jump-to-latest")
        .outline()
        .icon(IconName::ArrowDown)
        .tip(crate::ui::sidebar::nav::tip_with_keys(
            strings::chat::label(ChatTabCommand::JumpToLatest),
            command,
        ))
        .rounded_full()
        .bg(cx.theme().background)
        .when(unseen > 0, |button| button.label(unseen.to_string()))
        .on_click(move |_, window, cx| window.dispatch_action(command::action(command), cx));
    // A band that fades the transcript out behind the button, so it never
    // sits on text. It takes no clicks.
    let background = cx.theme().background;
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        // Text fades out over the band's top; under the button the band is
        // solid, so the button never sits on a line.
        .pt(px(JUMP_FADE))
        .pb(px(JUMP_INSET))
        .flex()
        .justify_center()
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(background.opacity(0.), 0.),
            // Solid from a third down: a line never shows half faded
            // beside the button.
            gpui::linear_color_stop(background, 0.3),
        ))
        .child(button)
}

#[cfg(test)]
mod tests;
