//! The history's messages: the user's in a bubble, exactly as typed, from
//! the moment they're sent; Claude's as Markdown, its answer to a turn with
//! a button under it that copies the answer; and what a local command
//! printed. The text of all of them can be selected, together or one
//! message at a time.

use std::path::PathBuf;

use concierge_client::Author;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::SmallText as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StyleRefinement, Styled, div, px, transparent_black,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, h_flex, v_flex,
};

use crate::model::harness::wont_reach_unmapped;
use crate::model::previews::PreviewKind;
use crate::model::sharing::sender_label;
use crate::state::transcript::Shown;
use crate::ui::attachments::{ChipAction, attachment_chip};
use crate::ui::file_menu::MenuHost;
use crate::ui::markdown;
use crate::ui::previews::attachment_thumbnail;
use crate::ui::task_view::menu::ROW_GROUP;
use crate::ui::task_view::{CHAT_TEXT_SIZE, READING_WIDTH, TaskView};

/// The files a user's message shows: what was sent with it, then what it
/// mentions with "@" (ADR 0059).
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Files<'a> {
    pub(super) attachments: &'a [PathBuf],
    pub(super) mentions: &'a [PathBuf],
}

/// A message, at `item` in the timeline, by `author` (and `sender`, the
/// other Account that sent a user's message); `answer` when it is Claude's
/// answer to a turn that is over.
pub(super) fn message(
    view: &Entity<TaskView>,
    item: usize,
    (author, sender): (Author, Option<&str>),
    text: &str,
    files: Files<'_>,
    answer: bool,
    cx: &mut App,
) -> AnyElement {
    match author {
        Author::User => {
            // A message with text has the row's menu (`history::render_row`),
            // which a file's takes over.
            let host = if text.is_empty() {
                MenuHost::Own
            } else {
                MenuHost::Row(item)
            };
            users(view, item, (text, sender), files, host, cx)
        }
        Author::Claude => {
            let messages = view.read(cx).messages.clone();
            let state = messages.state(item, text, Shown::Markdown, cx);
            let body = TextView::new(&state)
                .selectable(true)
                .plugin(markdown::Claude);
            if answer {
                v_flex()
                    .gap_1()
                    .child(body)
                    .child(copy_answer(view, item, cx))
                    .into_any_element()
            } else {
                body.into_any_element()
            }
        }
    }
}

fn users(
    view: &Entity<TaskView>,
    item: usize,
    (text, sender): (&str, Option<&str>),
    Files {
        attachments,
        mentions,
    }: Files<'_>,
    host: MenuHost,
    cx: &mut App,
) -> AnyElement {
    let this = view.read(cx);
    let previews = this.previews.clone();
    let messages = this.messages.clone();
    let app = this.model.read(cx).app().clone();
    let byline = sender_label(this.model.read(cx).sharing().is_shared(), sender);
    let (pictures, files): (Vec<&PathBuf>, Vec<&PathBuf>) = attachments
        .iter()
        .partition(|path| PreviewKind::of(path) == PreviewKind::Image);
    let thumbnails: Vec<AnyElement> = pictures
        .iter()
        .enumerate()
        .map(|(n, path)| {
            attachment_thumbnail(
                SharedString::from(format!("sent-picture-{item}-{n}")),
                path,
                &previews,
                (host, &app),
                cx,
            )
        })
        .collect();
    // Mentions are chips like the Attachments that aren't pictures, after
    // them: a picture mentioned is a file the message points at, not one
    // it shows.
    let chips: Vec<AnyElement> = files
        .iter()
        .enumerate()
        .map(|(n, path)| (format!("sent-{item}-{n}"), *path))
        .chain(
            mentions
                .iter()
                .enumerate()
                .map(|(n, path)| (format!("mentioned-{item}-{n}"), path)),
        )
        .map(|(id, path)| {
            let chip = attachment_chip(
                SharedString::from(id.clone()),
                path,
                ChipAction::Open(host, app.clone()),
                cx,
            );
            div()
                .flex_none()
                .max_w_full()
                .debug_selector(move || id)
                .child(chip)
                .into_any_element()
        })
        .collect();
    let body = (!text.is_empty()).then(|| {
        let state = messages.state(item, text, Shown::Verbatim, cx);
        TextView::new(&state)
            .selectable(true)
            .style(verbatim_style(cx))
    });
    v_flex()
        .items_end()
        .gap_1p5()
        .pt_1()
        .when_some(byline, |message, byline| {
            message.child(
                div()
                    .debug_selector(move || format!("sender-{item}"))
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(byline),
            )
        })
        .when(!thumbnails.is_empty(), |message| {
            message.child(
                h_flex()
                    .max_w(px(READING_WIDTH * 0.8))
                    .flex_wrap()
                    .justify_end()
                    .gap_1p5()
                    .children(thumbnails),
            )
        })
        .when_some(body, |message, body| {
            message.child(
                div()
                    .debug_selector(move || format!("user-message-{item}"))
                    .max_w(px(READING_WIDTH * 0.8))
                    .px_3p5()
                    .py_2()
                    .rounded_xl()
                    .bg(cx.theme().secondary)
                    .child(body),
            )
        })
        .when(!chips.is_empty(), |message| {
            message.child(
                h_flex()
                    .max_w(px(READING_WIDTH * 0.8))
                    .flex_wrap()
                    .justify_end()
                    .gap_1p5()
                    .children(chips),
            )
        })
        .into_any_element()
}

/// The user's message `id`, which the history doesn't have yet, drawn as
/// its copy will be once the daemon has it. Its text is kept under the item
/// that copy most likely becomes, the next one, so the copy takes it over
/// and nothing moves when it takes its place (ADR 0052). One the daemon
/// refused says why under it, with buttons to send it again or take it
/// back into the Composer.
pub(super) fn pending_message(view: &Entity<TaskView>, id: u64, cx: &mut App) -> AnyElement {
    let (key, pending, sending) = {
        let model = view.read(cx).model.read(cx);
        let timeline = model.timeline();
        let Some((index, pending)) = timeline
            .pending()
            .iter()
            .enumerate()
            .find(|(_, pending)| pending.id == id)
        else {
            return div().into_any_element();
        };
        (
            timeline.items().len() + index,
            pending.clone(),
            model.is_sending(),
        )
    };
    // Its row has no menu, so its files open their own.
    let bubble = users(
        view,
        key,
        (&pending.text, None),
        // What it mentions is known once the daemon has it.
        Files {
            attachments: &pending.attachments,
            mentions: &[],
        },
        MenuHost::Own,
        cx,
    );
    let Some(reason) = pending.failed.clone() else {
        return bubble;
    };
    v_flex()
        .items_end()
        .gap_1()
        .child(bubble)
        .child(not_sent(view, id, &reason, (sending, pending.unmapped), cx))
        .into_any_element()
}

/// A message that waits for the Machine at work to finish (ADR 0077), or
/// one of Ensemblr's agents' that waits for this Task's own turn
/// (ADR 0124), drawn like a sent one but faded, with `wait` under it. The
/// daemon runs it once the turn ends, and the history takes its place.
pub(super) fn held_message(
    view: &Entity<TaskView>,
    row: usize,
    (text, attachments): (&str, &[PathBuf]),
    wait: String,
    cx: &mut App,
) -> AnyElement {
    // Its own key space, away from the items' and the pending messages'.
    let key = usize::MAX - row;
    let files = Files {
        attachments,
        mentions: &[],
    };
    let bubble = users(view, key, (text, None), files, MenuHost::Own, cx);
    v_flex()
        .items_end()
        .gap_1()
        .debug_selector(|| "held-message".to_owned())
        .child(div().opacity(0.6).child(bubble))
        .child(
            h_flex()
                .gap_1()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(gpui::assets::IconName::Clock).xsmall())
                .child(wait),
        )
        .into_any_element()
}

/// What a held message says it waits for.
pub(crate) fn held_label(machine: &str) -> String {
    format!("Waits for {machine} to finish")
}

/// What a message held for this Task's own turn says.
pub(crate) const HELD_HERE: &str = "Waits until this Task is free";

/// The least width the reason a message wasn't sent keeps before its buttons
/// drop to a second line.
const NOT_SENT_REASON_MIN_WIDTH: f32 = 120.;

/// The line under a message the daemon refused: why, and the buttons that
/// send it again, unless another is on its way, or take it back into the
/// Composer.
fn not_sent(
    view: &Entity<TaskView>,
    id: u64,
    reason: &str,
    (sending, unmapped): (bool, bool),
    cx: &App,
) -> AnyElement {
    let model = view.read(cx).model.clone();
    let harness = model.read(cx).harness();
    let resend = model.clone();
    let without = model.clone();
    let buttons = h_flex()
        .flex_none()
        .gap_1p5()
        .child(
            Button::new(("resend", id))
                .outline()
                .dense()
                .label("Retry")
                .disabled(sending)
                .on_click(move |_, _, cx| {
                    resend.update(cx, |model, cx| model.resend(id, cx));
                }),
        )
        .when(unmapped, |row| {
            row.child(
                Button::new(("resend-without-unmapped", id))
                    .ghost()
                    .dense()
                    .label("Send without it")
                    .tooltip(wont_reach_unmapped(harness))
                    .disabled(sending)
                    .on_click(move |_, _, cx| {
                        without.update(cx, |model, cx| model.resend_without_unmapped(id, cx));
                    }),
            )
        })
        .child(
            Button::new(("take-back", id))
                .ghost()
                .dense()
                .label("Edit")
                .tooltip("Put it back in the message box")
                .on_click(move |_, _, cx| {
                    model.update(cx, |model, cx| model.take_back(id, cx));
                }),
        );
    // A surface of its own, so getting the message out again reads as the
    // next thing to do.
    h_flex()
        .debug_selector(move || format!("not-sent-{id}"))
        .max_w(px(READING_WIDTH * 0.8))
        .flex_wrap()
        .items_center()
        .gap_x_2()
        .gap_y_1p5()
        .px_3()
        .py_2()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().danger.opacity(0.3))
        .bg(cx.theme().danger.opacity(0.06))
        .text_sm()
        .child(
            Icon::new(IconName::CircleAlert)
                .small()
                .flex_none()
                .text_color(cx.theme().danger),
        )
        // The reason wraps, and the buttons drop under it when the row is
        // too narrow for both.
        .child(
            div()
                .flex_grow_1()
                .min_w(px(NOT_SENT_REASON_MIN_WIDTH))
                .text_color(cx.theme().foreground)
                .child(format!("Not sent: {reason}")),
        )
        .child(buttons)
        .into_any_element()
}

/// How the user's message is drawn. Its text is a Markdown code block, so
/// it shows as typed (`ensemblr_ui::markdown::verbatim`), drawn as the bubble's
/// plain text rather than as code.
fn verbatim_style(cx: &App) -> TextViewStyle {
    let block = StyleRefinement::default()
        .p_0()
        .bg(transparent_black())
        .font_family(cx.theme().font_family.clone())
        .text_size(px(CHAT_TEXT_SIZE))
        .text_color(cx.theme().secondary_foreground);
    TextViewStyle::default().code_block(block)
}

/// The button under Claude's answer at `item` that copies it as Markdown.
/// It always shows under the newest answer and, under earlier ones, while
/// the pointer is over the answer, so a long history doesn't fill up with
/// them; its line is there either way, so the row keeps its height.
fn copy_answer(view: &Entity<TaskView>, item: usize, cx: &App) -> AnyElement {
    let this = view.read(cx);
    let copied = this.copied == Some(item);
    let shown = copied || this.newest_answer == Some(item);
    let view = view.downgrade();
    h_flex()
        .debug_selector(move || format!("copy-answer-{item}"))
        .when(!shown, |row| {
            row.invisible().group_hover(ROW_GROUP, Styled::visible)
        })
        .child(
            Button::new(("copy-answer", item))
                .ghost()
                .dense()
                .icon(if copied {
                    IconName::Check
                } else {
                    IconName::Copy
                })
                .tooltip(if copied { "Copied" } else { "Copy" })
                .on_click(move |_, _, cx| {
                    // The view is gone only when its window closed.
                    let _gone = view.update(cx, |view, cx| view.copy_answer(item, cx));
                }),
        )
        .into_any_element()
}

/// What a local slash command printed, at `item`: quieter than Claude's
/// answers and set off from them by a rule, under the command's name. Its
/// text is selectable, as a message's is.
pub(super) fn command_output(
    view: &Entity<TaskView>,
    item: usize,
    command: Option<&str>,
    text: &str,
    cx: &mut App,
) -> AnyElement {
    let label = command.map_or_else(|| "Command output".to_owned(), |name| format!("/{name}"));
    let messages = view.read(cx).messages.clone();
    let state = messages.state(item, text, Shown::Markdown, cx);
    v_flex()
        .gap_1p5()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .text_sm()
        .text_color(cx.theme().muted_foreground)
        .child(
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .child(label),
        )
        .child(
            TextView::new(&state)
                .selectable(true)
                .plugin(markdown::Claude)
                // A style of its own stops the text taking its colour from
                // around it.
                .text_color(cx.theme().muted_foreground),
        )
        .into_any_element()
}
