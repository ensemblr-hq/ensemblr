//! The Quick panel: a box to ask Claude in, near the top of the screen. It
//! grows to show the answer as it streams in, and pops the Chat out into the
//! Main window. Esc closes it; the Chat goes on in the sidebar. Files
//! dropped on it, or files and pictures pasted into it, go with the next
//! question. The user's send key says which Enter asks, as in the Main
//! window's composer.

use gpui::layer_shell::{Anchor, KeyboardInteractivity, Layer};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, EventEmitter, ExternalPaths, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Pixels, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, WindowBackgroundAppearance,
    div, px, size,
};
use gpui_component::button::Button;
use gpui_component::input::{Enter, Paste, Textarea, TextareaState};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::spinner::Spinner;
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::quick::Phase;
use crate::state::app::AppState;
use crate::state::quick::{Asked, QuickPanelState};
use crate::state::shortcuts::{self, send_key};
use crate::ui::attachments::{ChipAction, attachment_chip};
use crate::ui::overlay::{self, Fallback, Overlay};
use crate::ui::parts::{brand, brand_mark, muted};
use crate::ui::paste::PasteCatcher;
use crate::ui::task_view::CHAT_TEXT_SIZE;
use crate::ui::window_frame;

/// How far the mark sits below the top of the field, so it centres on the
/// field's first line of text.
const MARK_TOP: f32 = 6.;

/// The mark's size, and the gap between it and the field: how far the
/// Attachments sit in, to line up with the text.
const MARK_SIZE: f32 = 24.;
const MARK_GAP: f32 = 8.;

/// The panel's width.
pub(crate) const WIDTH: f32 = 680.;

/// Its height before anything is asked: just the box.
pub(crate) const COMPACT_HEIGHT: f32 = 76.;

/// Its height once it shows an answer.
pub(crate) const EXPANDED_HEIGHT: f32 = 420.;

/// How much it grows before anything is asked, to say why a question didn't
/// go out, or why an Attachment was turned away.
const ERROR_HEIGHT: f32 = 24.;

/// How much it grows for the row of Attachments: a chip and the gap above
/// it.
pub(crate) const ATTACHMENTS_HEIGHT: f32 = 32.;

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
    /// Turns files and pictures pasted into the box into Attachments.
    paste: PasteCatcher,
    /// The height the window was last given.
    height: Pixels,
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
        // Every Enter the panel doesn't take adds a new line.
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Ask Claude anything…")
                .submit_on_enter(false)
        });
        let mut subscriptions = vec![
            cx.observe_in(&state, window, |this, state, window, cx| {
                let height = height(state.read(cx), cx);
                if height != this.height {
                    this.height = height;
                    window.resize(size(px(WIDTH), height));
                }
                cx.notify();
            }),
            // The box clears once the question is in the Chat, so one that
            // didn't go out is still there to send again.
            cx.subscribe_in(&state, window, |this, _, _: &Asked, window, cx| {
                this.composer
                    .update(cx, |composer, cx| composer.set_value("", window, cx));
            }),
        ];
        if let Some(shortcuts) = shortcuts::shortcuts(cx) {
            subscriptions.push(cx.observe(&shortcuts, |_, _, cx| cx.notify()));
        }
        composer.update(cx, |composer, cx| composer.focus(window, cx));
        let pasted_into = state.clone();
        let paste = PasteCatcher::new(composer.clone(), move |pasted, cx| {
            pasted_into.update(cx, |state, cx| state.take_in(pasted, cx));
        });
        Self {
            state,
            composer,
            paste,
            height: px(COMPACT_HEIGHT),
            _subscriptions: subscriptions,
        }
    }

    /// The panel's view model.
    #[cfg(test)]
    pub(crate) const fn state(&self) -> &Entity<QuickPanelState> {
        &self.state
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
                .gap_1p5()
                .pl(px(MARK_SIZE + MARK_GAP))
                .overflow_x_scroll()
                .children(chips)
                .into_any_element(),
        )
    }
}

/// A line in the danger colour under the box.
fn problem_line(problem: String, cx: &App) -> impl IntoElement {
    div().text_xs().text_color(cx.theme().danger).child(problem)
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
        let turned_away = state.attachment_problem().map(str::to_owned);
        let attachments = self.attachments(cx);
        let paste = self.paste.clone();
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
            .capture_action(move |_: &Paste, window, cx| paste.catch(window, cx))
            .capture_action(cx.listener(Self::on_enter))
            .drag_over::<ExternalPaths>(|style, _, _, _| style.border_color(brand()))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                let paths = paths.paths().to_vec();
                this.state
                    .update(cx, |state, cx| state.add_attachments(paths, cx));
            }))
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
                    .gap(px(MARK_GAP))
                    .items_start()
                    .child(div().pt(px(MARK_TOP)).child(brand_mark(px(MARK_SIZE))))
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
            .children(attachments)
            .children(turned_away.map(|problem| problem_line(problem, cx)))
            .children(idle_error.map(|error| problem_line(error, cx)))
            .when(expanded, |panel| {
                panel
                    .child(div().h(px(1.)).w_full().bg(cx.theme().border))
                    .child(self.answer(cx))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(send_key(cx).quick_panel_hint()),
                    )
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

/// The panel's height for what `state` shows: an answer, or the box with
/// the Attachments, why one was turned away and why a question didn't go
/// out, each where there is one.
fn height(state: &QuickPanelState, cx: &App) -> Pixels {
    if state.phase().is_expanded() {
        return px(EXPANDED_HEIGHT);
    }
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
    px(height)
}
