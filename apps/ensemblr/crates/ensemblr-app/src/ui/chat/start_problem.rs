//! The start block (phase 23): what a Session whose Harness didn't start or
//! resume shows at the end of its timeline, above the composer. Drawn like
//! a failure row inside the attention card: the failed mark, one sentence
//! for the cause, a second saying when the Session last answered, the
//! Details disclosure and the recoveries. It stays until the Harness
//! starts; the composer below keeps the draft, and sending tries again.

use ensemblr_client::{ProblemKind, SessionProblem, SessionState, SessionSummary};
use ensemblr_core::message::Message;
use ensemblr_core::setup::SettingsPane;
use ensemblr_core::timeline::EntryKind;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::status_mark::{Shape, Tone, mark};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, RenderOnce, SharedString, Styled as _, Subscription, WeakEntity,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::composer::{ABOVE, SIDE};
use crate::command::chat::Recover;
use crate::command::settings::OpenSettingsPane;
use crate::model::chat::TabKey;
use crate::model::chat::echo::EchoState;
use crate::model::chat::failure::{Recovery, start_recoveries};
use crate::model::chat::timeline::Row;
use crate::model::layout::TIMELINE_MAX;
use crate::state::app::AppState;
use crate::state::chat::timeline::SessionTimeline;
use crate::strings::chat::problems as words;
use crate::strings::chat::timeline::recovery as recovery_label;
use crate::ui::chat::view::{ChatTabsView, send_recover};

/// The block of `timeline`'s Session, shown in `chat`, to draw where its
/// Harness didn't start or resume; it draws nothing otherwise.
pub(crate) fn block(
    timeline: Entity<SessionTimeline>,
    chat: WeakEntity<ChatTabsView>,
) -> StartBlock {
    StartBlock { timeline, chat }
}

/// The block's place: it finds or makes the view that keeps its state.
#[derive(IntoElement)]
pub(crate) struct StartBlock {
    timeline: Entity<SessionTimeline>,
    chat: WeakEntity<ChatTabsView>,
}

impl RenderOnce for StartBlock {
    /// Finds or makes the block's view, keyed by its timeline.
    ///
    /// Takes the window and the app; returns the view's element.
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (timeline, chat) = (self.timeline, self.chat);
        window.use_keyed_state(("start-problem", timeline.entity_id()), cx, move |_, cx| {
            StartProblem::new(timeline, chat, cx)
        })
    }
}

/// The block's view.
pub(crate) struct StartProblem {
    timeline: Entity<SessionTimeline>,
    /// The chat tabs showing it, which its Retry asks to send again.
    chat: WeakEntity<ChatTabsView>,
    /// Whether the Details disclosure is open.
    details: bool,
    _watch: Subscription,
}

impl StartProblem {
    /// The block of `timeline`, shown in `chat`.
    fn new(
        timeline: Entity<SessionTimeline>,
        chat: WeakEntity<ChatTabsView>,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let watch = cx.observe(&timeline, |_, _, cx| cx.notify());
        Self {
            timeline,
            chat,
            details: false,
            _watch: watch,
        }
    }

    /// Opens or folds the Details.
    fn toggle_details(&mut self, cx: &mut Context<'_, Self>) {
        self.details = !self.details;
        cx.notify();
    }
}

/// The prompt the Session's tab failed to send, the newest one: its
/// echo's id and text. Retry sends it again, and New Session carries it
/// over. None when no send failed (the Session was opened, or restarted,
/// with nothing sent).
fn failed_send(timeline: &SessionTimeline, cx: &App) -> Option<(u64, Message)> {
    let app = crate::ui::chat::timeline::row::app(cx)?;
    let state = app.read(cx);
    state
        .chat()
        .echoes_of(TabKey::Session(timeline.session()))
        .iter()
        .rev()
        .find(|echo| matches!(echo.state, EchoState::Failed(_)))
        .map(|echo| (echo.id, echo.message.clone()))
}

/// When the Session last answered, in milliseconds since the Unix epoch.
fn last_answer(timeline: &SessionTimeline) -> Option<i64> {
    timeline.rows().iter().rev().find_map(|row| match row {
        Row::Entry(entry) => match &entry.entry.kind {
            EntryKind::Text { .. } => Some(entry.entry.at),
            _ => None,
        },
        _ => None,
    })
}

/// The pane a recovery that opens Settings goes to.
const fn pane_of(recovery: Recovery) -> Option<SettingsPane> {
    match recovery {
        Recovery::OpenSetup | Recovery::SignIn => Some(SettingsPane::Harnesses),
        Recovery::OpenDiagnostics => Some(SettingsPane::Diagnostics),
        _ => None,
    }
}

/// What the block's second sentence says.
fn answered_line(timeline: &SessionTimeline, now: i64) -> String {
    last_answer(timeline).map_or_else(
        || words::NEVER_ANSWERED.to_string(),
        |at| words::last_answered(&crate::strings::review::ago(at, now)),
    )
}

impl Render for StartProblem {
    /// Draws the card in the timeline's column, or nothing while the
    /// Session has no start problem.
    ///
    /// Takes the window and the view's context; returns the element.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let held = self.timeline.read(cx);
        let stored = || {
            crate::ui::chat::timeline::row::app(cx)
                .and_then(|app| app.read(cx).store().sessions.get(&held.session()).cloned())
        };
        let Some(summary) = held.summary().cloned().or_else(stored) else {
            return gpui::Empty.into_any_element();
        };
        let Some(problem) = summary.problem.clone() else {
            return gpui::Empty.into_any_element();
        };
        let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
        let prompt = failed_send(held, cx);
        let answered = answered_line(held, now);
        let card = self.card(&summary, &problem, answered, prompt.as_ref(), cx);
        v_flex()
            .id("start-problem")
            .debug_selector(|| "start-problem".to_owned())
            .flex_none()
            .w_full()
            .items_center()
            .child(
                div()
                    .w_full()
                    .max_w(px(TIMELINE_MAX + 2. * SIDE))
                    .px(px(SIDE))
                    .pb(px(ABOVE))
                    .child(card),
            )
            .into_any_element()
    }
}

impl StartProblem {
    /// The card of `problem` in the Session `summary` describes: mark and
    /// sentence, the lines under it (`answered` says when it was last
    /// answered), the disclosure and the buttons, which may send `prompt`
    /// again. Draws through `cx` and returns it.
    fn card(
        &self,
        summary: &SessionSummary,
        problem: &SessionProblem,
        answered: String,
        prompt: Option<&(u64, Message)>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let kind = problem.kind;
        let detail = problem.detail.clone();
        let room_above_buttons = if detail.is_none() { px(8.) } else { px(0.) };
        let this = cx.entity();
        let text = v_flex()
            .min_w_0()
            .flex_1()
            .gap_1()
            .child(
                div()
                    .text_body()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.foreground)
                    .child(words::start_sentence(kind, summary.harness)),
            )
            .child(
                div()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(words::start_next(kind, prompt.is_some())),
            )
            .child(
                div()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(answered),
            )
            .when_some(detail, |text, detail| {
                let open = self.details;
                let this = this.clone();
                let lines: Vec<String> = detail.text.lines().map(str::to_owned).collect();
                text.child(
                    h_flex().child(
                        ensemblr_ui::settings_parts::disclosure(
                            "start-problem-details",
                            open,
                            words::DETAILS,
                            cx,
                        )
                        .on_click(move |_, _, cx| this.update(cx, Self::toggle_details)),
                    ),
                )
                .when(open, |text| {
                    text.child(ensemblr_ui::commands::output_box(
                        "start-problem-output",
                        lines,
                        "",
                        cx,
                    ))
                    .when_some(detail.http_status, |text, status| {
                        text.child(
                            div()
                                .text_small()
                                .text_color(theme.muted_foreground)
                                .child(ensemblr_ui::failures::http_status(status)),
                        )
                    })
                })
            })
            .child(
                div()
                    .pt(room_above_buttons)
                    .child(self.buttons(summary, kind, prompt, cx)),
            );
        let dark = theme.is_dark();
        ensemblr_ui::parts::attention_card(cx)
            .when(dark, |card| card.border_color(theme.input))
            .child(
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(div().pt_1().child(mark(Shape::Failed, Tone::Failed, cx)))
                    .child(text),
            )
            .into_any_element()
    }

    /// The recoveries of `kind`, the first primary; Sign in is the
    /// Harness's own Setup fix, in place, when it has one.
    fn buttons(
        &self,
        summary: &SessionSummary,
        kind: ProblemKind,
        prompt: Option<&(u64, Message)>,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let starting = matches!(summary.state, SessionState::Starting);
        let paused = super::timeline::row::app(cx)
            .is_some_and(|app| app.read(cx).update_restart_pending(cx));
        let recoveries = start_recoveries(kind)
            .iter()
            .copied()
            .filter(|recovery| *recovery != Recovery::Retry || prompt.is_some());
        let mut row = h_flex().flex_wrap().items_start().gap_2();
        let mut offset = false;
        for (index, recovery) in recoveries.enumerate() {
            let primary = index == 0;
            let sign_in = (recovery == Recovery::SignIn)
                .then(
                    || match crate::ui::setup::environment_elsewhere(summary.workspace, cx) {
                        Some(environment) => {
                            crate::ui::setup::sign_in_on(summary.harness, &environment, cx)
                        }
                        None => crate::ui::setup::sign_in_again_as(summary.harness, primary, cx),
                    },
                )
                .flatten();
            offset |= sign_in.is_some();
            row = row.child(match sign_in {
                Some(controls) => controls,
                None => div()
                    .when(offset, gpui::Styled::pt_0p5)
                    .child(self.button(recovery, primary, starting, paused, summary, prompt))
                    .into_any_element(),
            });
        }
        row.into_any_element()
    }

    /// One recovery's button.
    fn button(
        &self,
        recovery: Recovery,
        primary: bool,
        starting: bool,
        paused: bool,
        summary: &SessionSummary,
        prompt: Option<&(u64, Message)>,
    ) -> AnyElement {
        let id = SharedString::from(format!("start-problem-{}", recovery.id()));
        let label = recovery_label(recovery);
        let act = acting(
            recovery,
            summary.clone(),
            prompt.cloned(),
            self.chat.clone(),
        );
        if recovery == Recovery::Retry {
            let busy = starting.then(|| SharedString::from(words::STARTING));
            return ensemblr_ui::parts::retry(id, label, busy, primary)
                .when(paused, |button| {
                    button
                        .disabled(true)
                        .tip(ensemblr_ui::updates::send_paused_label())
                })
                .on_click(move |_, window, cx| act(window, cx))
                .into_any_element();
        }
        let button = Button::new(id).dense().label(label);
        let button = if primary {
            button.primary()
        } else {
            button.outline()
        };
        button
            .on_click(move |_, window, cx| act(window, cx))
            .into_any_element()
    }
}

/// What clicking `recovery` does, for the Session `summary` whose last
/// prompt is `prompt`, shown in `chat`.
fn acting(
    recovery: Recovery,
    summary: SessionSummary,
    prompt: Option<(u64, Message)>,
    chat: WeakEntity<ChatTabsView>,
) -> impl Fn(&mut Window, &mut App) + 'static {
    move |window, cx| {
        if let Some(pane) = pane_of(recovery) {
            window.dispatch_action(Box::new(OpenSettingsPane { pane }), cx);
            return;
        }
        match recovery {
            Recovery::Retry => {
                if let Some((echo, _)) = &prompt {
                    let recover = Recover {
                        recovery,
                        turn: 0,
                        echo: Some(*echo),
                    };
                    send_recover(Some(&chat), recover, window, cx);
                }
            }
            Recovery::NewSession => {
                if let Some(app) = crate::ui::chat::timeline::row::app(cx) {
                    let prompt = prompt.as_ref().map(|(_, message)| message.clone());
                    new_session(&app, &summary, prompt, cx);
                }
            }
            _ => {}
        }
    }
}

/// Opens a new Session's draft in `app`, through `cx`, on `summary`'s model
/// and Thinking level with `prompt`, the failed one, in it.
pub(super) fn new_session(
    app: &Entity<AppState>,
    summary: &SessionSummary,
    prompt: Option<Message>,
    cx: &mut App,
) {
    let (workspace, pick) = (summary.workspace, (summary.model.clone(), summary.thinking));
    app.update(cx, |app, cx| {
        app.chat_mut()
            .open_new_session_draft(workspace, prompt.unwrap_or_default(), pick);
        cx.notify();
    });
}
