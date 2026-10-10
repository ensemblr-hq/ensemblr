//! The Quick panel: a box to ask Claude in, near the top of the screen. It
//! grows to show the answer as it streams in, and Claude's Questions for the
//! user to answer, and pops the Chat out into the Main window. Esc closes
//! it, unless the Questions have the keyboard; the Chat goes on in the
//! sidebar.

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Render,
    Styled as _, Subscription, Window, WindowBackgroundAppearance, div, px, size,
};
use gpui_component::button::Button;
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::spinner::Spinner;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::quick::Phase;
use crate::state::app::AppState;
use crate::state::quick::{Asked, QuickPanelState};
use crate::ui::overlay::{self, Fallback, Overlay};
use crate::ui::parts::{brand_mark, muted};
use crate::ui::question::{Placement, QuestionCard};
use crate::ui::task_view::CHAT_TEXT_SIZE;
use crate::ui::window_frame;

/// How far the mark sits below the top of the field, so it centres on the
/// field's first line of text.
const MARK_TOP: f32 = 6.;

/// The panel's width.
pub(crate) const WIDTH: f32 = 680.;

/// Its height before anything is asked: just the box.
pub(crate) const COMPACT_HEIGHT: f32 = 76.;

/// Its height once it shows an answer.
pub(crate) const EXPANDED_HEIGHT: f32 = 420.;

/// The most it grows to while Claude's Questions wait under the answer.
pub(crate) const ASKING_HEIGHT: f32 = 640.;

/// What it needs around Claude's Questions: the box, the answer above them,
/// and the space between.
const AROUND_QUESTIONS: f32 = 170.;

/// How much it grows before anything is asked, to say why a question didn't
/// go out.
const ERROR_HEIGHT: f32 = 24.;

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

/// The user asked to see the Chat in the Main window. The panel has already
/// selected it there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PopOut;

/// The Quick panel's root view.
pub(crate) struct QuickPanel {
    state: Entity<QuickPanelState>,
    composer: Entity<TextareaState>,
    /// Claude's Questions, once there is a Chat to ask them.
    questions: Option<Entity<QuestionCard>>,
    /// The height the window was last given.
    height: Pixels,
    /// Keeps the panel as tall as the card.
    watching_card: Option<Subscription>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PopOut> for QuickPanel {}

impl QuickPanel {
    /// Where and how the panel floats.
    pub(crate) fn overlay(cx: &App) -> Overlay {
        Overlay {
            namespace: NAMESPACE,
            layer: Layer::Overlay,
            anchor: Anchor::TOP,
            top: overlay::below_top(cx, TOP_FRACTION, px(TOP_FALLBACK)),
            size: size(px(WIDTH), px(COMPACT_HEIGHT)),
            keyboard: KeyboardInteractivity::Exclusive,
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
        let state = cx.new(|_| QuickPanelState::new(app));
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Ask Claude anything…")
                .submit_on_enter(true)
        });
        let subscriptions = vec![
            cx.observe_in(&state, window, |this, _, window, cx| {
                this.follow_chat(window, cx);
                this.fit(window, cx);
            }),
            // The box clears once the question is in the Chat, so one that
            // didn't go out is still there to send again.
            cx.subscribe_in(&state, window, |this, _, _: &Asked, window, cx| {
                this.composer
                    .update(cx, |composer, cx| composer.set_value("", window, cx));
            }),
            cx.subscribe_in(&composer, window, |this, _, event: &InputEvent, _, cx| {
                if let InputEvent::PressEnter { shift: false, .. } = event {
                    this.submit(cx);
                }
            }),
        ];
        composer.update(cx, |composer, cx| composer.focus(window, cx));
        Self {
            state,
            composer,
            questions: None,
            height: px(COMPACT_HEIGHT),
            watching_card: None,
            _subscriptions: subscriptions,
        }
    }

    /// The panel's view model.
    #[cfg(test)]
    pub(crate) const fn state(&self) -> &Entity<QuickPanelState> {
        &self.state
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
        let card = self.asking(cx).map(|card| card.read(cx).height());
        let height = height(self.state.read(cx), card, cx);
        if height != self.height {
            self.height = height;
            window.resize(size(px(WIDTH), height));
        }
        cx.notify();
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
        v_flex()
            .id("quick-answer")
            .flex_1()
            .min_h_0()
            .gap_2()
            .px_1()
            .overflow_y_scrollbar()
            .children(state.question().map(|question| {
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(question.to_owned())
            }))
            .when(!answer.text.is_empty(), |column| {
                column.child(
                    div()
                        .text_size(px(CHAT_TEXT_SIZE))
                        .child(TextView::markdown("quick-answer-text", answer.text.clone())),
                )
            })
            .when(thinking || answer.streaming, |column| {
                column.child(
                    h_flex()
                        .gap_2()
                        .child(Spinner::new().xsmall().color(cx.theme().muted_foreground))
                        .when(answer.text.is_empty(), |row| {
                            row.child(muted("Claude is thinking…", cx))
                        }),
                )
            })
            .when(answer.tools > 0, |column| {
                let tools = match answer.tools {
                    1 => "Used 1 tool.".to_owned(),
                    count => format!("Used {count} tools."),
                };
                column.child(muted(tools, cx))
            })
            .children(answer.notice.clone().map(|notice| muted(notice, cx)))
            .when(answer.needs_permission, |column| {
                column.child(
                    h_flex()
                        .gap_2()
                        .p_2()
                        .rounded_lg()
                        .bg(cx.theme().warning.opacity(0.12))
                        .child(Icon::new(IconName::TriangleAlert).text_color(cx.theme().warning))
                        .child(div().flex_1().text_sm().child(
                            "Claude needs permission to go on. Answer it in the Main window.",
                        ))
                        .child(pop_out_button("quick-pop-out-permission", cx)),
                )
            })
            .children(state.error(cx).map(|error| {
                h_flex()
                    .gap_2()
                    .text_sm()
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleAlert).small())
                    .child(error.to_owned())
            }))
            // Claude's Questions come under the answer and scroll with it
            // when the panel can't grow enough to show both.
            .children(self.asking(cx))
            .into_any_element()
    }
}

impl Render for QuickPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let has_chat = state.chat_id(cx).is_some();
        let expanded = state.phase().is_expanded();
        // Before anything is asked, a failure shows under the box.
        let idle_error = (!expanded)
            .then(|| state.error(cx).map(str::to_owned))
            .flatten();
        let asking = self.asking(cx).is_some();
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
            // Esc closes the panel even over Claude's Questions: they keep
            // waiting, and the tray says so.
            .capture_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    window.remove_window();
                }
            }))
            .child(
                // The mark lines up with the text's first line, not with the
                // middle of the taller field, and sits close to the text.
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(div().pt(px(MARK_TOP)).child(brand_mark(px(24.))))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Textarea::new(&self.composer).appearance(false).h(px(44.))),
                    )
                    .when(has_chat, |row| {
                        row.child(pop_out_button("quick-pop-out", cx))
                    }),
            )
            .children(
                idle_error.map(|error| div().text_xs().text_color(cx.theme().danger).child(error)),
            )
            .when(expanded, |panel| {
                panel
                    .child(div().h(px(1.)).w_full().bg(cx.theme().border))
                    .child(self.answer(cx))
                    .when(!asking, |panel| {
                        panel.child(
                            div()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .child("Enter asks · Esc closes"),
                        )
                    })
            })
    }
}

fn pop_out_button(id: &'static str, cx: &Context<'_, QuickPanel>) -> impl IntoElement {
    Button::new(id)
        .small()
        .outline()
        .icon(IconName::ExternalLink)
        .label("Pop out")
        .on_click(cx.listener(|this, _, _, cx| this.pop_out(cx)))
}

/// The panel's height for what `state` shows: the box, the box and why a
/// question didn't go out, an answer, or an answer and the card of Claude's
/// Questions, `card` tall, up to [`ASKING_HEIGHT`].
fn height(state: &QuickPanelState, card: Option<Pixels>, cx: &App) -> Pixels {
    let asking = card.filter(|_| state.phase().is_expanded() && state.answer().asks);
    if let Some(card) = asking {
        (card + px(AROUND_QUESTIONS)).clamp(px(EXPANDED_HEIGHT), px(ASKING_HEIGHT))
    } else if state.phase().is_expanded() {
        px(EXPANDED_HEIGHT)
    } else if state.error(cx).is_some() {
        px(COMPACT_HEIGHT + ERROR_HEIGHT)
    } else {
        px(COMPACT_HEIGHT)
    }
}
