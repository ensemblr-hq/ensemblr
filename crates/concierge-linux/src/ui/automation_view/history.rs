//! The Run history under the editor.

use concierge_core::AutomationId;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::button::Button;
use gpui_component::spinner::Spinner;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Sizable as _, h_flex, v_flex};

use super::AutomationView;
use crate::model::automations::{RunRow, Tone, run_rows};
use crate::ui::parts::{brand, muted, now_ms};
use crate::ui::settings::parts::section;

/// What the history says before there is a Run.
const NO_RUNS: &str = "No Runs yet. Choose Run now to try the Automation.";

/// What the history says when the daemon didn't give its Runs.
const RUNS_FAILED: &str = "Couldn't read the Runs.";

/// What the history says while the Automation isn't saved.
const NOT_SAVED: &str = "Runs show up here once the Automation is saved.";

impl AutomationView {
    /// The Runs of the open Automation, newest first. A click opens the
    /// Task a Run is.
    pub(super) fn history(&self, cx: &Context<'_, Self>) -> AnyElement {
        let body = match self.model.read(cx).id() {
            None => muted(NOT_SAVED, cx).into_any_element(),
            Some(id) => {
                let app = self.app.read(cx);
                if app.automations().has_runs(id) {
                    let rows = run_rows(app.automations().runs(id), app.tasks(), now_ms());
                    if rows.is_empty() {
                        muted(NO_RUNS, cx).into_any_element()
                    } else {
                        v_flex()
                            .gap_0p5()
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
                        .child(Spinner::new().small())
                        .into_any_element()
                }
            }
        };
        section(
            "Run history",
            Some("Each Run is a Task. Choose one to open it."),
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
                    .small()
                    .outline()
                    .label("Try again")
                    .on_click(move |_, _, cx| {
                        app.update(cx, |app, cx| app.load_runs(id, cx));
                    }),
            )
            .into_any_element()
    }

    fn run_row(&self, index: usize, row: RunRow, cx: &Context<'_, Self>) -> AnyElement {
        let model = self.model.clone();
        let task = row.task;
        h_flex()
            .id(("run", index))
            .h(px(40.))
            .gap_3()
            .px_2()
            .rounded_md()
            .cursor_pointer()
            .hover(|style| style.bg(cx.theme().accent.opacity(0.5)))
            .on_click(move |_, _, cx| {
                model.update(cx, |model, cx| model.open_run(task, cx));
            })
            .child(state_tag(row.state, row.tone))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(row.title),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{} · {}", row.cause, row.started)),
            )
            .into_any_element()
    }
}

/// How a Run is going, as a small tag.
fn state_tag(state: &'static str, tone: Tone) -> impl IntoElement {
    let accent = brand();
    let tag = match tone {
        Tone::Good => Tag::success().outline(),
        Tone::Bad => Tag::danger().outline(),
        Tone::Working => Tag::info().outline(),
        Tone::Attention => Tag::custom(accent.opacity(0.14), accent, accent.opacity(0.4)),
        Tone::Neutral => Tag::secondary(),
    };
    // A column as wide as the longest state, with each tag only as wide as
    // its word, so the titles beside them line up.
    h_flex()
        .w(px(88.))
        .flex_none()
        .child(tag.child(state).xsmall().rounded_full())
}
