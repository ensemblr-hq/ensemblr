//! The Release cutover review: one ledger over the whole Main window.

#[cfg(test)]
mod tests;

use ensemblr_core::cutover::{CutoverPlan, CutoverVerdict};
use ensemblr_core::product::Product;
use ensemblr_ui::chrome;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::settings_parts::label_column;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::Connection;
use crate::model::cutover::{CutoverCounts, CutoverModel, CutoverStage, HeldBack};
use crate::state::app::AppState;
use crate::strings::cutover as words;

const COLUMN: f32 = 920.;
const PADDING: f32 = 24.;
/// How tall the band is that fades the ledger into the footer.
const LEDGER_FADE: f32 = 24.;

/// The full-window review. It is cached for one visit so the scroll offset
/// survives streamed app notifications.
pub(crate) struct CutoverView {
    app: Entity<AppState>,
    scroll: ScrollHandle,
    /// The review takes the keyboard when it opens, so Esc closes it.
    focus: gpui::FocusHandle,
    _subscription: Subscription,
}

impl CutoverView {
    pub(crate) fn new(
        app: Entity<AppState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let subscription = cx.observe(&app, |_, _, cx| cx.notify());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            app,
            scroll: ScrollHandle::new(),
            focus,
            _subscription: subscription,
        }
    }

    /// The title, and Close in every state, so the way out never moves.
    fn header(&self) -> AnyElement {
        let app = self.app.clone();
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_4()
            .child(div().text_title().child(words::TITLE))
            .child(
                div().debug_selector(|| "cutover-close".to_owned()).child(
                    Button::new("cutover-close")
                        .outline()
                        .dense()
                        .label(words::CLOSE)
                        .on_click(move |_, _, cx| {
                            app.update(cx, AppState::back);
                        }),
                ),
            )
            .into_any_element()
    }

    /// What the stage says: its icon, title, line and colour.
    fn stage_words(
        model: &CutoverModel,
        cx: &App,
    ) -> (IconName, ensemblr_lang::Msg, Option<String>, gpui::Hsla) {
        let hues = ensemblr_ui::theme::hues(cx);
        match model.stage() {
            CutoverStage::Idle | CutoverStage::Scanning => (
                IconName::RefreshCw,
                words::SCANNING,
                None,
                cx.theme().muted_foreground,
            ),
            CutoverStage::Applying => (
                IconName::RefreshCw,
                words::APPLYING,
                Some(words::READY_DETAIL.get().to_owned()),
                cx.theme().muted_foreground,
            ),
            // Waiting on the user, not a failure: attention yellow.
            CutoverStage::BlockedRunning => (
                IconName::CircleAlert,
                words::BLOCKED,
                Some(words::BLOCKED_DETAIL.get().to_owned()),
                hues.attention,
            ),
            CutoverStage::Failed => (
                IconName::CircleX,
                words::FAILED,
                model.failure().map(str::to_owned),
                hues.failed,
            ),
            CutoverStage::Applied => {
                let detail = model.applied().map_or_else(
                    || words::ROLLBACK.get().to_owned(),
                    |(projects, workspaces, sessions)| {
                        format!(
                            "{} {}",
                            words::applied(projects, workspaces, sessions),
                            words::ROLLBACK
                        )
                    },
                );
                (IconName::Check, words::APPLIED, Some(detail), hues.finished)
            }
            CutoverStage::Repeated => (
                IconName::Check,
                words::REPEATED,
                Some(words::ROLLBACK.get().to_owned()),
                hues.finished,
            ),
            CutoverStage::Ready if model.empty() => (
                IconName::Check,
                words::EMPTY,
                Some(words::EMPTY_DETAIL.get().to_owned()),
                cx.theme().muted_foreground,
            ),
            CutoverStage::Ready => (
                IconName::Check,
                words::READY,
                Some(words::READY_DETAIL.get().to_owned()),
                hues.finished,
            ),
        }
    }

    /// The stage over the plan: its icon, title and line.
    fn verdict(model: &CutoverModel, cx: &App) -> AnyElement {
        let (icon, title, detail, color) = Self::stage_words(model, cx);
        h_flex()
            .items_start()
            .gap_3()
            .child(
                div()
                    .pt(px(2.))
                    .child(Icon::new(icon).small().text_color(color)),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .gap_1()
                    .child(div().text_heading().child(title))
                    .children(detail.map(|detail| {
                        div()
                            .text_body()
                            .text_color(cx.theme().muted_foreground)
                            .child(detail)
                    })),
            )
            .into_any_element()
    }

    fn places(plan: &CutoverPlan, cx: &App) -> AnyElement {
        let places = &plan.facts.places;
        h_flex()
            .w_full()
            .items_center()
            .gap_4()
            .child(place(words::SOURCE.get(), places.source_root.as_str(), cx))
            .child(
                Icon::new(IconName::ArrowRight)
                    .small()
                    .flex_none()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(place(
                words::DESTINATION.get(),
                places.destination_root.as_str(),
                cx,
            ))
            .into_any_element()
    }

    /// Two rows, each flowing on its own: what was found, then what
    /// happens to it.
    fn counts(counts: CutoverCounts, moved: bool, window: &Window, cx: &App) -> AnyElement {
        let width = count_label_width(window);
        let found = [
            count(
                words::project_count(counts.projects),
                counts.projects.to_string(),
                cx,
            ),
            count(
                words::workspace_count(counts.workspaces),
                counts.workspaces.to_string(),
                cx,
            ),
            count(
                words::session_count(counts.sessions),
                counts.sessions.to_string(),
                cx,
            ),
        ];
        let outcome = [
            count(words::adopt_count(moved), counts.adopt.to_string(), cx),
            count(
                words::ALREADY_PRESENT_COUNT.get(),
                counts.already_present.to_string(),
                cx,
            ),
            count(words::SKIPPED_COUNT.get(), counts.skipped.to_string(), cx),
            count(
                words::NOT_MIGRATED_COUNT.get(),
                counts.not_migrated_known.to_string(),
                cx,
            ),
        ];
        let uncounted = (counts.not_migrated_uncounted > 0).then(|| {
            count(
                words::not_counted_label(counts.not_migrated_uncounted),
                counts.not_migrated_uncounted.to_string(),
                cx,
            )
        });
        v_flex()
            .w_full()
            .gap_2()
            .child(count_row(
                words::FOUND.get(),
                width,
                found.into_iter().collect(),
                cx,
            ))
            .child(count_row(
                words::OUTCOME.get(),
                width,
                outcome.into_iter().chain(uncounted).collect(),
                cx,
            ))
            .into_any_element()
    }

    fn ledger(plan: &CutoverPlan, moved: bool, cx: &App) -> AnyElement {
        let projects = plan.facts.projects.iter().enumerate().map(|(index, item)| {
            path_row(
                format!("cutover-project-{index}"),
                &item.name,
                item.source.as_str(),
                Some(item.destination.as_str()),
                words::verdict(&item.verdict, moved),
                matches!(item.verdict, CutoverVerdict::Skip { .. }),
                cx,
            )
        });
        let workspaces = plan
            .facts
            .workspaces
            .iter()
            .enumerate()
            .map(|(index, item)| {
                path_row(
                    format!("cutover-workspace-{index}"),
                    &format!("{} / {}", item.project, item.name),
                    item.source.as_str(),
                    Some(item.destination.as_str()),
                    words::verdict(&item.verdict, moved),
                    matches!(item.verdict, CutoverVerdict::Skip { .. }),
                    cx,
                )
            });
        let sessions = plan.facts.sessions.iter().enumerate().map(|(index, item)| {
            path_row(
                format!("cutover-session-{index}"),
                &format!("{} / {}", item.project, item.workspace),
                &format!(
                    "{} · {}",
                    words::harness(item.harness),
                    item.harness_session
                ),
                None,
                words::verdict(&item.verdict, moved),
                matches!(item.verdict, CutoverVerdict::Skip { .. }),
                cx,
            )
        });
        let skipped = plan.facts.skips.iter().enumerate().map(|(index, item)| {
            path_row(
                format!("cutover-skip-{index}"),
                item.item.as_deref().unwrap_or(words::UNREADABLE_ITEM.get()),
                words::skip(&item.reason),
                None,
                words::SKIPPED.get(),
                true,
                cx,
            )
        });
        let omitted = plan
            .facts
            .not_migrated
            .iter()
            .enumerate()
            .map(|(index, item)| {
                path_row(
                    format!("cutover-not-migrated-{index}"),
                    words::not_migrated(item.kind),
                    &words::observed_count(item.count),
                    None,
                    words::NOT_MIGRATED.get(),
                    false,
                    cx,
                )
            });
        v_flex()
            .w_full()
            .gap_6()
            .children(section(words::PROJECTS.get(), projects.collect(), cx))
            .children(section(words::WORKSPACES.get(), workspaces.collect(), cx))
            .children(section(words::SESSIONS.get(), sessions.collect(), cx))
            .children(section(words::SKIPPED.get(), skipped.collect(), cx))
            .children(section(words::NOT_MIGRATED.get(), omitted.collect(), cx))
            .into_any_element()
    }

    /// A stage with no plan to show (scanning, blocked, failed): its icon,
    /// title and line centred in the window, and Check again under them
    /// when checking again can help.
    fn state_block(&self, model: &CutoverModel, cx: &App) -> AnyElement {
        let (icon, title, detail, color) = Self::stage_words(model, cx);
        let retryable = matches!(
            model.stage(),
            CutoverStage::BlockedRunning | CutoverStage::Failed
        );
        let retry = self.app.clone();
        v_flex()
            .debug_selector(|| "cutover-state".to_owned())
            .flex_1()
            .w_full()
            .items_center()
            .justify_center()
            .gap_3()
            .child(Icon::new(icon).size(px(STATE_ICON)).text_color(color))
            .child(
                v_flex()
                    .items_center()
                    .gap_1()
                    .max_w(px(STATE_WIDTH))
                    .child(div().text_heading().text_center().child(title))
                    .children(detail.map(|detail| {
                        div()
                            .text_body()
                            .text_center()
                            .text_color(cx.theme().muted_foreground)
                            .child(detail)
                    })),
            )
            .when(retryable, |block| {
                block.child(
                    div().pt_1().child(
                        Button::new("cutover-retry")
                            .outline()
                            .dense()
                            .label(words::TRY_AGAIN)
                            .on_click(move |_, _, cx| {
                                crate::state::cutover::open(&retry, cx);
                            }),
                    ),
                )
            })
            .into_any_element()
    }

    /// The plan's verdict, places, counts and ledger. After a run the rows
    /// and counts say what happened, not the plan.
    ///
    /// `model` is the cutover, `window` measures the counts' labels, `cx`
    /// is the app. Returns the body.
    fn body(model: &CutoverModel, window: &Window, cx: &App) -> AnyElement {
        let moved = model.ran();
        v_flex()
            .w_full()
            .gap_6()
            .child(Self::verdict(model, cx))
            .when_some(model.plan(), |body, plan| {
                body.child(Self::places(plan, cx))
                    .child(Self::counts(model.counts(), moved, window, cx))
                    .when(
                        !model.empty() || !plan.facts.not_migrated.is_empty(),
                        |body| body.child(Self::ledger(plan, moved, cx)),
                    )
            })
            .into_any_element()
    }

    fn footer(&self, model: &CutoverModel, cx: &App) -> AnyElement {
        let app = self.app.clone();
        let report = model.report();
        let can_apply = model.can_apply(
            Product::built(),
            self.app.read(cx).connection() == Connection::Ready,
        );
        let held = model.held_back(
            Product::built(),
            self.app.read(cx).connection() == Connection::Ready,
        );
        let busy = matches!(
            model.stage(),
            CutoverStage::Scanning | CutoverStage::Applying
        );
        // Nothing left to run: the one way on is out, not a dead Run.
        let done = finished(model);
        // An apply that failed keeps its plan on screen, so the state
        // block's Check again doesn't show: the footer offers it instead.
        let retry = model.plan().is_some()
            && matches!(
                model.stage(),
                CutoverStage::BlockedRunning | CutoverStage::Failed
            );
        let leave = self.app.clone();
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_3()
            .child(
                Button::new("cutover-copy")
                    .outline()
                    .dense()
                    .icon(IconName::Copy)
                    .label(words::COPY_REPORT)
                    .disabled(report.is_none())
                    .on_click(move |_, window, cx| {
                        if let Some(report) = report.clone() {
                            crate::state::toast::copy(window.window_handle(), report, cx);
                        }
                    }),
            )
            .child(
                h_flex()
                    .debug_selector(|| "cutover-actions".to_owned())
                    .gap_2()
                    .when_some(held, |row, held| {
                        row.child(
                            div()
                                .text_body()
                                .text_color(cx.theme().muted_foreground)
                                .child(match held {
                                    HeldBack::NotRelease => words::ONLY_RELEASE,
                                    HeldBack::NotConnected => words::NOT_CONNECTED,
                                }),
                        )
                    })
                    .child(if done {
                        Button::new("cutover-done")
                            .primary()
                            .label(words::DONE)
                            .on_click(move |_, _, cx| leave.update(cx, AppState::back))
                            .into_any_element()
                    } else if retry {
                        div()
                            .debug_selector(|| "cutover-check-again".to_owned())
                            .child(
                                Button::new("cutover-check-again")
                                    .primary()
                                    .label(words::TRY_AGAIN)
                                    .on_click(move |_, _, cx| {
                                        crate::state::cutover::open(&app, cx);
                                    }),
                            )
                            .into_any_element()
                    } else {
                        Button::new("cutover-run")
                            .primary_action(can_apply && !busy, cx)
                            .label(words::RUN)
                            .loading(model.stage() == CutoverStage::Applying)
                            .on_click(move |_, _, cx| {
                                crate::state::cutover::apply(&app, cx);
                            })
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }
}

impl Render for CutoverView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let shown = self.app.read(cx);
        let model = shown.cutover();
        // No plan to show yet: the stage alone, centred.
        let stateful = model.plan().is_none()
            && matches!(
                model.stage(),
                CutoverStage::Idle
                    | CutoverStage::Scanning
                    | CutoverStage::BlockedRunning
                    | CutoverStage::Failed
            );
        let background = cx.theme().background;
        let content = v_flex()
            .size_full()
            .min_h_0()
            .child(
                div().relative().flex_1().min_h_0().child(
                div()
                    .id("cutover-ledger-scroll")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(
                        h_flex()
                            .w_full()
                            // The column takes the window's height, so the
                            // header stays on top and the stage centres under it.
                            .when(stateful, |row| row.min_h_full().items_stretch())
                            .justify_center()
                            .child(
                            v_flex()
                                .w_full()
                                .max_w(px(COLUMN + 2. * PADDING))
                                .px(px(PADDING))
                                .pt(px(28.))
                                .pb(px(LEDGER_FADE + 8.))
                                .gap(px(28.))
                                .child(self.header())
                                .child(if stateful {
                                    self.state_block(model, cx)
                                } else {
                                    Self::body(model, window, cx)
                                }),
                        ),
                    ),
                )
                // Rows fade out into the footer's rule instead of being cut
                // by it. At the end the column's bottom padding, taller than
                // the band, sits under it, so the last row reads whole.
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(LEDGER_FADE))
                        .bg(gpui::linear_gradient(
                            180.,
                            gpui::linear_color_stop(background.opacity(0.), 0.),
                            gpui::linear_color_stop(background, 1.),
                        )),
                )
                .child(ensemblr_ui::scrollbars::pane_edge(&self.scroll)),
            )
            .child(
                div()
                    .debug_selector(|| "cutover-footer".to_owned())
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex().w_full().justify_center().child(
                            div()
                                .w_full()
                                .max_w(px(COLUMN + 2. * PADDING))
                                .px(px(PADDING))
                                .py_3()
                                .child(self.footer(model, cx)),
                        ),
                    ),
            );
        let leaving = self.app.clone();
        h_flex()
            .debug_selector(|| "cutover-root".to_owned())
            .track_focus(&self.focus)
            // Esc closes the review as Close does; never in the middle of a move.
            .on_action(move |_: &crate::command::Dismiss, _, cx| {
                let moving = leaving.read(cx).cutover().stage() == CutoverStage::Applying;
                if !moving {
                    leaving.update(cx, AppState::back);
                }
            })
            .flex_1()
            .min_h_0()
            .size_full()
            .child(chrome::panel(true, content.into_any_element(), cx))
            .into_any_element()
    }
}

/// Whether the review has nothing left to run: moved, already in place,
/// or nothing found.
fn finished(model: &CutoverModel) -> bool {
    match model.stage() {
        CutoverStage::Applied | CutoverStage::Repeated => true,
        CutoverStage::Ready => model.empty(),
        _ => false,
    }
}

fn place(label: &'static str, path: &str, cx: &App) -> AnyElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(
            div()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            div()
                .id(label)
                .min_w_0()
                .truncate()
                .tip(Tip::code(path.to_owned()))
                .text_lg()
                .font_family(cx.theme().mono_font_family.clone())
                .font_weight(FontWeight::MEDIUM)
                .child(path.to_owned()),
        )
        .into_any_element()
}

/// A stage's icon when it stands alone.
const STATE_ICON: f32 = 20.;
/// How wide a stage's words run when they stand alone.
const STATE_WIDTH: f32 = 480.;
/// The rows' own labels' column.
const COUNT_LABEL: f32 = 72.;
/// The gap between a count row's label and its counts.
const LABEL_GAP: f32 = 8.;

/// The width of the counts' label column, its gap included: the widest of
/// Found and Outcome in the language on screen, at least `COUNT_LABEL`, so
/// both rows' counts start at one edge. `window` measures the labels.
fn count_label_width(window: &Window) -> f32 {
    let labels = [
        SharedString::from(words::FOUND.get()),
        SharedString::from(words::OUTCOME.get()),
    ];
    label_column(
        &labels,
        COUNT_LABEL - LABEL_GAP,
        ensemblr_ui::type_ramp::SMALL.size,
        FontWeight::SEMIBOLD,
        window,
    ) + LABEL_GAP
}

/// One row of counts behind its label, in a column `width` wide, so every
/// row's counts start at one edge; it wraps only in a narrow window.
/// `cells` are the counts and `cx` is the app. Returns the row.
fn count_row(label: &'static str, width: f32, cells: Vec<AnyElement>, cx: &App) -> AnyElement {
    h_flex()
        .w_full()
        .items_start()
        .child(
            div()
                .flex_none()
                .w(px(width))
                .pr_2()
                .whitespace_nowrap()
                .text_small()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(cx.theme().muted_foreground)
                .pt(px(2.))
                .child(label),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .flex_wrap()
                .gap_x_6()
                .gap_y_1()
                .children(cells),
        )
        .into_any_element()
}

fn count(label: &'static str, value: String, cx: &App) -> AnyElement {
    h_flex()
        .flex_none()
        .whitespace_nowrap()
        .gap_2()
        .text_body()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(value))
        .child(div().text_color(cx.theme().muted_foreground).child(label))
        .into_any_element()
}

fn section(label: &'static str, rows: Vec<AnyElement>, cx: &App) -> Option<AnyElement> {
    (!rows.is_empty()).then(|| {
        v_flex()
            .w_full()
            .gap_2()
            .child(
                div()
                    .text_small()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(cx.theme().muted_foreground)
                    .child(label),
            )
            .child(
                v_flex()
                    .w_full()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .children(rows),
            )
            .into_any_element()
    })
}

fn path_row(
    id: String,
    name: &str,
    source: &str,
    destination: Option<&str>,
    verdict: &'static str,
    held: bool,
    cx: &App,
) -> AnyElement {
    let key = id.clone();
    // Left in Ensemblr 0.2 wants a look, but nothing failed: attention.
    let verdict_color = if held {
        ensemblr_ui::theme::hues(cx).attention_text
    } else {
        cx.theme().muted_foreground
    };
    h_flex()
        .id(id)
        .w_full()
        .items_center()
        .gap_3()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            v_flex().w_1_4().min_w_0().child(
                div()
                    .truncate()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .child(name.to_owned()),
            ),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .font_family(cx.theme().mono_font_family.clone())
                .text_small()
                .text_color(cx.theme().muted_foreground)
                // A path cut at the edge reads whole in its tooltip.
                .child(
                    div()
                        .id(SharedString::from(format!("{key}-from")))
                        .truncate()
                        .tip(Tip::code(source.to_owned()))
                        .child(source.to_owned()),
                )
                .children(destination.map(|destination| {
                    div()
                        .id(SharedString::from(format!("{key}-to")))
                        .truncate()
                        .tip(Tip::code(destination.to_owned()))
                        .child(destination.to_owned())
                })),
        )
        .child(
            div()
                .flex_none()
                .text_small()
                .font_weight(FontWeight::MEDIUM)
                .text_color(verdict_color)
                .child(verdict),
        )
        .into_any_element()
}
