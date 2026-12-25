//! The question before anything moves to the trash: every item it takes,
//! what it is and its size first, its path under it, and the total, so a bulk action shows what it does
//! before it runs. Deleting the picked Tasks asks the same way, Task by
//! Task (ADR 0101).

use ensemblr_ui::dialog::{self, Dialog, Size};
use std::path::{Path, PathBuf};

use concierge_client::StorageItem;
use ensemblr_ui::parts::SmallText as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Styled as _, Task, Window, div, px,
};
use gpui_component::button::ButtonVariant;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::super::parts::code;
use crate::model::network::shown_path;
use crate::model::previews::size;
use crate::model::storage::bulk::BulkDeletion;
use crate::model::storage::{Batch, kind_label};
use crate::state::storage::StorageModel;
use crate::words::{msg, tr_with};

/// How tall the list of paths gets before it scrolls.
const LIST_HEIGHT: f32 = 240.;

/// What the question asks about.
pub(crate) struct TrashQuestion {
    pub(crate) title: SharedString,
    /// What it takes and what it leaves, over the list.
    pub(crate) detail: Option<SharedString>,
    pub(crate) items: Vec<StorageItem>,
}

/// Asks before moving `question`'s items to the trash, and has `model` move
/// exactly those when the user says yes. Cancel, Escape or clicking away
/// moves nothing.
pub(crate) fn confirm_trash(
    question: TrashQuestion,
    model: Entity<StorageModel>,
    window: &mut Window,
    cx: &mut App,
) {
    let batch = Batch::of(&question.items.iter().collect::<Vec<_>>());
    let view = cx.new(|_| TrashDialog {
        question,
        batch,
        home: std::env::var_os("HOME").map(PathBuf::from),
        model,
    });
    dialog::open_view(Size::Medium, &view, window, cx);
}

/// The question before items move to the trash.
struct TrashDialog {
    question: TrashQuestion,
    batch: Batch,
    home: Option<PathBuf>,
    model: Entity<StorageModel>,
}

impl Render for TrashDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        body(&self.question, &self.batch, self.home.as_deref(), cx)
    }
}

impl Dialog for TrashDialog {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.question.title.clone())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(msg("settings-storage-confirm-trash").into())
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let paths = self.batch.paths.clone();
        self.model.update(cx, |model, cx| model.trash(paths, cx));
        Task::ready(Ok(true))
    }
}

/// The detail, the paths with their sizes, and the total.
fn body(
    question: &TrashQuestion,
    batch: &Batch,
    home: Option<&Path>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    // What each item is leads, in words, with its size; where it is
    // follows on one quiet line, cut short, for whoever wants to check.
    let rows = question.items.iter().map(|item| {
        let name = item.path.file_name().map_or_else(
            || item.path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        v_flex()
            .gap_1()
            .px_3()
            .py_2()
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_body()
                            .text_color(theme.foreground)
                            .child(format!("{} · {name}", kind_label(item))),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_small()
                            .text_color(theme.muted_foreground)
                            .child(size(item.size)),
                    ),
            )
            .child(
                code(shown_path(&item.path, home), cx)
                    .min_w_0()
                    .truncate()
                    .text_color(theme.muted_foreground),
            )
    });
    v_flex()
        .gap_3()
        .text_body()
        .text_color(theme.muted_foreground)
        .children(question.detail.clone())
        .child(listing(
            "trash-paths",
            rows.map(IntoElement::into_any_element),
            cx,
        ))
        .child(total(&batch.summary(), cx))
}

/// Asks before deleting the Tasks `bulk` names, each with what goes to the
/// trash with it, and has `model` delete exactly those when the user says
/// yes. Cancel, Escape or clicking away deletes nothing.
pub(crate) fn confirm_delete_tasks(
    bulk: BulkDeletion,
    model: Entity<StorageModel>,
    window: &mut Window,
    cx: &mut App,
) {
    let (title, description) = bulk.question();
    let view = cx.new(|_| DeleteTasksDialog {
        title: title.into(),
        description,
        bulk,
        model,
    });
    dialog::open_view(Size::Medium, &view, window, cx);
}

/// The question before the picked Tasks are deleted.
struct DeleteTasksDialog {
    title: SharedString,
    description: String,
    bulk: BulkDeletion,
    model: Entity<StorageModel>,
}

impl Render for DeleteTasksDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        tasks_body(self.description.clone(), &self.bulk, cx)
    }
}

impl Dialog for DeleteTasksDialog {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.title.clone())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(msg("settings-storage-confirm-delete").into())
    }

    fn variant(&self, _cx: &Context<'_, Self>) -> ButtonVariant {
        ButtonVariant::Danger
    }

    fn submit(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let bulk = self.bulk.clone();
        self.model
            .update(cx, |model, cx| model.delete_tasks(bulk, cx));
        Task::ready(Ok(true))
    }
}

/// What deleting the Tasks does, each Task with what goes with it, and
/// the total.
fn tasks_body(description: String, bulk: &BulkDeletion, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let rows = bulk.tasks.iter().map(|goes| {
        h_flex()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_body()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.foreground)
                    .child(goes.title.clone()),
            )
            .when(goes.deleted, |row| {
                row.child(
                    div()
                        .flex_none()
                        .text_small()
                        .text_color(theme.muted_foreground)
                        .child(msg("settings-storage-deleted-already")),
                )
            })
            .child(
                div()
                    .flex_none()
                    .text_small()
                    .text_color(theme.muted_foreground)
                    .child(size(goes.size)),
            )
            .into_any_element()
    });
    v_flex()
        .gap_3()
        .text_body()
        .text_color(theme.muted_foreground)
        .child(description)
        .child(listing("delete-tasks", rows, cx))
        .child(total(&bulk.summary(), cx))
}

/// `rows` in a box that scrolls once it is [`LIST_HEIGHT`] tall.
fn listing(id: &'static str, rows: impl Iterator<Item = AnyElement>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        // The frame stays put around the scroller: the scrollbar wrapper
        // scrolls its element's own border with the rows.
        .rounded_lg()
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted.opacity(0.5))
        .child(
            div()
                .id(id)
                .max_h(px(LIST_HEIGHT))
                .overflow_y_scrollbar()
                .child(v_flex().py_1().children(rows)),
        )
}

/// "Total: 3 items, 2.1 MB" under the list.
fn total(summary: &str, cx: &App) -> impl IntoElement {
    div()
        .text_body()
        .text_color(cx.theme().foreground)
        .child(tr_with(
            "settings-storage-total",
            &[("summary", summary.into())],
        ))
}
