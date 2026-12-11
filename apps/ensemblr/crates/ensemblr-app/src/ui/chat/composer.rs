//! The composer (phase 8, Builder C; the plan's §1.5 and §3.6): the field
//! with its inline attachments, the tray of stored text above it, the
//! follow-up queue's strip, the `@` `/` `#` popups, the model and
//! thinking picker, the context gauge, Send and Stop, and the quiet line
//! under it with the Connectors and the linked directories. Its own
//! private views go in `composer/`.
//!
//! The Main window caches it over the whole centre (`ui::chat::view`): it
//! draws at its bottom, and says how tall it drew ([`ComposerHeight`]) so
//! the timeline keeps that room; a popup it opens floats over the
//! timeline. Its root takes no pointer events, so the timeline under its
//! empty top still scrolls. What it shows from the
//! summaries and the timeline is worked out when they change, and it
//! notifies only when that changed: while an agent streams it draws
//! nothing; a keystroke draws it alone.

mod cloning;
mod environment_picker;
mod keys;
mod parts;
mod picker;
mod queue;
mod suggestions;
mod toolbar;
mod voice;

pub(crate) use picker::label as model_label;
pub(super) use toolbar::gauge_popover;

use ensemblr_ui::type_ramp::TypeRamp as _;
use std::ops::Range;

use ensemblr_client::{ContextUsage, QueuedMessage};
use ensemblr_core::HarnessId;
use ensemblr_core::followup::{Disposition, SendHow, on_message};
use ensemblr_ui::grow::GrowCap;
use ensemblr_ui::language::FollowsLanguage as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, ExternalPaths, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Render,
    ScrollHandle, Styled as _, Subscription, Window, canvas, div, px,
};
use gpui_component::input::{InputEvent, Position, Textarea, TextareaState};
use gpui_component::v_flex;

use crate::command::chat::COMPOSER_CONTEXT;
use crate::model::chat::{SendKey, TabKey};
use crate::model::layout::TIMELINE_MAX;
use crate::state::chat::composer::{ComposerEvent, ComposerState};
use crate::strings::chat::composer as words;
use crate::ui::chat::activity;
use crate::ui::chat::timeline::empty;

/// The space on each side of the composer's column, as the timeline's.
pub(super) const SIDE: f32 = 24.;

/// A line of the field, for its rows: 14 px text at the windows' 1.45
/// line height. The field grows to two fifths of the window, then scrolls
/// (DL §4.1, `ensemblr_ui::grow`).
const LINE: f32 = 14. * 1.45;

/// The space under the composer, to the panel's edge.
pub(super) const BOTTOM: f32 = 16.;

/// The space the timeline keeps between its last row and the composer.
// Concierge’s footer uses pt_1 above its composer.
pub(super) const ABOVE: f32 = ensemblr_ui::space::TIGHT;

/// How tall the composer drew: the Main window keeps that room under the
/// timeline. A popup it opens floats over the timeline and takes none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ComposerHeight {
    /// The room, from the bottom of the chat's column.
    pub(crate) height: f32,
}

/// What the composer shows from the summaries, the preferences and the
/// timeline.
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts the toolbar reads, not one state"
)]
struct Facts {
    /// A turn runs or waits for the user: Send turns into Stop while
    /// there's nothing to send.
    running: bool,
    /// What a plain Send does now.
    disposition: Option<Disposition>,
    send_with: SendKey,
    auto_convert: bool,
    /// The Session's Harness, which its models stay on.
    pinned: Option<HarnessId>,
    /// The gauge, when it shows.
    gauge: Option<Gauge>,
    /// The queue waiting, and whether a stop held it.
    queue: Vec<QueuedMessage>,
    parked: bool,
    /// The activity strip has something to show (phase 22).
    activity: bool,
    /// `app.dictation.enabled`: the microphone shows.
    dictation: bool,
    /// The chat has no message yet: a draft tab, or a Session whose
    /// timeline opened empty. It suggests earlier chats' summaries.
    fresh: bool,
    /// The Session's Connectors, so a list that arrives later redraws
    /// the trigger.
    connectors: Option<crate::model::agent::connectors::Connectors>,
    /// What went wrong with the Workspace's Secrets at its last launch.
    secrets: Option<String>,
    /// The Environment picker, on an untouched Workspace's draft (phase 19).
    environment: Option<crate::model::environment_picker::PickerFacts>,
}

/// What the gauge and its popover say.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Gauge {
    pub(super) usage: Option<ContextUsage>,
}

/// One tab's composer.
#[cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(
        clippy::struct_excessive_bools,
        reason = "each popover's own open flag, open independently, plus the scenes' drop cue"
    )
)]
pub(crate) struct ComposerView {
    state: Entity<ComposerState>,
    /// Its tab, which never changes: a draft tab centres its heading.
    tab: TabKey,
    input: Entity<TextareaState>,
    facts: Facts,
    /// The model picker, while open.
    picker: Option<Entity<ensemblr_ui::model_picker::ModelPicker>>,
    /// The room above the Connectors panel's button, which the panel
    /// sizes to.
    connectors_lift: ensemblr_ui::model_picker::Lift,
    /// What it last told the Main window.
    reported: Option<ComposerHeight>,
    /// The gauge's popover is open.
    gauge_open: bool,
    /// The Connectors panel is open, in this window only.
    connectors_open: bool,
    /// The Environment picker's menu is open.
    environment_menu: environment_picker::Menu,
    /// Where the caret was when the field last told the state.
    caret: usize,
    /// How tall it last drew.
    height: f32,
    /// The most lines the field grows to, from the window's height.
    grow: GrowCap,
    /// How tall the chat's column it draws over is, for the popup's room.
    column: f32,
    popup_scroll: ScrollHandle,
    /// The app's dictation, where it runs (ADR 0142).
    dictation: Option<Entity<crate::state::dictation::DictationModel>>,
    /// Files are dragged over it (the snapshots set it, as no pointer
    /// drags there).
    #[cfg(any(test, feature = "ui-snapshots"))]
    dropping: bool,
    #[cfg(test)]
    renders: std::rc::Rc<std::cell::Cell<u32>>,
    /// The composer's width, measured each frame: how many tray cards a
    /// row holds.
    width: f32,
    /// The tray shows every card, past its two rows.
    tray_open: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ComposerHeight> for ComposerView {}

impl ComposerView {
    /// The composer of `state`'s tab, its field holding the tab's draft.
    pub(crate) fn new(
        state: Entity<ComposerState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let tab = state.read(cx).tab();
        let grow = GrowCap::for_window(window, LINE);
        let forge = state.read(cx).project_forge(cx);
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder_following(window, cx, move || words::placeholder(forge))
                .submit_on_enter(false)
                .auto_grow(1, grow.rows())
        });
        let app = state.read(cx).app().clone();
        let mut subscriptions = vec![
            cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.sync(true, cx);
                }
            }),
            // The caret's moves, for the popup.
            cx.observe(&input, |this, _, cx| this.sync(false, cx)),
            cx.subscribe_in(&state, window, Self::apply),
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.observe(&app, |this, _, cx| this.refresh(cx)),
            cx.subscribe(&app, |this, _, ask: &crate::state::app::Ask, cx| {
                if matches!(ask, crate::state::app::Ask::OpenEnvironmentPicker) {
                    this.open_environment_picker(cx);
                }
            }),
        ];
        if let Some(timeline) = state.read(cx).timeline().cloned() {
            subscriptions.push(cx.observe(&timeline, |this, _, cx| this.refresh(cx)));
        }
        // A draft tab's model button shows config.json's defaults.
        if let Some(config) = crate::state::prefs::Prefs::get(cx).map(|prefs| prefs.config.clone())
        {
            subscriptions.push(cx.observe(&config, |_, _, cx| cx.notify()));
        }
        let dictation = crate::state::dictation::dictation(cx);
        if let Some(dictation) = &dictation {
            subscriptions.extend(Self::follow_dictation(dictation, window, cx));
        }
        let mut this = Self {
            state,
            tab,
            input,
            facts: Facts::default(),
            picker: None,
            connectors_lift: ensemblr_ui::model_picker::Lift::default(),
            reported: None,
            gauge_open: false,
            connectors_open: false,
            environment_menu: environment_picker::Menu::default(),
            caret: 0,
            height: 0.,
            grow,
            column: 0.,
            popup_scroll: ScrollHandle::new(),
            dictation,
            #[cfg(any(test, feature = "ui-snapshots"))]
            dropping: false,
            #[cfg(test)]
            renders: std::rc::Rc::default(),
            width: 0.,
            tray_open: false,
            _subscriptions: subscriptions,
        };
        this.restore(window, cx);
        this.refresh(cx);
        this
    }

    /// Its state.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn state(&self) -> &Entity<ComposerState> {
        &self.state
    }

    /// Its field.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn input(&self) -> &Entity<TextareaState> {
        &self.input
    }

    /// Puts the keyboard in the field.
    pub(crate) fn focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.input.update(cx, |input, cx| input.focus(window, cx));
    }

    /// Sends the draft as `how` says.
    pub(crate) fn send(&mut self, how: SendHow, _: &mut Window, cx: &mut Context<'_, Self>) {
        let content = self.input.read(cx).content();
        self.state
            .update(cx, |state, cx| state.send(how, &content, cx));
    }

    /// Opens the model picker, or closes it (⌥P).
    pub(crate) fn toggle_picker(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.picker.take().is_some() {
            cx.notify();
        } else {
            self.open_picker(window, cx);
        }
    }

    /// The field's text as it is now, the caret at its end: the bench and
    /// the snapshots fill it.
    #[cfg(any(test, feature = "bench", feature = "ui-snapshots"))]
    pub(crate) fn fill(&mut self, text: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (line, character) = position_of(text, text.len());
        self.input.update(cx, |input, cx| {
            input.set_value(text.to_owned(), window, cx);
            input.set_cursor_position(Position::new(line, character), window, cx);
        });
        self.sync(true, cx);
    }

    /// Tells the state what the field holds, when it changed or the caret
    /// moved.
    fn sync(&mut self, changed: bool, cx: &mut Context<'_, Self>) {
        let input = self.input.read(cx);
        let cursor = input.cursor();
        if !changed && cursor == self.caret {
            return;
        }
        self.caret = cursor;
        let content = input.content();
        self.state
            .update(cx, |state, cx| state.edited(&content, cursor, cx));
    }

    /// Puts the tab's draft in the field, with its caret.
    fn restore(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let draft = self.state.read(cx).draft(cx);
        if draft.message.text.is_empty() {
            return;
        }
        let content = self
            .state
            .update(cx, |state, _| state.content_of(&draft.message));
        let cursor = draft.cursor.min(draft.message.text.len());
        let (line, character) = position_of(&draft.message.text, cursor);
        self.input.update(cx, |input, cx| {
            input.set_value(content, window, cx);
            input.set_cursor_position(Position::new(line, character), window, cx);
        });
        self.caret = cursor;
    }

    /// Does what the state asks of the field.
    fn apply(
        &mut self,
        _: &Entity<ComposerState>,
        event: &ComposerEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match event {
            ComposerEvent::Token { range, token } => {
                let range = range.clone().unwrap_or_else(|| {
                    let at = self.input.read(cx).cursor();
                    at..at
                });
                self.input.update(cx, |input, cx| {
                    if input
                        .replace_range_with_token(range, token.clone(), window, cx)
                        .is_ok()
                    {
                        input.insert(" ", window, cx);
                    }
                });
            }
            ComposerEvent::Text { range, text } => {
                let (range, text) = (range.clone(), text.clone());
                self.input.update(cx, |input, cx| {
                    input.set_selected_range(range, cx);
                    input.replace(text, window, cx);
                });
            }
            ComposerEvent::Untoken(id) => self.remove_token(id, window, cx),
            ComposerEvent::GiveBack(message) => {
                let current = self.state.read(cx).message(&self.input.read(cx).content());
                let joined = crate::model::chat::composer::appended(current, message.clone());
                let content = self.state.update(cx, |state, _| state.content_of(&joined));
                let (line, character) = position_of(&joined.text, joined.text.len());
                self.input.update(cx, |input, cx| {
                    input.set_value(content, window, cx);
                    input.set_cursor_position(Position::new(line, character), window, cx);
                    input.focus(window, cx);
                });
                self.sync(true, cx);
            }
            ComposerEvent::Sent => {
                self.input
                    .update(cx, |input, cx| input.set_value("", window, cx));
                self.caret = 0;
            }
            ComposerEvent::Stored => self.sync(true, cx),
            ComposerEvent::Refocus => self.focus(window, cx),
        }
    }

    /// Takes the token `id` out of the field.
    fn remove_token(&self, id: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        let range: Option<Range<usize>> = self
            .input
            .read(cx)
            .tokens()
            .iter()
            .find(|span| span.token().id() == id)
            .map(gpui_component::input::InlineTokenSpan::range);
        if let Some(range) = range {
            self.input.update(cx, |input, cx| {
                input.set_selected_range(range, cx);
                input.replace("", window, cx);
            });
        }
    }

    /// Works out what it shows from the summaries and the timeline; draws
    /// again only when that changed.
    fn refresh(&mut self, cx: &mut Context<'_, Self>) {
        let facts = self.facts(cx);
        if facts != self.facts {
            self.facts = facts;
            cx.notify();
        }
    }

    fn facts(&self, cx: &App) -> Facts {
        let state = self.state.read(cx);
        let app = state.app().read(cx);
        let preferences = app.chat().preferences;
        let summary = match state.tab() {
            TabKey::Session(session) => app.store().sessions.get(&session),
            TabKey::Draft(_) => None,
        };
        let running =
            summary.is_some_and(|summary| crate::model::workspaces::in_turn(&summary.state));
        let detail = state
            .timeline()
            .and_then(|timeline| timeline.read(cx).detail());
        let gauge = summary
            .filter(|summary| {
                crate::model::chat::composer::shows_gauge(
                    summary.context,
                    preferences.always_show_context,
                )
            })
            .map(|summary| Gauge {
                usage: summary.context,
            });
        Facts {
            running,
            disposition: Some(on_message(running, preferences.follow_up, SendHow::Auto)),
            send_with: preferences.send_with,
            auto_convert: preferences.auto_convert_long_text,
            pinned: summary.map(|summary| summary.harness),
            gauge,
            queue: detail
                .map(|detail| detail.queue.clone())
                .unwrap_or_default(),
            parked: detail.is_some_and(|detail| detail.queue.iter().any(|queued| queued.parked)),
            activity: state
                .timeline()
                .is_some_and(|timeline| activity::shown(timeline.read(cx))),
            dictation: preferences.dictation,
            fresh: state.timeline().is_none_or(|timeline| {
                let timeline = timeline.read(cx);
                timeline.summary().is_some() && timeline.rows().is_empty()
            }),
            connectors: crate::state::agent::connectors::facts(&self.state, cx),
            secrets: app.secrets_notice(state.workspace()).map(str::to_owned),
            environment: match state.tab() {
                TabKey::Draft(_) => {
                    app.environment_picker(state.workspace(), !state.tray().is_empty())
                }
                TabKey::Session(_) => None,
            },
        }
    }

    /// Says how tall it drew, when that changed.
    fn measured(&mut self, height: f32, width: f32, cx: &mut Context<'_, Self>) {
        if (self.width - width).abs() > 0.5 {
            self.width = width;
            cx.notify();
        }
        self.height = height;
        self.report(cx);
    }

    /// Tells the Main window the room to keep, when that changed: the
    /// composer's own. Its popups float over the timeline.
    fn report(&mut self, cx: &mut Context<'_, Self>) {
        let now = ComposerHeight {
            height: self.height,
        };
        let same = self
            .reported
            .is_some_and(|was| (was.height - now.height).abs() <= 0.5);
        if !same {
            self.reported = Some(now);
            cx.emit(now);
        }
    }

    /// The room the tray has now.
    const fn tray_room(&self) -> parts::TrayRoom {
        parts::TrayRoom {
            width: self.width,
            open: self.tray_open,
        }
    }

    /// Shows every tray card, or the first two rows again.
    pub(super) fn toggle_tray(&mut self, cx: &mut Context<'_, Self>) {
        self.tray_open = !self.tray_open;
        cx.notify();
    }

    /// Keeps the column's height, for the popup, when that changed.
    fn column_measured(&mut self, height: f32, cx: &mut Context<'_, Self>) {
        if (self.column - height).abs() > 0.5 {
            self.column = height;
            cx.notify();
        }
    }

    /// The room between the top of the chat's column and the composer: 0
    /// until both were measured. Over a draft's centred heading, the
    /// popup may cover the heading.
    pub(super) fn room_above(&self) -> f32 {
        if self.column <= 0. || self.height <= 0. {
            return 0.;
        }
        let below = self.column - (self.height - ABOVE);
        match self.heading_room() {
            Some(heading) => centred_room(below, heading),
            None => below,
        }
    }

    /// The heading's room, when the composer centres a draft tab's heading
    /// over itself: a draft tab, and room for the pair. Measured first.
    fn heading_room(&self) -> Option<f32> {
        let draft = matches!(self.tab, TabKey::Draft(_));
        let fits = self.column > 0.
            && self.height > 0.
            && self.height - ABOVE + empty::HEADING_ROOM <= self.column;
        (draft && fits).then_some(empty::HEADING_ROOM)
    }

    /// A draft tab's heading, centred over the composer while it fits.
    /// While the model picker is open it fades out, keeping its room: the
    /// picker rises over it, and a line half under the picker read as cut.
    fn heading(&self, cx: &App) -> Option<gpui::AnyElement> {
        self.heading_room().map(|_| {
            let state = self.state.read(cx);
            let heading = empty::heading(
                state.app().read(cx),
                state.workspace(),
                state.picked_harness(cx),
                cx,
            );
            div()
                .flex_none()
                .w_full()
                .when(self.picker.is_some(), |shown| shown.opacity(0.))
                .child(heading)
                .into_any_element()
        })
    }

    /// The column it draws, top down: the plan bar, the notices, the
    /// queue, the tray, the offer and an empty chat's suggestions, then
    /// the frame with the quiet line under it, measured as it paints. The
    /// popup rises from the frame's top, over what stands above it.
    fn stack(&self, window: &Window, cx: &Context<'_, Self>) -> gpui::Div {
        let measured = cx.entity().downgrade();
        v_flex()
            .relative()
            .w_full()
            .gap_2()
            .children(crate::ui::agent::modes::plan_bar(&self.state, cx))
            .children(self.facts.secrets.clone().map(|notice| {
                crate::ui::integrations::secrets::workspace_notice(&self.state, notice, cx)
            }))
            .children(queue::queue_strip(
                &self.facts.queue,
                self.facts.parked,
                &self.state,
                cx,
            ))
            .children(parts::tray(&self.state, self.tray_room(), cx))
            .children(crate::ui::agent::files::link_offer(&self.state, cx))
            .children(self.suggestions(cx))
            .children(
                self.state
                    .read(cx)
                    .timeline()
                    .cloned()
                    .filter(|_| self.facts.activity)
                    .map(activity::bar),
            )
            .child(
                v_flex()
                    .relative()
                    .w_full()
                    .gap_1()
                    .child(match self.cloning(cx) {
                        Some(cloning) => cloning,
                        None => self.field_box(window, cx).into_any_element(),
                    })
                    .child(self.footer(cx))
                    .children(self.popup(cx)),
            )
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let height = f32::from(bounds.size.height) + BOTTOM + ABOVE;
                        let width = f32::from(bounds.size.width);
                        // Read before writing: gpui-fast draws every view
                        // that read the composer again after it is updated,
                        // changed or not, and this runs on every frame.
                        if let Some(composer) = measured.upgrade() {
                            let held = composer.read(cx);
                            if (held.width - width).abs() > 0.5
                                || (held.height - height).abs() > 0.5
                            {
                                composer.update(cx, |this, cx| this.measured(height, width, cx));
                            }
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
    }

    /// The box: the field, the shell command's cue, the problem, and the
    /// toolbar.
    fn field_box(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let problem = state.problem().cloned();
        // AFK's border: grey and dashed (the plan's Q20).
        let afk = crate::ui::agent::modes::border(&self.state, cx);
        let tokens = parts::token_renderer(&self.state, &self.input);
        let field = Textarea::new(&self.input)
            .appearance(false)
            .aria_label(words::FIELD)
            .token(tokens)
            .on_token_click(parts::token_click(&self.state));
        let lit = {
            #[cfg(any(test, feature = "ui-snapshots"))]
            {
                self.dropping
            }
            #[cfg(not(any(test, feature = "ui-snapshots")))]
            {
                false
            }
        };
        // Concierge's frame; AFK's edge and a drop's light are Ensemblr's.
        ensemblr_ui::composer_frame::frame(cx)
            .id("composer")
            .debug_selector(|| "chat-composer".to_owned())
            .key_context(COMPOSER_CONTEXT)
            .w_full()
            .when_some(afk, gpui::Styled::border_color)
            .when(afk.is_some(), gpui::Styled::border_dashed)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths = paths.paths().to_vec();
                this.state
                    .update(cx, |state, cx| state.attach_paths(paths, cx));
            }))
            .child(div().text_reading().child(field))
            .when(self.shell_mode(cx), |column| {
                column.child(parts::shell_cue(cx))
            })
            .when_some(problem, |column, problem| {
                column.child(parts::problem(problem, &self.state, cx))
            })
            .children(self.dictation_status(cx))
            .children(self.switch_error(cx))
            .child(self.toolbar(window, cx))
            .child(ensemblr_ui::composer_frame::drop_cue::<ExternalPaths>(
                lit, cx,
            ))
    }
}

impl Focusable for ComposerView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.read(cx).focus_handle(cx)
    }
}

impl Render for ComposerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        #[cfg(test)]
        self.renders.set(self.renders.get() + 1);
        self.grow.fit(&self.input, LINE, window, cx);
        let stack = self.stack(window, cx);
        let column = cx.entity().downgrade();
        let heading = self.heading(cx);
        let centred = heading.is_some();
        // The root takes no pointer events, so the timeline under its
        // empty top scrolls and clicks as if nothing were there.
        div()
            .size_full()
            .child(
                canvas(
                    move |bounds: Bounds<Pixels>, _, cx| {
                        let height = f32::from(bounds.size.height);
                        // Read before writing, as `measured` does.
                        if let Some(column) = column.upgrade()
                            && (column.read(cx).column - height).abs() > 0.5
                        {
                            column.update(cx, |this, cx| this.column_measured(height, cx));
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .flex()
            .flex_col()
            .map(|root| {
                if centred {
                    root.justify_center()
                } else {
                    root.justify_end()
                }
            })
            .items_center()
            .when_some(heading, |root, heading| {
                root.child(
                    div()
                        .w_full()
                        .max_w(px(TIMELINE_MAX + 2. * SIDE))
                        .px(px(SIDE))
                        .child(heading),
                )
            })
            .child(
                v_flex()
                    .relative()
                    .w_full()
                    .max_w(px(TIMELINE_MAX + 2. * SIDE))
                    .px(px(SIDE))
                    .pb(px(BOTTOM))
                    .capture_action(cx.listener(Self::on_paste))
                    .capture_action(cx.listener(Self::on_up))
                    .capture_action(cx.listener(Self::on_down))
                    .capture_action(cx.listener(Self::on_enter))
                    .capture_action(cx.listener(Self::on_tab))
                    .capture_action(cx.listener(Self::on_shift_tab))
                    .capture_action(cx.listener(Self::on_escape))
                    .child(stack),
            )
    }
}

impl ComposerView {
    /// Opens the Connectors panel, as a notice's Open Connectors does.
    pub(crate) fn open_connectors(&mut self, cx: &mut Context<'_, Self>) {
        self.connectors_open = true;
        cx.notify();
    }
}

#[cfg(any(test, feature = "ui-snapshots"))]
impl ComposerView {
    /// How many times it rendered.
    #[cfg(test)]
    pub(crate) fn renders(&self) -> u32 {
        self.renders.get()
    }

    /// Whether the Connectors panel is open.
    #[cfg(test)]
    pub(crate) const fn connectors_open(&self) -> bool {
        self.connectors_open
    }

    /// The Connectors it last drew the trigger from.
    #[cfg(test)]
    pub(crate) const fn connectors(&self) -> Option<&crate::model::agent::connectors::Connectors> {
        self.facts.connectors.as_ref()
    }

    /// Draws the border a drag of files lights, for the snapshots.
    pub(crate) fn show_drop(&mut self, cx: &mut Context<'_, Self>) {
        self.dropping = true;
        cx.notify();
    }

    /// Opens the gauge's popover, for the snapshots.
    pub(crate) fn show_gauge(&mut self, cx: &mut Context<'_, Self>) {
        self.gauge_open = true;
        cx.notify();
    }

    /// Opens the Connectors panel, for the snapshots.
    pub(crate) fn show_connectors(&mut self, cx: &mut Context<'_, Self>) {
        self.connectors_open = true;
        cx.notify();
    }
}

/// The room above a composer centred with a heading of `heading` px over
/// it, where `free` px of the column are left once the composer drew: half
/// the free room around the pair, and the heading's.
fn centred_room(free: f32, heading: f32) -> f32 {
    (free - heading) / 2. + heading
}

/// The line and character of byte `at` of `text`, as a field's caret
/// counts them.
fn position_of(text: &str, at: usize) -> (u32, u32) {
    let before = text.get(..at).unwrap_or(text);
    let line = before.matches('\n').count();
    let column = before
        .rsplit('\n')
        .next()
        .unwrap_or_default()
        .chars()
        .count();
    (
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(column).unwrap_or(u32::MAX),
    )
}

#[cfg(test)]
mod tests;
