//! The Project, Workspace, Session and settings entries in the reviewed plan.

use ensemblr_core::cutover::{CutoverPlaces, CutoverPlan, CutoverVerdict};
use ensemblr_ui::commands::command_chip;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, FontWeight, IntoElement as _, ParentElement as _, Styled as _, div,
};
use gpui_component::{ActiveTheme as _, v_flex};

use crate::model::cutover::{CutoverCounts, CutoverModel};
use crate::strings::cutover as words;

/// The full ledger of `plan`, with verdicts in the result tense after Apply.
pub(super) fn plan(model: &CutoverModel, plan: &CutoverPlan, cx: &App) -> AnyElement {
    let moved = model.ran();
    let counts = model.counts();
    v_flex()
        .w_full()
        .gap_4()
        .when(counts != CutoverCounts::default(), |body| {
            body.child(div().text_small().child(words::found(counts)))
                .child(div().text_small().child(words::outcome(counts, moved)))
        })
        .child(adopted_rows(plan, moved, cx))
        .children(section(
            words::SKIPPED,
            plan.facts.skips.iter().map(|item| {
                let name = item.item.as_deref().unwrap_or(words::UNREADABLE_ITEM.get());
                row(name.to_owned(), words::skip(&item.reason), cx)
            }),
            cx,
        ))
        .children(section(
            words::NOT_MIGRATED,
            plan.facts.not_migrated.iter().map(|item| {
                row(
                    words::not_migrated(item.kind).to_owned(),
                    words::observed_count(item.count),
                    cx,
                )
            }),
            cx,
        ))
        .when(
            plan.facts.config.shared
                || !plan.facts.config.imported.is_empty()
                || !plan.facts.config.kept.is_empty()
                || !plan.facts.config.skipped.is_empty(),
            |body| body.child(settings(plan, moved, cx)),
        )
        .into_any_element()
}

/// Rows for Projects, Workspaces and Sessions, in the order used for review.
fn adopted_rows(plan: &CutoverPlan, moved: bool, cx: &App) -> Div {
    v_flex()
        .w_full()
        .gap_4()
        .children(section(
            words::PROJECTS,
            plan.facts.projects.iter().map(|item| {
                path_row(
                    &item.name,
                    "project",
                    item.source.as_str(),
                    &item.verdict,
                    moved,
                    cx,
                )
            }),
            cx,
        ))
        .children(section(
            words::WORKSPACES,
            plan.facts.workspaces.iter().map(|item| {
                let name = format!("{} / {}", item.project, item.name);
                path_row(
                    &name,
                    "workspace",
                    item.source.as_str(),
                    &item.verdict,
                    moved,
                    cx,
                )
            }),
            cx,
        ))
        .children(section(
            words::SESSIONS,
            plan.facts.sessions.iter().map(|item| {
                let name = format!(
                    "{} / {} · {}",
                    item.project,
                    item.workspace,
                    words::harness(item.harness)
                );
                row(name, words::verdict(&item.verdict, moved), cx).child(command_chip(
                    gpui::SharedString::from(format!("cutover-session:{}", item.harness_session)),
                    item.harness_session.clone(),
                    cx,
                ))
            }),
            cx,
        ))
}

/// The verdict and existing path for one Project or Workspace.
fn path_row(
    name: &str,
    kind: &'static str,
    path: &str,
    verdict: &CutoverVerdict,
    moved: bool,
    cx: &App,
) -> Div {
    row(name.to_owned(), words::verdict(verdict, moved), cx).child(command_chip(
        gpui::SharedString::from(format!("{kind}:{path}")),
        path.to_owned(),
        cx,
    ))
}

/// Shows the settings files in the source and destination directories from `places`.
fn config_paths(places: &CutoverPlaces, cx: &App) -> Div {
    let file = ensemblr_core::config::FILE;
    let source = std::path::Path::new(places.source_config.as_str()).join(file);
    let destination = std::path::Path::new(places.destination_config.as_str()).join(file);
    v_flex()
        .gap_2()
        .child(div().text_small().child(words::SETTINGS_SOURCE))
        .child(command_chip(
            "cutover-settings-source",
            source.display().to_string(),
            cx,
        ))
        .child(div().text_small().child(words::SETTINGS_DESTINATION))
        .child(command_chip(
            "cutover-settings-destination",
            destination.display().to_string(),
            cx,
        ))
}

/// The settings in `plan`, preserving the redacted JSON and using past tense when `moved`.
fn settings(plan: &CutoverPlan, moved: bool, cx: &App) -> Div {
    let config = &plan.facts.config;
    v_flex()
        .w_full()
        .gap_3()
        .child(div().text_heading().child(words::SETTINGS))
        .when(config.shared, |body| body.child(words::SETTINGS_SHARED))
        .when(!config.imported.is_empty(), |body| {
            body.child(config_paths(&plan.facts.places, cx))
        })
        .when(!moved && !config.imported.is_empty(), |body| {
            body.child(words::SETTINGS_RUN_LATER)
        })
        .children(section(
            if moved {
                words::SETTINGS_IMPORTED_DONE
            } else {
                words::SETTINGS_IMPORTED
            },
            config.imported.iter().map(|entry| {
                row(entry.pointer.clone(), "", cx).child(command_chip(
                    gpui::SharedString::from(format!("cutover-setting:{}", entry.pointer)),
                    entry.value.to_string(),
                    cx,
                ))
            }),
            cx,
        ))
        .children(section(
            words::SETTINGS_KEPT,
            config
                .kept
                .iter()
                .map(|pointer| row(pointer.clone(), "", cx)),
            cx,
        ))
        .children(section(
            if moved {
                words::SETTINGS_SKIPPED_DONE
            } else {
                words::SETTINGS_SKIPPED
            },
            config
                .skipped
                .iter()
                .map(|entry| row(entry.pointer.clone(), words::config_skip(entry.reason), cx)),
            cx,
        ))
}

/// A section with `title` and `rows`, omitted when the list is empty.
fn section(
    title: ensemblr_lang::Msg,
    rows: impl IntoIterator<Item = Div>,
    cx: &App,
) -> Option<Div> {
    let mut rows = rows.into_iter().peekable();
    rows.peek()?;
    Some(
        v_flex()
            .w_full()
            .gap_1()
            .child(div().text_heading().child(title))
            .child(
                v_flex()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .children(rows),
            ),
    )
}

/// A ledger row with its item `name` and optional `detail`.
fn row(name: String, detail: impl Into<gpui::SharedString>, cx: &App) -> Div {
    let detail = detail.into();
    v_flex()
        .w_full()
        .min_w_0()
        .gap_1()
        .py_2()
        .border_b_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .child(name),
        )
        .when(!detail.is_empty(), |row| {
            row.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(detail),
            )
        })
}
