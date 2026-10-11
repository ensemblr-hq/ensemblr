//! The question before anything moves to the trash: every path it takes,
//! each with its size, and the total, so a bulk action shows what it does
//! before it runs.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use concierge_client::StorageItem;
use gpui::{
    App, Entity, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    Styled as _, Window, div, px,
};
use gpui_component::WindowExt as _;
use gpui_component::button::ButtonVariant;
use gpui_component::scroll::ScrollableElement as _;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::super::parts::code;
use crate::model::network::shown_path;
use crate::model::previews::size;
use crate::model::storage::Batch;
use crate::state::storage::StorageModel;

/// How wide the question is.
const WIDTH: f32 = 560.;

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
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let batch = Batch::of(&question.items.iter().collect::<Vec<_>>());
    let question = Rc::new(question);
    window.open_alert_dialog(cx, move |alert, _, cx| {
        let paths = batch.paths.clone();
        let model = model.clone();
        alert
            .confirm()
            .width(px(WIDTH))
            .title(question.title.clone())
            .description(body(&question, &batch, home.as_deref(), cx))
            .ok_text("Move to trash")
            .ok_variant(ButtonVariant::Danger)
            .on_ok(move |_, _, cx| {
                let paths = paths.clone();
                model.update(cx, |model, cx| model.trash(paths, cx));
                true
            })
    });
}

/// The detail, the paths with their sizes, and the total.
fn body(
    question: &TrashQuestion,
    batch: &Batch,
    home: Option<&Path>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let rows = question.items.iter().map(|item| {
        h_flex()
            .items_start()
            .gap_3()
            .px_3()
            .py_1p5()
            .child(
                code(shown_path(&item.path, home), cx)
                    .flex_1()
                    .min_w_0()
                    .text_color(theme.foreground),
            )
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(size(item.size)),
            )
    });
    v_flex()
        .gap_3()
        .children(question.detail.clone())
        .child(
            div()
                .id("trash-paths")
                .max_h(px(LIST_HEIGHT))
                .overflow_y_scrollbar()
                .rounded_lg()
                .border_1()
                .border_color(theme.border)
                .bg(theme.muted.opacity(0.5))
                .child(v_flex().py_1().children(rows)),
        )
        .child(
            div()
                .text_sm()
                .text_color(theme.foreground)
                .child(format!("Total: {}", batch.summary())),
        )
}
