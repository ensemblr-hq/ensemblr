//! The Outputs panel beside the Task view: every Output the Task created or
//! changed that is still there, newest last. A click opens one as its
//! menu's Open does, and a right click opens that menu (`ui::file_menu`).
//! Under them, a section that starts folded lists its Work files, the ones
//! Claude kept for itself, the same way. The header's button shows or hides
//! the panel.

use ensemblr_ui::state::Fill;
use ensemblr_ui::tooltip::{Tip, Tipped as _};
use std::path::{Path, PathBuf};

use concierge_core::Harness;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, UniformListScrollHandle,
    WeakEntity, div, px, uniform_list,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::tag::Tag;
use gpui_component::{ActiveTheme as _, Icon, IconName, Sizable as _, h_flex, v_flex};

use crate::model::harness::work_files_tooltip;
use crate::model::outputs::{OutputList, PanelRow, work_files_heading};
use crate::state::app::AppState;
use crate::ui::file_menu::{FileTarget, MenuHost, file_element};
use crate::ui::keyboard::Reach as _;
use crate::ui::main_window::ToggleOutputs;
use crate::ui::parts::{OUTPUTS_GLYPH, file_icon, file_name, heading, no_text_selection};
use crate::ui::task_view::{HEADER_HEIGHT, TaskView};
use crate::words::{tr, tr_with};

/// The Outputs panel's width.
pub(crate) const OUTPUTS_WIDTH: f32 = 232.;

/// The least width the Task's history keeps beside the Outputs panel.
const HISTORY_ROOM: f32 = 560.;

/// Whether the Outputs panel fits beside the Task's history in a window
/// `window_width` wide whose sidebar takes `sidebar_width` of it. When it
/// doesn't, the panel folds away and its button opens it over the room the
/// history would lose.
pub(crate) fn outputs_fit(window_width: f32, sidebar_width: f32) -> bool {
    window_width - sidebar_width >= OUTPUTS_WIDTH + HISTORY_ROOM
}

/// How opaque a Work file's row is: they matter less than Outputs.
const WORK_FILE_OPACITY: f32 = 0.75;

/// What the header's Outputs button knows: how many Outputs the Task has,
/// and whether their panel is hidden.
#[derive(Clone, Copy)]
pub(crate) struct Outputs {
    pub(crate) count: usize,
    pub(crate) hidden: bool,
}

/// The header's icon that shows or hides the Outputs panel. While the
/// panel is hidden it also says how many Outputs there are, so they aren't
/// lost from sight; a Task with only Work files shows no number.
pub(crate) fn outputs_toggle(view: WeakEntity<TaskView>, outputs: Outputs) -> impl IntoElement {
    let tooltip = if outputs.hidden {
        tr("timeline-outputs-show")
    } else {
        tr("timeline-outputs-hide")
    };
    Button::new("toggle-outputs")
        .ghost()
        .icon(OUTPUTS_GLYPH)
        // Its word beside its count: the one header icon named outright,
        // since a panel glyph and a number alone don't say what they hold.
        .when(outputs.hidden && outputs.count > 0, |button| {
            button.label(tr_with("timeline-outputs-toggle-count", &[("count", outputs.count.into())]))
        })
        .tip_with_action(tooltip, &ToggleOutputs)
        .on_click(move |_, _, cx| {
            // The view is gone only when its window closed.
            let _gone = view.update(cx, TaskView::toggle_outputs);
        })
}

/// The panel listing `count` Outputs in `rows`, each drawn by `row`, and
/// scrolled by `scroll`. It draws only the rows in view, every one as tall
/// as a file's (`model::outputs::PanelRow`). It has no background of its
/// own: it sits on the content panel, whose rounded corners it would cover.
pub(crate) fn outputs_panel(
    count: usize,
    rows: &[PanelRow],
    scroll: &UniformListScrollHandle,
    row: impl Fn(usize, &mut App) -> AnyElement + 'static,
    cx: &App,
) -> impl IntoElement {
    let file = rows.iter().position(|row| *row != PanelRow::WorkFiles);
    no_text_selection(v_flex().id("outputs"))
        .debug_selector(|| "outputs".to_owned())
        .w(px(OUTPUTS_WIDTH))
        .h_full()
        .flex_none()
        .border_l_1()
        .border_color(cx.theme().border)
        .child(
            h_flex()
                .h(px(HEADER_HEIGHT))
                .flex_none()
                .px_4()
                .gap_2()
                .border_b_1()
                .border_color(cx.theme().border)
                .child(heading(tr("projects-outputs-heading"), cx))
                .child(
                    Tag::secondary()
                        .xsmall()
                        .text_small()
                        .rounded_full()
                        .child(count.to_string()),
                ),
        )
        .child(
            div()
                .id("output-list")
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list("output-rows", rows.len(), move |range, _, cx| {
                        range
                            .map(|index| div().pb_px().child(row(index, cx)))
                            .collect::<Vec<_>>()
                    })
                    // Measure a file's row: the Work files' heading is
                    // shorter, and sits at the bottom of a row as tall.
                    .with_width_from_item(file)
                    .track_scroll(scroll)
                    .size_full()
                    .p_2(),
                )
                .vertical_scrollbar(scroll),
        )
}

/// The panel's `row`, with the files of `list`, its Work files opened when
/// `work_open`.
pub(crate) fn panel_row(
    row: PanelRow,
    list: &OutputList,
    work_open: bool,
    view: WeakEntity<TaskView>,
    app: &Entity<AppState>,
    harness: Harness,
    cx: &App,
) -> AnyElement {
    let machine = |path: &PathBuf| list.elsewhere.get(path).map(String::as_str);
    match row {
        PanelRow::Output(index) => list.outputs.get(index).map_or_else(
            || div().into_any_element(),
            |path| file_row(("output", index).into(), path, machine(path), app, cx),
        ),
        PanelRow::WorkFiles => {
            work_files_toggle(list.work_files.len(), work_open, view, harness, cx)
        }
        PanelRow::WorkFile(index) => list.work_files.get(index).map_or_else(
            || div().into_any_element(),
            |path| {
                div()
                    .debug_selector(|| "work-files".to_owned())
                    .opacity(WORK_FILE_OPACITY)
                    .child(file_row(
                        ("work-file", index).into(),
                        path,
                        machine(path),
                        app,
                        cx,
                    ))
                    .into_any_element()
            },
        ),
    }
}

/// The heading of the `count` Work files, which opens them under it or,
/// when `open`, folds them. It sits at the bottom of its row, close to the
/// files it opens.
fn work_files_toggle(
    count: usize,
    open: bool,
    view: WeakEntity<TaskView>,
    harness: Harness,
    cx: &App,
) -> AnyElement {
    let chevron = if open {
        IconName::ChevronDown
    } else {
        IconName::ChevronRight
    };
    v_flex()
        .h_full()
        .justify_end()
        .child(
            h_flex()
                .id("work-files-toggle")
                .reachable()
                .debug_selector(|| "work-files-toggle".to_owned())
                .gap_1()
                .px_2()
                .py_1()
                .rounded_md()
                .cursor_pointer()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .hover(|style| style.bg(Fill::Quiet.color(cx)))
                .tip(work_files_tooltip(harness))
                .on_click(move |_, _, cx| {
                    let _gone = view.update(cx, TaskView::toggle_work_files);
                })
                .child(Icon::new(chevron).xsmall())
                .child(work_files_heading(count)),
        )
        .into_any_element()
}

/// One file of the panel: its icon, its name and its folder, opening it on
/// a click and its menu on a right click, with its whole path as the
/// tooltip. A file only `machine` has says "On" it instead of its folder
/// and opens nothing: there is nothing here to open or show.
fn file_row(
    id: ElementId,
    path: &Path,
    machine: Option<&str>,
    app: &Entity<AppState>,
    cx: &App,
) -> AnyElement {
    let (full_path, folder) = file_location(path, machine);
    let full_path = SharedString::from(full_path);
    let row = h_flex()
        .id(id)
        .reachable()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .when(machine.is_none(), |row| {
            row.cursor_pointer()
                .hover(|style| style.bg(Fill::Quiet.color(cx)))
        })
        .tip(Tip::code(full_path.clone()))
        .child(file_icon(path, ensemblr_ui::icon_size::INLINE))
        .child(
            v_flex()
                .min_w_0()
                .child(div().text_body().truncate().child(file_name(path)))
                .child(
                    div()
                        .text_small()
                        .truncate()
                        .text_color(cx.theme().muted_foreground)
                        .child(folder),
                ),
        );
    if machine.is_some() {
        return row
            .debug_selector(|| "elsewhere-output".to_owned())
            .opacity(0.6)
            .into_any_element();
    }
    file_element(row, FileTarget::of(path), MenuHost::Own, app)
}

/// What a file of the panel says about where it is: its whole path for the
/// tooltip, and the line under its name, which is its folder's name, or "On" the Machine that has it when it isn't here.
pub(crate) fn file_location(path: &Path, machine: Option<&str>) -> (String, String) {
    match machine {
        Some(machine) => (
            tr_with(
                "timeline-output-on-machine-path",
                &[
                    ("machine", machine.into()),
                    ("path", path.display().to_string().into()),
                ],
            ),
            tr_with("timeline-output-on-machine", &[("machine", machine.into())]),
        ),
        None => (
            path.display().to_string(),
            path.parent().map(folder_end).unwrap_or_default(),
        ),
    }
}

/// The folder `folder` names, after "…/" when it sits inside others: the
/// end of a path tells files apart, where its start is the same for each,
/// and one name fits the rail where two get cut.
fn folder_end(folder: &Path) -> String {
    let mut names = folder.components().filter_map(|part| match part {
        std::path::Component::Normal(name) => Some(name.to_string_lossy().into_owned()),
        _ => None,
    });
    let last = names.next_back();
    match (last, names.next()) {
        (Some(last), Some(_)) => format!("…/{last}"),
        _ => folder.display().to_string(),
    }
}

#[cfg(test)]
mod tests;
