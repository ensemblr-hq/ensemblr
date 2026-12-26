//! The queue's strip: what the Session sends once its turn ends, a row per
//! message with its tokens' names in place. A row's grip drags it to
//! another place, Send now sends it at once, out of its turn, Edit takes it
//! back into the field and Remove drops it. A queue a stop or a failure
//! held says so, with Resume.

use ensemblr_client::QueuedMessage;
use ensemblr_core::message::PromptId;
use ensemblr_ui::parts::{Dense as _, drag_chip};
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Icon, IconName, h_flex, v_flex};

use crate::state::chat::composer::{ComposerState, QueuedRow};
use crate::strings::chat::composer as words;
use crate::ui::sidebar::rows::landing;

/// A queued message's row.
const ROW: f32 = ensemblr_ui::space::rows::DENSE;

/// The grip's width: its icon's, with room to take hold of it.
const GRIP: f32 = 16.;

/// The grip's icon.
const GRIP_ICON: f32 = 14.;

/// A queued message being dragged to another place.
#[derive(Debug, Clone)]
struct DraggedQueued {
    /// Its place in the queue as the drag began, for the landing's look.
    from: usize,
    /// The prompt id it was queued under, which finds it again at the drop.
    id: Option<PromptId>,
    /// Its text on one line, as the preview shows it.
    text: SharedString,
}

impl Render for DraggedQueued {
    /// The chip that follows the pointer: the message's text on one line.
    /// Takes the window, unused, and the view's context; returns the chip.
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        drag_chip(self.text.clone(), cx)
    }
}

/// The queue's strip: each queued message with its tokens' names in
/// place, to send now, reorder, edit or remove; held after a stop, with
/// Resume.
pub(super) fn queue_strip(
    queue: &[QueuedMessage],
    parked: bool,
    state: &Entity<ComposerState>,
    cx: &App,
) -> Option<AnyElement> {
    if queue.is_empty() {
        return None;
    }
    let count = queue.len();
    let rows = queue
        .iter()
        .enumerate()
        .map(|(index, queued)| queue_row(index, queued, state, cx));
    let resume = state.clone();
    Some(
        v_flex()
            .w_full()
            .px_3()
            .py_1()
            .rounded_lg()
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .h(px(24.))
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_small()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(cx.theme().muted_foreground)
                            .child(if parked {
                                SharedString::from(words::PARKED)
                            } else {
                                words::queued(count).into()
                            }),
                    )
                    .when(parked, |header| {
                        header.child(
                            Button::new("queue-resume")
                                .dense()
                                .outline()
                                .label(words::RESUME)
                                .on_click(move |_, _, cx| {
                                    resume.update(cx, ComposerState::resume_queue);
                                }),
                        )
                    }),
            )
            .children(rows)
            .into_any_element(),
    )
}

/// What dropping a dragged queued message on `row` does: the message takes
/// that row's place, both found again by their prompt ids.
fn drop_on(
    row: QueuedRow,
    state: Entity<ComposerState>,
) -> impl Fn(&DraggedQueued, &mut Window, &mut App) + 'static {
    move |dragged, _, cx| {
        let from = (dragged.from, dragged.id);
        state.update(cx, |state, cx| state.move_dragged_queued(from, row, cx));
    }
}

/// One queued message: its grip, its text, and Send now, Edit and Remove.
/// The message dragged onto it by its grip takes its place.
#[expect(
    clippy::too_many_lines,
    reason = "one row: its grip, text and buttons belong together"
)]
fn queue_row(
    index: usize,
    queued: &QueuedMessage,
    state: &Entity<ComposerState>,
    cx: &App,
) -> impl IntoElement {
    let (tray, text) = shown_text(&queued.message);
    let button = |id: &'static str, icon: Icon, tooltip: &'static str| {
        Button::new((id, index))
            .ghost()
            .dense()
            .icon(icon)
            .tip(tooltip)
    };
    let dragged = DraggedQueued {
        from: index,
        id: queued.prompt_id,
        text: text.clone(),
    };
    // The buttons name the row as drawn; the queue may move on before a click.
    let row = (index, queued.prompt_id);
    let (send, edit, remove, reorder) =
        (state.clone(), state.clone(), state.clone(), state.clone());
    h_flex()
        .id(("queued", index))
        .h(px(ROW))
        .gap_1()
        .drag_over::<DraggedQueued>(move |style, dragged, _, cx| {
            if dragged.from == index {
                style
            } else {
                landing(style, dragged.from, index, cx)
            }
        })
        .on_drop(drop_on(row, reorder))
        .child(
            div()
                .id(("queued-grip", index))
                .flex_none()
                .w(px(GRIP))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .cursor_grab()
                .child(
                    Icon::new(gpui::assets::IconName::GripVertical)
                        .size(px(GRIP_ICON))
                        .text_color(cx.theme().muted_foreground),
                )
                .tip(words::DRAG_QUEUED)
                .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone())),
        )
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap_2()
                .text_body()
                .when_some(tray, |row, tray| {
                    row.child(
                        div()
                            .flex_none()
                            .max_w(px(160.))
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(tray),
                    )
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(cx.theme().foreground)
                        .child(text),
                ),
        )
        .child(
            button(
                "queued-send",
                Icon::new(gpui::assets::IconName::Send),
                words::SEND_QUEUED_NOW.get(),
            )
            .on_click(move |_, _, cx| {
                send.update(cx, |state, cx| state.send_queued_now(row, cx));
            }),
        )
        .child(
            button(
                "queued-edit",
                Icon::new(gpui::assets::IconName::Pencil),
                words::EDIT_QUEUED.get(),
            )
            .on_click(move |_, _, cx| {
                edit.update(cx, |state, cx| state.edit_queued(row, cx));
            }),
        )
        .child(
            button(
                "queued-remove",
                Icon::new(IconName::Close),
                words::REMOVE.get(),
            )
            .on_click(move |_, _, cx| {
                remove.update(cx, |state, cx| state.remove_queued(row, cx));
            }),
        )
}

/// A queued message as its row shows it: the tray's names, then its text
/// on one line (a token's own text names its attachment in place).
fn shown_text(message: &ensemblr_core::message::Message) -> (Option<SharedString>, SharedString) {
    let tray: Vec<&str> = message
        .tray
        .iter()
        .map(|attachment| attachment.name.as_str())
        .collect();
    let tray = (!tray.is_empty()).then(|| SharedString::from(tray.join(", ")));
    (tray, message.text.replace('\n', " ").into())
}
