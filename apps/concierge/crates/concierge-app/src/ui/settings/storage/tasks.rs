//! The Storage pane's list of Tasks, live and deleted: the filters and the
//! sort over it, the row that picks Tasks to delete together, and each
//! Task's row, with its checkbox, which expands to show its files.

use std::path::Path;

use concierge_client::TaskStorage;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::state::Fill;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _, div,
};
use gpui_component::button::{Button, ButtonGroup, ButtonVariant};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Selectable as _, Sizable as _, h_flex,
};

use super::super::parts::{group, note, section};
use super::items::{ItemRow, NESTED_INDENT, item_row};
use super::selection::{CHECKBOX_ROOM, selection_row, task_checkbox};
use crate::model::storage::{
    ProjectFilter, Shown, Sort, TASKS_LINE, hidden_line, project_label,
    remove_from_server_question, task_facts, title,
};
use crate::state::storage::StorageModel;
use crate::ui::keyboard::Reach as _;
use crate::ui::main_window::confirm::{Question, confirm};
use crate::ui::parts::{no_text_selection, now_ms};
use crate::words::msg;
use concierge_client::readable_size as size;
use ensemblr_ui::settings_parts::choices::{Pick, picker};

/// The Tasks' section.
pub(super) fn tasks(
    model: &Entity<StorageModel>,
    home: Option<&Path>,
    locked: bool,
    cx: &App,
) -> AnyElement {
    let listed = model.read(cx).listed();
    let now = now_ms(cx);
    let mut rows: Vec<AnyElement> = selection_row(model, locked, cx).into_iter().collect();
    for task in listed {
        rows.push(task_row(task, model, now, locked, cx));
        if model.read(cx).is_expanded(task.id) {
            rows.extend(task_items(task, model, home, locked, cx));
        }
    }
    let report = model.read(cx).report();
    if rows.is_empty() {
        let text = match report {
            Some(report) if !report.tasks.is_empty() => msg("settings-storage-no-match"),
            Some(report) if report.hidden_deleted_tasks > 0 => msg("settings-storage-no-files"),
            _ => msg("settings-storage-no-tasks"),
        };
        rows.push(div().px_4().py_3().child(note(text, cx)).into_any_element());
    }
    let hidden = report.and_then(|report| hidden_line(report, model.read(cx).listing()));
    let body = gpui_component::v_flex()
        .gap_3()
        .child(filters(model, cx))
        .child(group(rows, cx))
        .children(hidden.map(|line| note(line, cx).px_4()));
    section(
        msg("settings-storage-tasks-title").get(),
        Some(TASKS_LINE.get()),
        body,
        cx,
    )
    .into_any_element()
}

/// Which Tasks show, their Project, and their order.
fn filters(model: &Entity<StorageModel>, cx: &App) -> impl IntoElement {
    let listing = *model.read(cx).listing();
    let (tint, ink) = ensemblr_ui::parts::picked_segment(cx);
    let segmented = |id: &'static str, labels: Vec<SharedString>, chosen: usize| {
        ButtonGroup::new(id)
            .outline()
            .children(labels.into_iter().enumerate().map(move |(index, label)| {
                Button::new((id, index))
                    .label(label)
                    .selected(index == chosen)
                    .when(index == chosen, |button| button.bg(tint).text_color(ink))
            }))
    };
    let shown_index = Shown::ALL.iter().position(|shown| *shown == listing.shown);
    let sort_index = Sort::ALL.iter().position(|sort| *sort == listing.sort);
    let (shown_model, sort_model) = (model.downgrade(), model.downgrade());
    h_flex()
        .flex_wrap()
        .gap_3()
        .child(
            segmented(
                "storage-shown",
                Shown::ALL.map(Shown::label).map(Into::into).to_vec(),
                shown_index.unwrap_or_default(),
            )
            .on_click(move |chosen: &Vec<usize>, _, cx| {
                if let Some(shown) = chosen.first().and_then(|index| Shown::ALL.get(*index)) {
                    let _gone = shown_model.update(cx, |model, cx| model.set_shown(*shown, cx));
                }
            }),
        )
        .child(project_picker(model, listing.project, cx))
        .child(div().flex_1())
        .child(note(msg("settings-storage-sort-by"), cx))
        .child(
            segmented(
                "storage-sort",
                Sort::ALL.map(Sort::label).map(Into::into).to_vec(),
                sort_index.unwrap_or_default(),
            )
            .on_click(move |chosen: &Vec<usize>, _, cx| {
                if let Some(sort) = chosen.first().and_then(|index| Sort::ALL.get(*index)) {
                    let _gone = sort_model.update(cx, |model, cx| model.set_sort(*sort, cx));
                }
            }),
        )
}

/// The Project filter: all Projects, each Project in the report, and the
/// Tasks in none.
fn project_picker(
    model: &Entity<StorageModel>,
    current: ProjectFilter,
    cx: &App,
) -> impl IntoElement {
    let choices = model.read(cx).project_choices();
    let filters: Vec<ProjectFilter> = std::iter::once(ProjectFilter::Any)
        .chain(choices.iter().map(|choice| choice.filter))
        .collect();
    let picks = filters
        .iter()
        .map(|filter| Pick {
            label: project_label(*filter, &choices).into(),
            detail: SharedString::default(),
            checked: *filter == current,
        })
        .collect();
    let model = model.downgrade();
    picker(
        "storage-project",
        project_label(current, &choices),
        choices.is_empty(),
        picks,
        move |index, _, cx| {
            if let Some(filter) = filters.get(index) {
                let _gone = model.update(cx, |model, cx| model.set_project(*filter, cx));
            }
        },
    )
}

/// A Task's row: its checkbox, then the chevron, its title over its
/// Project and dates, a Deleted mark, and its size. A click past the
/// checkbox shows or hides its files.
fn task_row(
    task: &TaskStorage,
    model: &Entity<StorageModel>,
    now: u64,
    locked: bool,
    cx: &App,
) -> AnyElement {
    // The checkbox sits beside the clickable part, not in it: a checkbox
    // lets its click through to what holds it.
    h_flex()
        .pl_3()
        .gap_2()
        .hover(|row| row.bg(Fill::Quiet.color(cx)))
        .child(task_checkbox(task, model, locked, cx))
        .child(task_summary(task, model, now, locked, cx))
        .into_any_element()
}

/// The clickable part of a Task's row, past its checkbox.
fn task_summary(
    task: &TaskStorage,
    model: &Entity<StorageModel>,
    now: u64,
    locked: bool,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let expanded = model.read(cx).is_expanded(task.id);
    let id = task.id;
    let toggled = model.downgrade();
    no_text_selection(
        h_flex()
            .id(SharedString::from(format!("storage-task-{id}")))
            .reachable()
            .flex_1()
            .min_w_0()
            .gap_2()
            .pr_3()
            .py_2()
            .cursor_pointer()
            .on_click(move |_, _, cx| {
                let _gone = toggled.update(cx, |model, cx| model.toggle(id, cx));
            }),
    )
    .child(
        Icon::new(if expanded {
            IconName::ChevronDown
        } else {
            IconName::ChevronRight
        })
        .small()
        .text_color(theme.muted_foreground),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .font_weight(FontWeight::MEDIUM)
                            .when(task.title.is_none(), |title| {
                                title.text_color(theme.muted_foreground)
                            })
                            .child(title(task).to_owned()),
                    )
                    .children(task.deleted.map(|_| deleted_mark(cx))),
            )
            .child(note(task_facts(task, now).join(" · "), cx)),
    )
    .children(removal_button(task, model, locked, cx))
    .child(
        div()
            .flex_none()
            .text_body()
            .text_color(theme.muted_foreground)
            .child(size(task.size)),
    )
    .into_any_element()
}

/// "Remove from the server" on a deleted Task's row, while this Machine is
/// signed in to a Sync server (ADR 0079). It asks first.
fn removal_button(
    task: &TaskStorage,
    model: &Entity<StorageModel>,
    locked: bool,
    cx: &App,
) -> Option<AnyElement> {
    let server = model.read(cx).report()?.sync_server.clone();
    if !task.removable_from_server {
        return None;
    }
    let server = server?;
    let (title, description) = remove_from_server_question(task, &server);
    let (id, model) = (task.id, model.clone());
    Some(
        Button::new(SharedString::from(format!("storage-remove-{id}")))
            .dense()
            .outline()
            .label(msg("settings-storage-remove-from-server"))
            .disabled(locked)
            .on_click(move |_, window, cx| {
                let model = model.clone();
                confirm(
                    Question {
                        title: title.clone().into(),
                        description: description.clone().into(),
                        ok: msg("settings-storage-remove").into(),
                        variant: ButtonVariant::Danger,
                    },
                    move |cx| {
                        model.update(cx, |model, cx| model.remove_from_server(id, cx));
                    },
                    window,
                    cx,
                );
            })
            .into_any_element(),
    )
}

/// The small mark beside a deleted Task's title.
fn deleted_mark(cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_none()
        .px_2()
        .rounded(theme.radius * 0.5)
        .border_1()
        .border_color(theme.danger.opacity(0.35))
        .bg(theme.danger.opacity(0.08))
        .text_small()
        .text_color(theme.danger)
        .child(msg("settings-storage-deleted"))
        .into_any_element()
}

/// The rows of `task`'s files, indented under it.
fn task_items(
    task: &TaskStorage,
    model: &Entity<StorageModel>,
    home: Option<&Path>,
    locked: bool,
    cx: &App,
) -> Vec<AnyElement> {
    if task.items.is_empty() {
        return vec![
            div()
                .pl(gpui::px(12. + CHECKBOX_ROOM + NESTED_INDENT))
                .py_2()
                .child(note(msg("settings-storage-nothing-on-disk"), cx))
                .into_any_element(),
        ];
    }
    task.items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let row = ItemRow {
                key: format!("{}-{index}", task.id),
                model,
                home,
                locked,
                indent: CHECKBOX_ROOM + NESTED_INDENT,
                labelled: true,
            };
            item_row(item, &row, cx)
        })
        .collect()
}
