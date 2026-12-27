//! A prompt: the user's words verbatim in a bubble on the sunken step,
//! right-aligned, at most 80% of the column. Stored text sits as small
//! cards above it, which the app opens as it does a chip's file, pictures
//! as thumbnails and other files as chips under
//! it, but a file the words carry as a token is a chip in its place in them
//! ([`chips`]). Past [`PROMPT_LINES`](crate::timeline::model::PROMPT_LINES)
//! lines or [`PROMPT_CHARS`](crate::timeline::model::PROMPT_CHARS)
//! characters it is cut with Show more.
//! Branch from here is a ghost icon at the bubble's top left, shown while
//! the pointer is on the prompt's row or the keyboard on the icon, as an
//! earlier answer's Copy is; while its branch is on its way it spins and
//! takes no second press, and a branch that failed says why under the
//! prompt with Try again. A prompt on its way says "Sending…" under it; a
//! held one is faded with what it waits for; a refused one says why, with
//! its recoveries.

use std::path::Path;

use crate::tooltip::{Tip, Tipped as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px, relative,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, Sizable as _, h_flex, v_flex};

use super::{Column, ROW_GROUP, frame, notes, text, tiles};
use crate::focus::Reach as _;
use crate::parts::Dense as _;
use crate::probe::Probe as _;
use crate::state::Fill;
use crate::timeline::actions::{FilePlace, TextPart};
use crate::timeline::chips;
use crate::timeline::model::{
    Attachment, BranchState, Id, Prompt, PromptState, Stored, cut_prompt,
};
use crate::timeline::preset::Sending;
use crate::timeline::words;
use crate::type_ramp::TypeRamp as _;

/// The widest a bubble gets, and the cards, pictures and chips around it,
/// as a share of the column it is in: a narrow window's column too.
const BUBBLE: f32 = 0.8;

/// How faded a held prompt is.
const HELD_OPACITY: f32 = 0.6;

/// The prompt `prompt` at `id`.
pub(super) fn prompt(column: &Column, id: &Id, prompt: &Prompt, cx: &mut App) -> AnyElement {
    let key = id.key.clone();
    let shown = shown(prompt);
    let marked = chips::markdown(&prompt.text, &shown, &prompt.inline);
    let body = bubble(column, id, prompt, (&shown, &marked), cx);
    // A file drawn in the words isn't drawn again under them.
    let (pictures, files): (Vec<&Attachment>, Vec<&Attachment>) = prompt
        .attachments
        .iter()
        .enumerate()
        .filter(|(n, _)| !marked.inline.contains(n))
        .map(|(_, file)| file)
        .partition(|file| file.is_picture && !file.mentioned);
    let thumbnails: Vec<AnyElement> = pictures
        .iter()
        .enumerate()
        .map(|(n, file)| {
            let element = tiles::thumbnail(format!("sent-picture-{key}-{n}"), file, cx);
            wrap(column, id, &file.path, element, cx)
        })
        .collect();
    let chips = chips(column, id, &files, cx);
    let cards = (!prompt.stored.is_empty()).then(|| stored(column, id, &prompt.stored, cx));
    // As wide as the column in every state, so the bubble's share is of
    // the column.
    let content = v_flex()
        .w_full()
        .items_end()
        .gap_1()
        .pt_1()
        .when_some(prompt.sender.clone(), |message, sender| {
            let key = key.clone();
            message.child(
                div()
                    .debug_selector(move || format!("sender-{key}"))
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(sender),
            )
        })
        .children(cards)
        .when(!thumbnails.is_empty(), |message| {
            message.child(
                h_flex()
                    .max_w(relative(BUBBLE))
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .children(thumbnails),
            )
        })
        .children(body)
        .when(!chips.is_empty(), |message| {
            message.child(
                h_flex()
                    .max_w(relative(BUBBLE))
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .children(chips),
            )
        });
    let content = match &prompt.branch {
        BranchState::Failed(reason) => content.child(branch_failed(column, id, reason, cx)),
        BranchState::Idle | BranchState::Pending => content,
    };
    let shown = state_under(column, id, prompt, content, cx);
    match prompt.note.clone() {
        Some(note) => v_flex()
            .items_end()
            .gap_1()
            .child(shown)
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(note),
            )
            .into_any_element(),
        None => shown,
    }
}

/// The prompt's words as the bubble shows them: cut at
/// [`PROMPT_LINES`](crate::timeline::model::PROMPT_LINES) unless expanded.
fn shown(prompt: &Prompt) -> SharedString {
    match cut_prompt(&prompt.text) {
        Some(cut) if !prompt.expanded => cut.into(),
        _ => prompt.text.clone(),
    }
}

/// The bubble with the prompt's words `shown`, their tokens drawn as chips
/// in place (`marked`), and the branch button at its top left; `None` for
/// a prompt with no words.
fn bubble(
    column: &Column,
    id: &Id,
    prompt: &Prompt,
    (shown, marked): (&SharedString, &chips::Marked),
    cx: &mut App,
) -> Option<AnyElement> {
    if prompt.text.is_empty() {
        return None;
    }
    let long = cut_prompt(&prompt.text).is_some();
    // The app's own drawing marks the tokens itself, from the same words.
    let words = if column.actions.text.is_some() || marked.inline.is_empty() {
        text::text(column, id, TextPart::Prompt, shown, cx)
    } else {
        text::chipped(id, prompt, marked, cx)
    };
    let more = long.then(|| show_more(column, id, prompt.expanded, cx));
    let pending = prompt.branch == BranchState::Pending;
    let branch = column
        .actions
        .branch
        .clone()
        .filter(|_| prompt.can_branch)
        .map(|branch| {
            let id = id.clone();
            let button = Button::new(frame::element_id("branch", &id))
                .ghost()
                .dense()
                // On its way, the marks' spinner in the icon's place.
                .map(|button| {
                    if pending {
                        button.child(crate::status_mark::spinner(
                            crate::icon_size::INLINE,
                            cx.theme().muted_foreground,
                        ))
                    } else {
                        button.icon(frame::Drawn::GitBranch)
                    }
                })
                .disabled(pending)
                .tip(words::BRANCH_TIP)
                // At rest it waits for the pointer on the row or the
                // keyboard on it; on its way it shows.
                .when(!pending, |button| {
                    button
                        .opacity(0.)
                        .group_hover(ROW_GROUP, |style| style.opacity(1.))
                        .focus(|style| style.opacity(1.))
                })
                .on_click({
                    let id = id.clone();
                    move |_, window, cx| branch(&id, window, cx)
                });
            div()
                .id(frame::element_id("branch-slot", &id))
                .flex_none()
                .aria_label(words::BRANCH)
                .aria_description(words::BRANCH_DESCRIPTION)
                .child(button)
        });
    let key = id.key.clone();
    Some(
        // The row is the column's width, so the bubble's share is of the
        // column, and the bubble shrinks with it and wraps its words.
        h_flex()
            .w_full()
            .justify_end()
            .items_start()
            .gap_1()
            .children(branch)
            .child(
                v_flex()
                    .probe(format!("prompt-{key}"))
                    .debug_selector(move || format!("user-message-{key}"))
                    .min_w_0()
                    .max_w(relative(BUBBLE))
                    .px_4()
                    .py_2()
                    .rounded_xl()
                    .bg(cx.theme().secondary)
                    .child(words)
                    .children(more),
            )
            .into_any_element(),
    )
}

/// Why the last Session branch from this prompt failed, with Try again,
/// under the bubble.
fn branch_failed(column: &Column, id: &Id, reason: &SharedString, cx: &App) -> AnyElement {
    let retry = column.actions.branch.clone().map(|branch| {
        let id = id.clone();
        Button::new(frame::element_id("branch-retry", &id))
            .link()
            .dense()
            .label(words::TRY_AGAIN)
            .on_click(move |_, window, cx| branch(&id, window, cx))
    });
    let key = id.key.clone();
    h_flex()
        .debug_selector(move || format!("branch-failed-{key}"))
        .max_w(relative(BUBBLE))
        .flex_wrap()
        .justify_end()
        .gap_2()
        .text_small()
        .child(
            div()
                .text_color(cx.theme().danger)
                .child(SharedString::from(format!(
                    "{}: {reason}",
                    words::BRANCH_FAILED
                ))),
        )
        .children(retry)
        .into_any_element()
}

/// Show more under a cut prompt, or Show less under an expanded one.
fn show_more(column: &Column, id: &Id, expanded: bool, cx: &App) -> AnyElement {
    let toggle = column.actions.toggle.clone();
    let id = id.clone();
    div()
        .pt_1()
        .child(
            Button::new(frame::element_id("show-more", &id))
                .link()
                .dense()
                .label(if expanded {
                    words::SHOW_LESS
                } else {
                    words::SHOW_MORE
                })
                .when_some(toggle, |button, toggle| {
                    button.on_click(move |_, window, cx| toggle(&id, window, cx))
                }),
        )
        .text_color(cx.theme().muted_foreground)
        .into_any_element()
}

/// The stored texts sent with a prompt, as small cards: each its name and
/// two lines of preview, each cut on its own, and its file with what the
/// app adds to it, as a chip's is ([`wrap`]).
fn stored(column: &Column, id: &Id, stored: &[Stored], cx: &mut App) -> Div {
    let cards: Vec<AnyElement> = stored
        .iter()
        .enumerate()
        .map(|(n, stored)| {
            let selector = format!("stored-{}-{n}", id.key);
            let card = stored_card(&selector, stored, cx);
            wrap(column, id, &stored.path, card, cx)
        })
        .collect();
    h_flex()
        .max_w(relative(BUBBLE))
        .flex_wrap()
        .justify_end()
        .gap_2()
        .children(cards)
}

/// One stored text's card, drawn with a chip's pointer, hover and its
/// path's tooltip.
fn stored_card(selector: &str, stored: &Stored, cx: &App) -> AnyElement {
    let debug = selector.to_owned();
    v_flex()
        .id(SharedString::from(selector.to_owned()))
        .debug_selector(move || debug)
        .reachable()
        .cursor_pointer()
        .tip(Tip::code(stored.path.display().to_string()))
        .w(px(160.))
        .px_2()
        .py_1()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .hover(|style| style.bg(Fill::Hover.color(cx)))
        .text_small()
        .child(
            div()
                .truncate()
                .text_color(cx.theme().foreground)
                .child(stored.name.clone()),
        )
        .children(stored.preview.lines().take(2).map(|line| {
            div()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().muted_foreground)
                .child(SharedString::from(line.to_owned()))
        }))
        .into_any_element()
}

/// The files a prompt carries that aren't pictures, then those it mentions,
/// as chips.
fn chips(column: &Column, id: &Id, files: &[&Attachment], cx: &mut App) -> Vec<AnyElement> {
    let (mut sent, mut mentioned) = (0, 0);
    files
        .iter()
        .map(|file| {
            let selector = if file.mentioned {
                mentioned += 1;
                format!("mentioned-{}-{}", id.key, mentioned - 1)
            } else {
                sent += 1;
                format!("sent-{}-{}", id.key, sent - 1)
            };
            let chip = tiles::attachment_chip(&selector, file, cx);
            let chip = wrap(column, id, &file.path, chip, cx);
            div()
                .flex_none()
                .max_w_full()
                .debug_selector(move || selector)
                .child(chip)
                .into_any_element()
        })
        .collect()
}

/// `element`, a prompt's file at `path`, with what the app adds to it.
fn wrap(column: &Column, id: &Id, path: &Path, element: AnyElement, cx: &mut App) -> AnyElement {
    match &column.actions.wrap_file {
        Some(wrap) => wrap(id, path, FilePlace::Attachment, element, cx),
        None => element,
    }
}

/// `content`, the bubble of `prompt` on the line `id` of `column`, with what
/// its state says under it, muted as the theme of `cx` writes it, with a
/// failed send's recovery controls. Returns it.
fn state_under(
    column: &Column,
    id: &Id,
    prompt: &Prompt,
    content: Div,
    cx: &mut App,
) -> AnyElement {
    let muted = |text: SharedString| {
        h_flex()
            .gap_1()
            .text_small()
            .text_color(cx.theme().muted_foreground)
            .child(text)
    };
    let below = match &prompt.state {
        PromptState::Sent => return content.into_any_element(),
        PromptState::Sending if column.preset.sending == Sending::WorkingRow => {
            return content.into_any_element();
        }
        PromptState::Sending => muted(words::SENDING.into()).into_any_element(),
        PromptState::Held(wait) => {
            return v_flex()
                .items_end()
                .gap_1()
                .debug_selector(|| "held-message".to_owned())
                .child(content.opacity(HELD_OPACITY))
                .child(
                    h_flex()
                        .gap_1()
                        .text_small()
                        .text_color(cx.theme().muted_foreground)
                        .child(Icon::new(gpui::assets::IconName::Clock).xsmall())
                        .child(wait.clone()),
                )
                .into_any_element();
        }
        PromptState::Unsent { note, recoveries } => {
            notes::unsent(column, id, note, recoveries, cx).into_any_element()
        }
        PromptState::Refused { reason, recoveries } => {
            notes::not_sent(column, id, reason, recoveries, cx).into_any_element()
        }
    };
    v_flex()
        .items_end()
        .gap_1()
        .child(content)
        .child(below)
        .into_any_element()
}
