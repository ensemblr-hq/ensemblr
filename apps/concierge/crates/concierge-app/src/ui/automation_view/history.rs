//! The Run history under the editor.

use concierge_core::AutomationId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::state::Fill;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use super::AutomationView;
use crate::model::automations::{RunRow, Tone, run_rows};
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
                    self.runs_failed(id, cx)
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
    fn runs_failed(&self, id: AutomationId, cx: &Context<'_, Self>) -> AnyElement {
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
                        app.update(cx, |app, cx| app.load_runs(id, cx));
                    }),
            )
            .into_any_element()
    }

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
            .child(state_tag(row.state, row.tone, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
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
        // A deleted Run has nothing to open: no pointer, no hover, no click.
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

/// How a Run is going, as a small tag.
fn state_tag(state: &'static str, tone: Tone, cx: &App) -> impl IntoElement {
    let accent = brand(cx);
    let tag = match tone {
        Tone::Good => Tag::success().outline(),
        Tone::Bad => Tag::danger().outline(),
        Tone::Working => Tag::info().outline(),
        Tone::Attention => Tag::custom(accent.opacity(0.14), accent, accent.opacity(0.4)),
        Tone::Neutral => Tag::secondary().outline(),
    };
    // A column as wide as the longest state, with each tag only as wide as
    // its word, so the titles beside them line up.
    h_flex()
        .w(px(88.))
        .flex_none()
        .child(tag.child(state).xsmall().text_small().rounded_full())
}
