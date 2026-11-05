//! The Quick panel: a box to ask Claude in, near the top of the screen. It
//! grows to show the answer as it streams in, and Claude's Questions for the
//! user to answer, and pops the Chat out into the Main window. Esc closes
//! it; the Chat goes on in the sidebar, and its Questions keep waiting
//! there. Files dropped on it, or files and pictures pasted into it, go
//! with the next question. The user's send key says which Enter asks, as in
//! the Main window's composer.

use concierge_core::Harness;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, ExternalPaths,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, WindowBackgroundAppearance,
    canvas, div, px, size,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Enter, Paste, Position, Textarea, TextareaState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::composer::{grow_rows, position_of};
use crate::model::harness::{ask_anything, next_harness};
use crate::model::placement::next_account;
use crate::model::quick::Phase;
use crate::state::app::AppState;
use crate::state::quick::{Asked, QuickPanelState};
use crate::state::shortcuts::{self, send_key};
use crate::ui::attachments::{ChipAction, attachment_chip};
use crate::ui::composer::account_menu::{CHIP_MAX_WIDTH, account_icon};
use crate::ui::harness_mark::harness_mark;
use crate::ui::keyboard::TabStops as _;
use crate::ui::markdown;
use crate::ui::overlay::{self, Fallback, Keyboard, Overlay};
use crate::ui::parts::{brand, brand_mark, muted};
use crate::ui::paste::PasteCatcher;
use crate::ui::question::{Placement, QuestionCard};
use crate::ui::window_frame;

/// How far the mark sits below the top of the field, so it centres on the
/// field's first line of text.
const MARK_TOP: f32 = 6.;

/// The mark's size, and the gap between it and the field: how far the
/// Attachments sit in, to line up with the text.
const MARK_SIZE: f32 = 24.;
const MARK_GAP: f32 = 8.;

/// How far the Harness picker sits below the top of the field, so it
/// lines up with the field's first line of text.
const PICKER_TOP: f32 = 4.;

/// The panel's width.
pub(crate) const WIDTH: f32 = 680.;

/// Its height before anything is asked: just the box.
pub(crate) const COMPACT_HEIGHT: f32 = 76.;

/// The most it grows to once it shows an answer: a shorter one fits it,
/// and a longer one scrolls.
pub(crate) const EXPANDED_HEIGHT: f32 = 420.;

/// The most it grows to while Claude's Questions wait under the answer.
pub(crate) const ASKING_HEIGHT: f32 = 640.;

/// What it needs around what it measures once it shows an answer: its
/// border and padding, top and bottom, and the line between the box and the
/// answer with the space on either side of it.
const AROUND_MEASURED: f32 = 2. * 1. + 2. * 12. + 8. + 1. + 8.;

/// The space above the keyboard hint under an answer.
const HINT_GAP: f32 = 8.;

/// How much it grows before anything is asked, to say why a question didn't
/// go out, or why an Attachment was turned away.
pub(crate) const ERROR_HEIGHT: f32 = 24.;

/// How much it grows for the row of Attachments: a chip and the gap above
/// it.
pub(crate) const ATTACHMENTS_HEIGHT: f32 = 32.;

/// Its border and padding, top and bottom, around the box and what sits
/// under it.
const AROUND_ABOVE: f32 = 2. * 1. + 2. * 12.;

/// How much of the display the box may take: less than the Main window's
/// composer, so the answer still fits under it on screen.
const BOX_SHARE: f32 = 0.25;

/// The display's height when it isn't known.
const DISPLAY_FALLBACK: f32 = 900.;

/// The lines the box starts with, before it measures the display.
const START_ROWS: usize = 8;

/// How far down the screen it sits, as a share of the display's height.
const TOP_FRACTION: f32 = 0.18;

/// Where it sits when the display's height isn't known.
const TOP_FALLBACK: f32 = 160.;

/// How opaque its background is. `KWin` blurs what is behind it; elsewhere
/// it is nearly solid, so text stays readable over any window.
const BACKGROUND_OPACITY: f32 = 0.88;

/// The layer-shell namespace, for compositor rules such as Hyprland's
/// `layerrule = blur, concierge-quick-panel`.
pub(crate) const NAMESPACE: &str = "concierge-quick-panel";

/// The user asked to see the Main window: the Chat, which the panel has
/// already selected there, or the Setup screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PopOut;

/// The Quick panel's root view.
pub(crate) struct QuickPanel {
    state: Entity<QuickPanelState>,
    composer: Entity<TextareaState>,
    /// Claude's Questions, once there is a Chat to ask them.
    questions: Option<Entity<QuestionCard>>,
    /// Turns files and pictures pasted into the box into Attachments.
    paste: PasteCatcher,
    /// The height the window was last given.
    height: Pixels,
    /// Keeps the panel as tall as the card.
    watching_card: Option<Subscription>,
    /// How tall the box with what sits under it, the answer with the card,
    /// and the hint under it were when last drawn: the panel fits them.
    measured: Measured,
    /// Whether it points to the Setup screen, as last drawn.
    needs_setup: bool,
    /// The Harness the placeholder names.
    harness: Harness,
    /// The most lines the box grows to, from the display's height.
    max_rows: usize,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PopOut> for QuickPanel {}

impl QuickPanel {
    /// Where and how the panel floats.
    pub(crate) fn overlay(cx: &App) -> Overlay {
        Overlay {
            namespace: NAMESPACE,
            top: overlay::below_top(cx, TOP_FRACTION, px(TOP_FALLBACK)),
            size: size(px(WIDTH), px(COMPACT_HEIGHT)),
            keyboard: Keyboard::Exclusive,
            // Blurred behind its rounded card by `background_blur`, not by
            // GPUI, whose blur takes the whole, square surface.
            background: WindowBackgroundAppearance::Transparent,
            fallback: Fallback::Window,
        }
    }

    pub(crate) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let needs_setup = app.read(cx).setup().is_some();
        // Claude Code being set up, or no longer, changes the line that
        // points to the Setup screen.
        // So do the Harnesses the daemon says are installed, which the
        // picker and the placeholder follow.
        let setup_changed = cx.observe_in(&app, window, |this, app, window, cx| {
            let needs_setup = app.read(cx).setup().is_some();
            if needs_setup != this.needs_setup {
                this.needs_setup = needs_setup;
                this.fit(window, cx);
            }
            this.follow_harness(window, cx);
            cx.notify();
        });
        let state = cx.new(|_| QuickPanelState::new(app));
        let harness = state.read(cx).harness(cx).unwrap_or(Harness::ClaudeCode);
        // Every Enter the panel doesn't take adds a new line.
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(ask_anything(harness))
                .submit_on_enter(false)
                .auto_grow(1, START_ROWS)
        });
        let mut subscriptions = vec![
            setup_changed,
            cx.observe_in(&state, window, |this, _, window, cx| {
                this.follow_harness(window, cx);
                this.follow_chat(window, cx);
                this.fit(window, cx);
            }),
            // The box clears once the question is in the Chat, so one that
            // didn't go out is still there to send again.
            cx.subscribe_in(&state, window, |this, _, _: &Asked, window, cx| {
                this.composer
                    .update(cx, |composer, cx| composer.set_value("", window, cx));
            }),
            // Every change to the text or the cursor, for the draft.
            cx.observe(&composer, |this, composer, cx| {
                let composer = composer.read(cx);
                let (text, cursor) = (composer.value(), composer.cursor());
                this.state
                    .update(cx, |state, cx| state.edited(&text, cursor, cx));
            }),
        ];
        if let Some(shortcuts) = shortcuts::shortcuts(cx) {
            subscriptions.push(cx.observe(&shortcuts, |_, _, cx| cx.notify()));
        }
        // The box opens on the draft it left when it last closed.
        let draft = state.update(cx, QuickPanelState::restore);
        let (line, character) = position_of(draft.text(), draft.cursor());
        composer.update(cx, |composer, cx| {
            if !draft.text().is_empty() {
                composer.replace_all(draft.text().to_owned(), window, cx);
                composer.set_cursor_position(Position::new(line, character), window, cx);
            }
            composer.focus(window, cx);
        });
        let pasted_into = state.clone();
        let paste = PasteCatcher::new(composer.clone(), move |pasted, cx| {
            pasted_into.update(cx, |state, cx| state.take_in(pasted, cx));
        });
        Self {
            state,
            composer,
            questions: None,
            paste,
            height: px(COMPACT_HEIGHT),
            watching_card: None,
            measured: Measured::default(),
            needs_setup,
            harness,
            max_rows: START_ROWS,
            _subscriptions: subscriptions,
        }
    }

    /// Puts `text` in the box, for the snapshots.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) fn type_text(&self, text: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.composer
            .update(cx, |composer, cx| composer.set_value(text, window, cx));
    }

    /// The panel's view model.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn state(&self) -> &Entity<QuickPanelState> {
        &self.state
    }

    /// The height the window was last given.
    #[cfg(any(test, feature = "ui-snapshots"))]
    pub(crate) const fn fitted_height(&self) -> Pixels {
        self.height
    }

    /// Words the box's placeholder for the Harness the Chat starts on, or
    /// runs on, when it changes.
    fn follow_harness(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(harness) = self.state.read(cx).harness(cx) else {
            return;
        };
        if self.harness != harness {
            self.harness = harness;
            self.composer.update(cx, |composer, cx| {
                composer.set_placeholder(ask_anything(harness), window, cx);
            });
        }
    }

    /// The Harness picker, until the first question makes the Chat: none
    /// unless more than one is installed.
    fn harness_picker(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let state = self.state.read(cx);
        let offered = state.offered_harnesses(cx);
        let current = state.harness(cx)?;
        if offered.is_empty() {
            return None;
        }
        // A click moves to the next Harness rather than opening a menu: the
        // panel's window is too short for one, and GPUI clips a menu to its
        // window.
        let next = next_harness(current, &offered);
        let panel = self.state.clone();
        Some(
            div().pt(px(PICKER_TOP)).child(
                Button::new("quick-harness")
                    .dense()
                    .ghost()
                    .icon(harness_mark(current))
                    .label(current.to_string())
                    .on_click(move |_, _, cx| {
                        panel.update(cx, |state, cx| state.pick_harness(next, cx));
                    }),
            ),
        )
    }

    /// The Account picker, until the first question makes the Chat: none
    /// while the Machine has fewer than two Accounts. Like the Harness
    /// picker, a click moves to the next place rather than opening a menu
    /// the panel would clip.
    fn account_picker(&self, cx: &Context<'_, Self>) -> Option<impl IntoElement> {
        let state = self.state.read(cx);
        let offered = state.offered_accounts(cx);
        if offered.is_empty() {
            return None;
        }
        let current = state.account(cx);
        let next = next_account(current, &offered);
        let accounts = state.accounts(cx);
        let panel = self.state.clone();
        Some(
            div().pt(px(PICKER_TOP)).child(
                Button::new("quick-account")
                    .dense()
                    .ghost()
                    .icon(account_icon(current))
                    .label(crate::model::placement::short_name(&accounts.name(current)))
                    .max_w(px(CHIP_MAX_WIDTH))
                    .tooltip(format!(
                        "Where this Chat syncs. Click for {}.",
                        accounts.name(next)
                    ))
                    .on_click(move |_, _, cx| {
                        panel.update(cx, |state, cx| state.pick_account(next, cx));
                    }),
            ),
        )
    }

    /// Makes the card for the Chat's Questions once the Chat exists.
    fn follow_chat(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.questions.is_some() {
            return;
        }
        let Some(chat) = self.state.read(cx).chat().cloned() else {
            return;
        };
        // Questions take the keyboard unless the user is typing a question.
        let typing = self.composer.downgrade();
        let card = cx.new(|cx| {
            QuestionCard::new(
                chat,
                Placement::QuickPanel,
                Box::new(move |_, cx| {
                    typing
                        .upgrade()
                        .is_none_or(|field| field.read(cx).value().trim().is_empty())
                }),
                window,
                cx,
            )
        });
        // The panel grows with the card.
        self.watching_card = Some(cx.observe_in(&card, window, |this, _, window, cx| {
            this.fit(window, cx);
        }));
        self.questions = Some(card);
    }

    /// Gives the window the height of what the panel shows.
    fn fit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.resize(window, cx);
        cx.notify();
    }

    /// Gives the window the height of what the panel shows, when it changed.
    fn resize(&mut self, window: &mut Window, cx: &App) {
        let asking = self.asking(cx).is_some();
        let fit = Fit {
            natural: self.measured.natural_height(!asking),
            asking,
        };
        let height = height(self.state.read(cx), fit, self.measured.above, cx);
        if height != self.height {
            self.height = height;
            overlay::resize(window, size(px(WIDTH), height), cx);
        }
    }

    /// Lets the box grow to [`BOX_SHARE`] of the display it floats
    /// on, then scroll inside; it shrinks back with its text.
    fn fit_rows(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let display = window.display(cx).map_or(DISPLAY_FALLBACK, |display| {
            f32::from(display.bounds().size.height)
        });
        let rows = grow_rows(display * BOX_SHARE, f32::from(window.line_height()));
        if rows != self.max_rows {
            self.max_rows = rows;
            self.composer
                .update(cx, |composer, cx| composer.set_auto_grow(1, rows, cx));
        }
    }

    /// Notes how tall `part` was drawn, and draws again when it changed.
    fn measured(&mut self, part: Part, height: Pixels, cx: &mut Context<'_, Self>) {
        let slot = match part {
            Part::Above => &mut self.measured.above,
            Part::Answer => &mut self.measured.answer,
            Part::Hint => &mut self.measured.hint,
        };
        if *slot != height {
            *slot = height;
            cx.notify();
        }
    }

    /// A box that measures `part` of the panel as it is drawn: its parent
    /// must be `relative`.
    fn measure(part: Part, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        canvas(
            move |bounds, _, cx| {
                let _gone = view.update(cx, |panel, cx| {
                    panel.measured(part, bounds.size.height, cx);
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// The card for Claude's Questions, while they wait.
    fn asking(&self, cx: &App) -> Option<Entity<QuestionCard>> {
        self.questions
            .clone()
            .filter(|card| card.read(cx).is_asking(cx))
    }

    fn submit(&mut self, cx: &mut Context<'_, Self>) {
        let text = self.composer.read(cx).value().to_string();
        self.state.update(cx, |state, cx| state.submit(&text, cx));
    }

    /// The Enter the send key names asks; any other falls through to the
    /// box, which adds a new line.
    fn on_enter(&mut self, enter: &Enter, _: &mut Window, cx: &mut Context<'_, Self>) {
        if send_key(cx).sends(enter.shift, enter.secondary) {
            self.submit(cx);
            cx.stop_propagation();
        }
    }

    fn pop_out(&mut self, cx: &mut Context<'_, Self>) {
        if self
            .state
            .update(cx, |state, cx| state.pop_out(cx))
            .is_some()
        {
            cx.emit(PopOut);
        }
    }

    fn answer(&self, cx: &Context<'_, Self>) -> AnyElement {
        let state = self.state.read(cx);
        let answer = state.answer();
        let thinking = state.phase() == Phase::Asking && state.error(cx).is_none();
        // The chat is made on the daemon's default Harness, so it names its
        // agent once it exists; before that, the Harness the panel will ask.
        let agent = state.harness(cx).map_or("The agent", Harness::agent);
        let content = v_flex()
            .relative()
            .gap_2()
            .child(Self::measure(Part::Answer, cx))
            // What was asked is an echo; the answer under it leads.
            .children(state.question().map(|question| {
                div()
                    .text_body()
                    .text_color(cx.theme().muted_foreground)
                    .child(question.to_owned())
            }))
            .when(!answer.text.is_empty(), |column| {
                column.child(
                    div()
                        .text_reading()
                        .child(
                            TextView::markdown("quick-answer-text", answer.text.clone())
                                .plugin(markdown::Answer),
                        ),
                )
            })
            // One line for how the work goes: the spinner while it does,
            // then what it took.
            .when(thinking || answer.streaming || answer.tools > 0, |column| {
                let said = match answer.tools {
                    0 if answer.text.is_empty() => Some(format!("{agent} is thinking…")),
                    0 => None,
                    1 => Some("Used 1 tool.".to_owned()),
                    count => Some(format!("Used {count} tools.")),
                };
                column.child(
                    h_flex()
                        .gap_2()
                        .when(thinking || answer.streaming, |row| {
                            row.child(ensemblr_ui::status_mark::spinner(12., cx.theme().muted_foreground))
                        })
                        .children(said.map(|said| muted(said, cx))),
                )
            })
            .children(answer.notice.clone().map(|notice| muted(notice, cx)))
            .when(answer.needs_permission, |column| {
                column.child(
                    h_flex()
                        .gap_2()
                        .p_2()
                        .rounded_lg()
                        .bg(cx.theme().warning.opacity(0.12))
                        .child(Icon::new(IconName::TriangleAlert).small().text_color(cx.theme().warning))
                        .child(div().flex_1().text_body().child(format!(
                            "{agent} needs permission to go on. Answer it in the Main window."
                        )))
                        .child(pop_out_button("quick-pop-out-permission", "Review permission", cx)),
                )
            })
            .children(state.error(cx).map(|error| {
                h_flex()
                    .gap_2()
                    .text_body()
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleAlert).small())
                    .child(error.to_owned())
            }))
            // Claude's Questions come under the answer and scroll with it
            // when the panel can't grow enough to show both.
            .children(self.asking(cx));
        v_flex()
            .id("quick-answer")
            .flex_1()
            .min_h_0()
            .px_1()
            .overflow_y_scrollbar()
            .child(content)
            .into_any_element()
    }

    /// The Attachments for the next question, in one row under the box,
    /// each with a button that takes it off. `None` when there are none.
    fn attachments(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let paths = self.state.read(cx).attachments();
        if paths.is_empty() {
            return None;
        }
        let view = cx.entity().downgrade();
        let chips: Vec<AnyElement> = paths
            .iter()
            .enumerate()
            .map(|(index, path)| {
                let view = view.clone();
                let remove = ChipAction::Remove(Box::new(move |_, _, cx| {
                    let _gone = view.update(cx, |this, cx| {
                        this.state
                            .update(cx, |state, cx| state.remove_attachment(index, cx));
                    });
                }));
                attachment_chip(("quick-attachment", index), path, remove, cx)
            })
            .collect();
        Some(
            h_flex()
                .id("quick-attachments")
                .gap_2()
                .pl(px(MARK_SIZE + MARK_GAP))
                // Room for a chip's focus ring inside the scroll box's clip.
                .py_1()
                .pr_0p5()
                .overflow_x_scroll()
                .children(chips)
                .into_any_element(),
        )
    }
}

/// A line in the danger colour under the box.
fn problem_line(problem: String, cx: &App) -> impl IntoElement {
    div()
        .text_small()
        .text_color(cx.theme().danger)
        .child(problem)
}

/// The line under the box while Claude Code isn't set up: what is wrong,
/// and the button that opens the Setup screen in Concierge.
fn setup_line(cx: &Context<'_, QuickPanel>) -> impl IntoElement {
    h_flex()
        .id("quick-setup")
        .gap_2()
        .text_small()
        .text_color(cx.theme().warning)
        .child(Icon::new(IconName::TriangleAlert).xsmall())
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child("Claude Code isn't set up yet."),
        )
        .child(
            Button::new("quick-open-setup")
                .dense()
                .outline()
                .label("Open Concierge")
                .on_click(cx.listener(|_, _, _, cx| cx.emit(PopOut))),
        )
}

impl Render for QuickPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        self.fit_rows(window, cx);
        self.resize(window, cx);
        let state = self.state.read(cx);
        let has_chat = state.chat_id(cx).is_some();
        let expanded = state.phase().is_expanded();
        // Before anything is asked, a failure shows under the box.
        let idle_error = (!expanded)
            .then(|| state.error(cx).map(str::to_owned))
            .flatten();
        let asking = self.asking(cx).is_some();
        let turned_away = state.attachment_problem().map(str::to_owned);
        let attachments = self.attachments(cx);
        let needs_setup = self.needs_setup && !expanded;
        let paste = self.paste.clone();
        let harness_picker = self.harness_picker(cx);
        let account_picker = self.account_picker(cx);
        // The mark lines up with the text's first line, not with the middle
        // of the taller field, and sits close to the text.
        let above = h_flex()
            .gap(px(MARK_GAP))
            .items_start()
            .child(div().pt(px(MARK_TOP)).child(brand_mark(px(MARK_SIZE))))
            .child(
                // Only the box's Enter sends, and only its paste attaches:
                // one in a field of Claude's Questions is the card's.
                div()
                    .flex_1()
                    .min_w_0()
                    .capture_action(move |_: &Paste, window, cx| paste.catch(window, cx))
                    .capture_action(cx.listener(Self::on_enter))
                    .child(Textarea::new(&self.composer).appearance(false)),
            )
            .when(has_chat, |row| {
                row.child(pop_out_button("quick-pop-out", "Pop out", cx))
            })
            .children(harness_picker)
            .children(account_picker);
        v_flex()
            .id("quick-panel")
            .size_full()
            .p_3()
            .gap_2()
            .rounded(window_frame::RADIUS)
            .border_1()
            .border_color(cx.theme().window_border)
            .bg(window_frame::see_through(
                cx.theme().background.opacity(BACKGROUND_OPACITY),
                cx,
            ))
            .text_color(cx.theme().foreground)
            .tab_stops()
            .drag_over::<ExternalPaths>({
                let accent = brand(cx);
                move |style, _, _, _| style.border_color(accent)
            })
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths = paths.paths().to_vec();
                this.state
                    .update(cx, |state, cx| state.add_attachments(paths, cx));
            }))
            // Esc closes the panel even over Claude's Questions: they keep
            // waiting, and the tray says so.
            .capture_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    window.remove_window();
                }
            }))
            .child(
                v_flex()
                    .relative()
                    // Its own height, never squeezed to the window's: the
                    // panel measures it to know how tall to grow.
                    .flex_none()
                    .gap_2()
                    .child(Self::measure(Part::Above, cx))
                    .child(above)
                    .children(attachments)
                    .children(turned_away.map(|problem| problem_line(problem, cx)))
                    .children(idle_error.map(|error| problem_line(error, cx)))
                    .when(needs_setup, |above| above.child(setup_line(cx))),
            )
            .when(expanded, |panel| {
                panel
                    .child(div().h(px(1.)).w_full().bg(cx.theme().border))
                    .child(self.answer(cx))
                    .when(!asking, |panel| {
                        panel.child(
                            div()
                                .relative()
                                .flex_none()
                                .child(Self::measure(Part::Hint, cx))
                                // On the answer's edge, which sits in by
                                // the room its scrollbar takes.
                                .px_1()
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child(send_key(cx).quick_panel_hint()),
                        )
                    })
            })
    }
}

fn pop_out_button(
    id: &'static str,
    label: &'static str,
    cx: &Context<'_, QuickPanel>,
) -> impl IntoElement {
    Button::new(id)
        .dense()
        .outline()
        .icon(IconName::ExternalLink)
        .label(label)
        .on_click(cx.listener(|this, _, _, cx| this.pop_out(cx)))
}

/// Which part of the panel a measure is of.
#[derive(Debug, Clone, Copy)]
enum Part {
    /// The box, with the Attachments and problems under it.
    Above,
    /// The answer with Claude's Questions, as tall as it is, not as tall as
    /// the room it scrolls in.
    Answer,
    /// The keyboard hint under the answer.
    Hint,
}

/// What the panel measured of itself on its last frame.
#[derive(Debug, Clone, Copy, Default)]
struct Measured {
    above: Pixels,
    answer: Pixels,
    hint: Pixels,
}

impl Measured {
    /// How tall the panel would be to show all of it, the keyboard hint
    /// under the answer when `hint`.
    fn natural_height(self, hint: bool) -> Pixels {
        let hint = if hint {
            self.hint + px(HINT_GAP)
        } else {
            px(0.)
        };
        self.above + self.answer + hint + px(AROUND_MEASURED)
    }
}

/// What the panel would need to show all of an answer.
#[derive(Debug, Clone, Copy)]
struct Fit {
    /// Its height with everything in it, as last drawn.
    natural: Pixels,
    /// Whether the card of Claude's Questions shows under the answer.
    asking: bool,
}

/// The panel's height for what `state` shows: an answer, as tall as it is
/// up to [`EXPANDED_HEIGHT`], or with the card of Claude's Questions up to
/// [`ASKING_HEIGHT`], scrolling past that; or the box with the Attachments,
/// why one was turned away and why a question didn't go out, each where
/// there is one.
///
/// A box taller than its one line, `above` as last drawn, adds to each.
fn height(state: &QuickPanelState, fit: Fit, above: Pixels, cx: &App) -> Pixels {
    let grown = (above + px(AROUND_ABOVE) - px(COMPACT_HEIGHT)).max(px(0.));
    if state.phase().is_expanded() {
        let most = if fit.asking && state.answer().asks {
            ASKING_HEIGHT
        } else {
            EXPANDED_HEIGHT
        };
        return fit.natural.clamp(px(COMPACT_HEIGHT), px(most) + grown);
    }
    let fitted = above + px(AROUND_ABOVE);
    let mut height = COMPACT_HEIGHT;
    if !state.attachments().is_empty() {
        height += ATTACHMENTS_HEIGHT;
    }
    if state.attachment_problem().is_some() {
        height += ERROR_HEIGHT;
    }
    if state.error(cx).is_some() {
        height += ERROR_HEIGHT;
    }
    if state.needs_setup(cx) {
        height += ERROR_HEIGHT;
    }
    px(height).max(fitted)
}

#[cfg(test)]
pub(crate) mod tests;
