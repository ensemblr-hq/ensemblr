//! Ready: each gated step set up or left for later, with what that costs,
//! and the start picked on Welcome, done by the footer's primary.

use ensemblr_ui::settings_parts::group;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, Styled as _, Window, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use crate::model::onboarding::{Outcome, Start, Step, Wizard, harness_checks, ready_forge};
use crate::state::app::AppState;
use crate::state::onboarding::Onboarding;
use crate::strings::onboarding as words;
use crate::strings::sidebar::harness as harness_name;

/// A summary row's icon column.
const ICON: f32 = 16.;

/// Where a summary row's words start: its inset, the icon and the gap.
const TEXT_COLUMN: f32 = 40.;

/// The summary, one row a gated step.
pub(super) fn body(onboarding: &Onboarding, cx: &App) -> AnyElement {
    let report = onboarding.report();
    let forge = ready_forge(report);
    let missing = Wizard::consequences(report);
    let agent = harness_checks(report)
        .into_iter()
        .find(|(_, check)| check.state.passes())
        .map(|(harness, _)| harness_name(harness));
    let rows = Step::GATED
        .into_iter()
        .map(|step| {
            let resolved = onboarding.wizard().outcome(step, report) == Outcome::Resolved;
            let consequence = missing
                .iter()
                .find(|(missing, _)| *missing == step)
                .map(|(_, consequence)| words::consequence(*consequence));
            let icon = if resolved {
                Icon::new(IconName::Check).text_color(ensemblr_ui::theme::hues(cx).finished)
            } else {
                Icon::new(IconName::Minus).text_color(cx.theme().muted_foreground)
            };
            h_flex()
                .items_start()
                .gap_3()
                .px_3()
                .py_2()
                .child(div().pt(px(2.)).child(icon.size(px(ICON))))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_body()
                                .font_weight(FontWeight::MEDIUM)
                                .child(words::summary(step)),
                        )
                        .child(
                            div()
                                .text_body()
                                .text_color(cx.theme().muted_foreground)
                                .child(
                                    consequence.unwrap_or_else(|| words::done(step, agent, forge)),
                                ),
                        ),
                )
                .into_any_element()
        })
        .collect::<Vec<_>>();
    let resolved = Step::GATED
        .into_iter()
        .filter(|step| onboarding.wizard().outcome(*step, report) == Outcome::Resolved)
        .count();
    // The tally heads the card it counts, on the rows' text column.
    let tally = div()
        .debug_selector(|| "ready-tally".to_owned())
        .py_2()
        .pl(px(TEXT_COLUMN))
        .text_small()
        .font_weight(FontWeight::MEDIUM)
        .text_color(cx.theme().muted_foreground)
        .child(words::ready_tally(resolved, Step::GATED.len()))
        .into_any_element();
    group(std::iter::once(tally).chain(rows).collect(), cx).into_any_element()
}

/// Does `start` on the Main window: the Open Project dialog, a folder to
/// open, or the Quick start dialog.
pub(super) fn perform(app: &Entity<AppState>, start: Start, window: &mut Window, cx: &mut App) {
    match start {
        Start::Remote => crate::ui::projects::open_project(app, window, cx),
        Start::New => crate::ui::projects::quick_start(app, window, cx),
        Start::Folder => {
            let own = crate::state::folders::own(app, cx);
            let picked = crate::state::folders::pick(
                app,
                own,
                crate::state::folders::Pick::folder(words::OPEN_FOLDER_PROMPT.get()),
                window,
                cx,
            );
            let (app, handle) = (app.clone(), window.window_handle());
            cx.spawn(async move |cx| {
                let Some(picked) = picked.await else {
                    return;
                };
                let Some(path) = picked.paths.into_iter().next() else {
                    return;
                };
                cx.update(|cx| {
                    crate::state::folders::add_project_at(&app, picked.env, path, Some(handle), cx);
                });
            })
            .detach();
        }
    }
}
