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
//! The shared rail (`ensemblr_ui::timeline::rail`) sits against the
//! timeline's left edge, wherever it clears the reading column, with a tick
//! per prompt of the Session, the window's or not; Previous and Next
//! Prompt jump between them, opening the window at one it doesn't hold.

mod chip_menu;
mod column;
pub(crate) mod empty;
mod file_menu;
mod ignored;
mod menu;
mod open_tab;
mod pictures;
mod recover;
mod resets;
pub(crate) mod row;
mod text;

use std::rc::Rc;
use std::time::Duration;

use ensemblr_core::timeline::TimelineSeq;
use ensemblr_ui::clock;
use ensemblr_ui::timeline::rail::{Place, Rail, Step};
use ensemblr_ui::timeline::{Column, Entry};
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    Subscription, Task, WeakEntity, Window, canvas, div, list, px,
};
use gpui_component::button::Button;
use gpui_component::{ActiveTheme as _, IconName};

use self::ignored::Ignored;
use self::pictures::Pictures;
use crate::command::chat::{ChatTabCommand, TIMELINE_CONTEXT};
use crate::command::{self, CommandId};
#[cfg(test)]
use crate::model::chat::timeline::Row;
use crate::model::chat::timeline::lines::{self, Built, Facts};
use crate::model::chat::timeline::prompts::rail_prompts;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings;
use crate::ui::chat::view::ChatTabsView as ChatTabs;
use crate::ui::sidebar::menu::OpenMenu;

/// How far above the timeline's bottom Jump to latest sits.
const JUMP_INSET: f32 = ensemblr_ui::space::STACK;

/// What draws a row in a test that needs rows of a known height.
#[cfg(test)]
type RowFn = fn(&Row, &Entity<SessionTimeline>, &mut Window, &mut App) -> AnyElement;

/// Revisions of the timeline, clock, pictures, ignored files, the look (the code look's revision and the language's epoch) and linked Session summaries.
type BuildRevisions = (u64, Option<i64>, u64, u64, (u64, u64), Option<u64>);

/// One on-screen tab's timeline.
pub(crate) struct TimelineView {
    timeline: Entity<SessionTimeline>,
    column: Column,
    /// The chat tabs showing this view, which its rows' recoveries reach
    /// directly: an action dispatched from the focus never gets there while
    /// the keyboard is outside them.
    chat: Option<WeakEntity<ChatTabs>>,
    /// The tick per prompt in the left gutter.
    rail: Entity<Rail>,
    /// What its image reads show.
    pictures: Pictures,
    /// The edited files git leaves out, which no diff summary lists.
    ignored: Ignored,
    /// The rows' lines, and what they were laid out from: the timeline's
    /// revision, the second when a line reads the clock, and the
    /// pictures' and the ignored files' revisions, and the code look's and
    /// the language's: a font, density or language change moves every
    /// line's height. Lines with tab
    /// destinations also depend on the store's Session summaries.
    built: Rc<Built>,
    built_from: Option<BuildRevisions>,
    /// The issue page a clicked chip is reading, which that chip marks.
    loading_link: Option<String>,
    /// The open menu of a file chip (`chip_menu`).
    chip_menu: Option<OpenMenu>,
    /// The answer copied a moment ago, which shows its check.
    copied: Option<TimelineSeq>,
    uncopy: Option<Task<()>>,
    tick: Option<Task<()>>,
    #[cfg(test)]
    render_row: Option<RowFn>,
    _changed: Subscription,
    _summaries: Option<Subscription>,
}

impl TimelineView {
    /// The view of `timeline`, which `cx` makes. The timeline outlives the
    /// view's prompt rail, so a jump on the rail always finds it.
    pub(crate) fn new(timeline: Entity<SessionTimeline>, cx: &mut Context<'_, Self>) -> Self {
        let changed = cx.observe(&timeline, |_, _, cx| cx.notify());
        let summaries = row::app(cx).map(|app| {
            cx.observe(&app, |this, app, cx| {
                let app = app.read(cx);
                let loading = app.pending_link().map(str::to_owned);
                let stale = this.built_from.is_some_and(|from| {
                    from.5 != this.built.control_tabs_revision(Some(app.store()))
                });
                if stale || this.loading_link != loading {
                    this.loading_link = loading;
                    cx.notify();
                }
            })
        });
        let column = column::column(&timeline.downgrade(), &cx.weak_entity());
        let rail = {
            let timeline = timeline.downgrade();
            cx.new(|_| {
                Rail::new(move |place, _, cx| {
                    let _gone = timeline.update(cx, |timeline, cx| match place {
                        Place::Row(row) => timeline.scroll_to_row(row, cx),
                        Place::Above(seq) | Place::Below(seq) => {
                            timeline.open_at(TimelineSeq(seq), cx);
                        }
                    });
                })
            })
        };
        let pictures = Pictures::new(&timeline, cx);
        Self {
            timeline,
            column,
            chat: None,
            rail,
            pictures,
            ignored: Ignored::default(),
            built: Rc::default(),
            built_from: None,
            loading_link: None,
            chip_menu: None,
            copied: None,
            uncopy: None,
            tick: None,
            #[cfg(test)]
            render_row: None,
            _changed: changed,
            _summaries: summaries,
        }
    }

    /// The view shown by `chat`, the chat tabs its rows' recoveries act on.
    pub(crate) fn in_chat(mut self, chat: WeakEntity<ChatTabs>) -> Self {
        self.chat = Some(chat);
        self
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
    /// `cx` reads the timeline and the app.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        self.ask_ignored(cx);
        let now = i64::try_from(clock::now_ms(cx)).unwrap_or(i64::MAX);
        let timeline = self.timeline.read(cx);
        let app = row::app(cx);
        let store = app.as_ref().map(|app| app.read(cx).store());
        let from = (
            timeline.revision(),
            self.built.timed.then_some(now / 1_000),
            self.pictures.revision,
            self.ignored.revision,
            (
                ensemblr_ui::theme::code_look().revision,
                ensemblr_ui::language::epoch(cx),
            ),
            self.built.control_tabs_revision(store),
        );
        if self.built_from == Some(from) {
            return;
        }
        let state = row::state(timeline, cx);
        let root = row::child_root(timeline, cx).or_else(|| row::root(timeline, cx));
        let facts = Facts {
            store,
            running: row::running_turn(timeline, state),
            detail: timeline.detail(),
            agent: row::agent(timeline, cx),
            root: root.as_deref(),
            now,
            calls_open: timeline.calls_open(),
            flipped: timeline.toggled(),
            turns_flipped: timeline.toggled_turns(),
            shown_changes: timeline.shown_changes(),
            branch: timeline.branch(),
            ignored: self.ignored.files(),
            moves: &timeline.activity_ui().moves,
            resets: resets::facts(timeline, cx),
        };
        let mut built = lines::build(timeline.rows(), &facts);
        let tab_revision = built.control_tabs_revision(store);
        let prompts = rail_prompts(timeline.rows(), timeline.prompts());
        let list = timeline.list().clone();
        built.lines = self.pictures.show(built.lines, cx);
        let relook = self.built_from.is_some_and(|before| before.4 != from.4);
        for (index, range) in built.rows.iter().enumerate() {
            let old = self.built.lines.get(self.built.of_row(index));
            if relook || old != built.lines.get(range.clone()) {
                list.remeasure_items(index..index + 1);
            }
        }
        self.built_from = Some((
            from.0,
            built.timed.then_some(now / 1_000),
            from.2,
            from.3,
            from.4,
            tab_revision,
        ));
        self.built = Rc::new(built);
        self.rail
            .update(cx, |rail, cx| rail.set_prompts(prompts, cx));
    }

    /// Asks which files the calls edit git leaves out, once the timeline
    /// changed and its worktree is known. A Session in a Child worktree has its
    /// files there, outside the Workspace's worktree. `cx` reads the timeline
    /// and runs the question.
    fn ask_ignored(&mut self, cx: &mut Context<'_, Self>) {
        let timeline = self.timeline.read(cx);
        let revision = timeline.revision();
        if self.ignored.seen == Some(revision) {
            return;
        }
        let (root, child) = (row::root(timeline, cx), row::child(timeline, cx));
        let whole = root.is_some();
        let Some(workspace) = row::workspace(timeline, cx).filter(|_| whole || child.is_some())
        else {
            return;
        };
        let edited = lines::edited(timeline.rows());
        self.ignored.seen = whole.then_some(revision);
        self.ignored
            .ask(edited, workspace, (root.as_deref(), child.as_ref()), cx);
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

    /// Draws again in a second while something on screen shows the time:
    /// a line that says it, a turn under way, or a rate limit that hasn't
    /// reset. `cx` is the timeline's context.
    fn keep_time(&mut self, cx: &mut Context<'_, Self>) {
        let now = clock::now_ms(cx);
        let timeline = self.timeline.read(cx);
        let working = row::state(timeline, cx).is_some_and(|state| state.in_turn());
        let counting = self.built.lines.iter().any(|line| {
            matches!(&line.entry, Entry::Failure(failure) if failure.resets_at.is_some_and(|at| at > now))
        });
        let timed = self.built.timed || working || counting;
        clock::every_second(self, |view| &mut view.tick, timed, cx);
    }

    /// Scrolls the transcript on Page Up, Page Down and Home, the unmodified
    /// keys of `event`, in `cx`, and closes a chip's menu open over it. The
    /// window is unused.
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
        self.close_chip_menu(cx);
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
    /// The transcript in `cx`: its lines, the prompt rail, Jump to latest
    /// when the view has left the bottom, and a file chip's open menu. The
    /// probe's viewport comes before the rows, so the rail measures it first.
    /// The window is unused. Returns the timeline's element.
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
            .debug_selector(|| "chat-timeline-viewport".to_owned())
            .key_context(TIMELINE_CONTEXT)
            .role(Role::Log)
            .aria_label(strings::chat::timeline::TIMELINE)
            .relative()
            .size_full()
            .min_h_0()
            .on_key_down(cx.listener(Self::key_down))
            .child(probe.viewport())
            .child(rows)
            .child(fill(&self.timeline))
            .child(ensemblr_ui::timeline::rail::watch(&self.rail))
            .child(self.rail.clone())
            .when(!following, |this| this.child(jump(unseen, cx)))
            .children(self.chip_menu_layer())
    }
}

/// Nothing to see: once the rows before it are laid out, has `timeline` ask
/// for an older page if they leave the view short. Returns the element.
fn fill(timeline: &Entity<SessionTimeline>) -> impl IntoElement + use<> {
    let timeline = timeline.clone();
    canvas(
        move |_, _, cx| {
            if timeline.read(cx).notes_short_view() {
                cx.defer(move |cx| timeline.update(cx, SessionTimeline::fill_view));
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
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
    // It floats over the transcript on its own solid face, as Concierge's
    // does: no band fades the text out behind it. The row takes no clicks.
    div()
        .absolute()
        .bottom(px(JUMP_INSET))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(button)
}

#[cfg(test)]
mod tests;
