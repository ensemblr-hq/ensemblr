//! The Run history under the editor.

use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use super::AutomationView;
use crate::model::automations::{RUN_STATES, RunRow, Tone, run_rows, state_label};
use crate::state::app::AppState;
use crate::ui::keyboard::Reach as _;
use crate::ui::parts::{brand, muted, now_ms};
use crate::ui::settings::parts::section;
use crate::words::{msg, tr, tr_with};
use ensemblr_lang::Msg;

/// What the history says before there is a Run.
const NO_RUNS: Msg = msg("automations-history-no-runs");

/// What the history says when the daemon didn't give its Runs.
const RUNS_FAILED: Msg = msg("automations-history-runs-failed");

/// What the history says while the Automation isn't saved.
const NOT_SAVED: Msg = msg("automations-history-not-saved");

impl AutomationView {
    /// The Runs of the open Automation, newest first. A click opens the
    /// Task a Run is, unless it was deleted.
    pub(super) fn history(&self, cx: &Context<'_, Self>) -> AnyElement {
        let body = match self.model.read(cx).id() {
            None => muted(NOT_SAVED, cx).into_any_element(),
            Some(id) => {
                let app = self.app.read(cx);
                if app.automations().has_runs(id) {
                    let rows = run_rows(app.automations().runs(id), app.tasks(), now_ms(cx));
                    if rows.is_empty() {
                        muted(NO_RUNS, cx).into_any_element()
                    } else {
                        v_flex()
                            .gap_1()
                            .children(
                                rows.into_iter()
                                    .enumerate()
                                    .map(|(index, row)| self.run_row(index, row, cx)),
                            )
                            .into_any_element()
                    }
                } else if app.automations().runs_failed(id) {
                    self.runs_failed(cx)
                } else {
                    h_flex()
                        .justify_center()
                        .p_4()
                        .child(ensemblr_ui::status_mark::spinner(
                            14.,
                            cx.theme().muted_foreground,
                        ))
                        .into_any_element()
                }
            }
        };
        section(
            tr("automations-history-title"),
            Some(tr("automations-history-line")),
            body,
            cx,
        )
        .into_any_element()
    }

    /// What the history shows when its Runs couldn't be read, with the way to
    /// try again.
    fn runs_failed(&self, cx: &Context<'_, Self>) -> AnyElement {
        let app = self.app.clone();
        h_flex()
            .gap_3()
            .child(muted(RUNS_FAILED, cx))
            .child(
                Button::new("retry-runs")
                    .dense()
                    .outline()
                    .label(tr("automations-history-try-again"))
                    .on_click(move |_, _, cx| {
                        app.update(cx, AppState::reload_runs);
                    }),
            )
            .into_any_element()
    }

    /// The history's row `index` for `row`, drawn through `cx`. A click opens
    /// the Run's Task. A deleted Run has nothing to open: it takes no pointer,
    /// hover or click.
    fn run_row(&self, index: usize, row: RunRow, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.clone();
        let task = row.task;
        let deleted = task.is_none();
        let title_color = if deleted {
            cx.theme().muted_foreground
        } else {
            cx.theme().foreground
        };
        let line = h_flex()
            .id(("run", index))
            .reachable()
            .h(px(40.))
            .gap_3()
            .px_2()
            .rounded_md()
            .child(state_column(index, row.state, row.tone, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .debug_selector(move || format!("run-title-{index}"))
                    .text_body()
                    .text_color(title_color)
                    .font_weight(FontWeight::MEDIUM)
                    .child(row.title),
            )
            .child(
                div()
                    .flex_none()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(tr_with(
                        "automations-history-cause-started",
                        &[("cause", row.cause.into()), ("started", row.started.into())],
                    )),
            );
        if deleted {
            return line.into_any_element();
        }
        line.cursor_pointer()
            .hover(|style| style.bg(Fill::Quiet.color(cx)))
            .on_click(move |_, _, cx| {
                model.update(cx, |model, cx| model.open_run(task, cx));
            })
            .into_any_element()
    }
}

/// The state column of the history's row `index`: the tag of `state`,
/// coloured for `tone`.
///
/// Every state's tag is laid out in it, none shown and none with a height, so
/// the column is as wide as the widest one in the language on screen. The
/// titles beside it then start in one place, whichever states the history
/// shows, and stay there when a Run's state changes.
fn state_column(index: usize, state: &'static str, tone: Tone, cx: &App) -> impl IntoElement {
    let widths = RUN_STATES.map(|other| {
        div()
            .h(px(0.))
            .overflow_hidden()
            .invisible()
            .child(state_tag(state_label(other), tone, cx))
    });
    v_flex().flex_none().items_start().children(widths).child(
        div()
            .debug_selector(move || format!("run-state-{index}"))
            .child(state_tag(state, tone, cx)),
    )
}

/// How a Run is going, as a small tag saying `state`, coloured for `tone`.
fn state_tag(state: &'static str, tone: Tone, cx: &App) -> Tag {
    let accent = brand(cx);
    let tag = match tone {
        Tone::Good => Tag::success().outline(),
        Tone::Bad => Tag::danger().outline(),
        Tone::Working => Tag::info().outline(),
        Tone::Attention => Tag::custom(accent.opacity(0.14), accent, accent.opacity(0.4)),
        Tone::Neutral => Tag::secondary().outline(),
    };
    tag.child(state).xsmall().text_small().rounded_full()
}
