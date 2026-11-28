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
use ensemblr_ui::refresh::Refresh;
use ensemblr_ui::status_mark::{Shape, Tone, mark};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, RenderOnce, SharedString, Styled as _, Subscription, Window, div,
    px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, IconName, h_flex, v_flex};

use super::composer::{ABOVE, SIDE};
use crate::command::chat::Recover;
use crate::command::settings::OpenSettingsPane;
use crate::model::chat::failure::{Recovery, start_recoveries};
use crate::model::chat::timeline::Row;
use crate::model::layout::TIMELINE_MAX;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::toast;
use crate::strings::chat::problems as words;
use crate::strings::chat::timeline::recovery as recovery_label;

/// The block of `timeline`'s Session, to draw where its Harness didn't
/// start or resume; it draws nothing otherwise.
pub(crate) fn block(timeline: Entity<SessionTimeline>) -> StartBlock {
    StartBlock { timeline }
}

/// The block's place: it finds or makes the view that keeps its state.
#[derive(IntoElement)]
pub(crate) struct StartBlock {
    timeline: Entity<SessionTimeline>,
}

impl RenderOnce for StartBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let timeline = self.timeline;
        window.use_keyed_state(("start-problem", timeline.entity_id()), cx, move |_, cx| {
            StartProblem::new(timeline, cx)
        })
    }
}

/// The block's view.
pub(crate) struct StartProblem {
    timeline: Entity<SessionTimeline>,
    /// Whether the Details disclosure is open.
    details: bool,
    _watch: Subscription,
}

impl StartProblem {
    /// The block of `timeline`.
    fn new(timeline: Entity<SessionTimeline>, cx: &mut Context<'_, Self>) -> Self {
        let watch = cx.observe(&timeline, |_, _, cx| cx.notify());
        Self {
            timeline,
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

/// The turn and text of the last prompt typed into `timeline`'s Session,
/// which Retry sends again and New Session carries over.
fn last_prompt(timeline: &SessionTimeline) -> Option<(u32, Message)> {
    let turn = timeline.rows().iter().rev().find_map(|row| match row {
        Row::Entry(entry) => match &entry.entry.kind {
            EntryKind::UserPrompt { steered: false, .. } => Some(entry.entry.turn),
            _ => None,
        },
        _ => None,
    })?;
    timeline.prompt(turn).map(|message| (turn, message))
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
        || words::NEVER_ANSWERED.to_owned(),
        |at| words::last_answered(&crate::strings::review::ago(at, now)),
    )
}

impl Render for StartProblem {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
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
        let prompt = last_prompt(held);
        let answered = answered_line(held, now);
        let card = self.card(&summary, &problem, answered, prompt.as_ref(), window, cx);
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
    /// The card: mark and sentence, the lines under it, the disclosure and
    /// the buttons.
    fn card(
        &self,
        summary: &SessionSummary,
        problem: &SessionProblem,
        answered: String,
        prompt: Option<&(u32, Message)>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let kind = problem.kind;
        let detail = problem.detail.clone();
        let this = cx.entity();
        ensemblr_ui::parts::attention_card(cx)
            .child(
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(div().pt_1().child(mark(Shape::Failed, Tone::Failed, cx)))
                    .child(
                        v_flex()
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
                                    .child(words::start_next(kind)),
                            )
                            .child(
                                div()
                                    .text_small()
                                    .text_color(theme.muted_foreground)
                                    .child(answered),
                            ),
                    ),
            )
            .when_some(detail, |card, detail| {
                let open = self.details;
                let this = this.clone();
                let lines: Vec<String> = detail.text.lines().map(str::to_owned).collect();
                card.child(
                    h_flex().child(
                        Button::new("start-problem-details")
                            .ghost()
                            .dense()
                            .label(words::DETAILS)
                            .icon(if open {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .on_click(move |_, _, cx| this.update(cx, Self::toggle_details)),
                    ),
                )
                .when(open, |card| {
                    card.child(ensemblr_ui::commands::output_box(
                        "start-problem-output",
                        lines,
                        "",
                        cx,
                    ))
                    .when_some(detail.http_status, |card, status| {
                        card.child(
                            div()
                                .text_small()
                                .text_color(theme.muted_foreground)
                                .child(words::http_status(status)),
                        )
                    })
                })
            })
            .child(self.buttons(summary, kind, prompt, window, cx))
            .into_any_element()
    }

    /// The recoveries of `kind`, the first primary; Sign in is the
    /// Harness's own Setup fix, in place, when it has one.
    fn buttons(
        &self,
        summary: &SessionSummary,
        kind: ProblemKind,
        prompt: Option<&(u32, Message)>,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let starting = matches!(summary.state, SessionState::Starting);
        let turn = prompt.map(|(turn, _)| *turn);
        let recoveries = start_recoveries(kind)
            .iter()
            .copied()
            .filter(|recovery| *recovery != Recovery::Retry || turn.is_some());
        let mut row = h_flex().flex_wrap().items_start().gap_2();
        for (index, recovery) in recoveries.enumerate() {
            let primary = index == 0;
            let button = if recovery == Recovery::SignIn {
                crate::ui::setup::sign_in_again(summary.harness, cx)
                    .unwrap_or_else(|| self.button(recovery, primary, starting, summary, prompt))
            } else {
                self.button(recovery, primary, starting, summary, prompt)
            };
            row = row.child(button);
        }
        row.into_any_element()
    }

    /// One recovery's button.
    fn button(
        &self,
        recovery: Recovery,
        primary: bool,
        starting: bool,
        summary: &SessionSummary,
        prompt: Option<&(u32, Message)>,
    ) -> AnyElement {
        let id = SharedString::from(format!("start-problem-{}", recovery.id()));
        let label = recovery_label(recovery);
        let act = acting(
            recovery,
            summary.clone(),
            prompt.cloned(),
            self.timeline.clone(),
        );
        if recovery == Recovery::Retry {
            return Refresh::new(id, starting)
                .map(move |button| {
                    let button = button.dense().label(label);
                    if primary {
                        button.primary()
                    } else {
                        button.outline()
                    }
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
/// prompt is `prompt`.
fn acting(
    recovery: Recovery,
    summary: SessionSummary,
    prompt: Option<(u32, Message)>,
    timeline: Entity<SessionTimeline>,
) -> impl Fn(&mut Window, &mut App) + 'static {
    move |window, cx| {
        if let Some(pane) = pane_of(recovery) {
            window.dispatch_action(Box::new(OpenSettingsPane { pane }), cx);
            return;
        }
        match recovery {
            Recovery::Retry => {
                if let Some((turn, _)) = &prompt {
                    let recover = Recover {
                        recovery,
                        turn: *turn,
                        echo: None,
                    };
                    window.dispatch_action(Box::new(recover), cx);
                }
            }
            Recovery::NewSession => new_session(&summary, prompt.as_ref(), cx),
            Recovery::CopyPath => copy_path(&summary, &timeline, window, cx),
            _ => {}
        }
    }
}

/// Opens a new Session's draft on `summary`'s model with the failed
/// prompt in it.
fn new_session(summary: &SessionSummary, prompt: Option<&(u32, Message)>, cx: &mut App) {
    let Some(app) = crate::ui::chat::timeline::row::app(cx) else {
        return;
    };
    let message = prompt
        .map(|(_, message)| message.clone())
        .unwrap_or_default();
    let (workspace, pick) = (summary.workspace, (summary.model.clone(), summary.thinking));
    app.update(cx, |app, cx| {
        app.open_new_session_draft(workspace, message, pick);
        cx.notify();
    });
}

/// Copies the working directory the Harness couldn't use.
fn copy_path(
    summary: &SessionSummary,
    _timeline: &Entity<SessionTimeline>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(app) = crate::ui::chat::timeline::row::app(cx) else {
        return;
    };
    let path = app
        .read(cx)
        .model(summary.workspace)
        .and_then(|model| model.read(cx).detail().map(|detail| detail.path.clone()));
    if let Some(path) = path {
        toast::copy(window.window_handle(), path.display().to_string(), cx);
    }
}
