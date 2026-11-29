//! The comment dialogs: Reply, with the comment it answers quoted over a
//! field that grows with the reply and sends on ⌘↵, and Delete comment,
//! which asks before the comment goes with its replies.

use std::cell::Cell;
use std::rc::Rc;

use ensemblr_core::review::CommentId;
use ensemblr_core::review::anchor::Placement;
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_ui::dialog::{self as dialog_kit, Kind, Size};
use ensemblr_ui::grow::GrowCap;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Entity, ParentElement as _, SharedString, Styled as _, Window, div,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::{ActiveTheme as _, WindowExt as _, v_flex};

use crate::state::review::ReviewState;
use crate::state::review::actions::toast;
use crate::strings::review::{checks as checks_words, dialogs as words, surface};

/// A line of the Reply field: 14 px text at the windows' 1.45 line height.
const REPLY_LINE: f32 = 14. * 1.45;

/// Opens a reply to `comment`.
pub(crate) fn reply(
    review: Entity<ReviewState>,
    comment: CommentId,
    window: &mut Window,
    cx: &mut App,
) {
    let cap = Rc::new(Cell::new(GrowCap::for_window(window, REPLY_LINE)));
    let input = cx.new(|cx| {
        TextareaState::new(window, cx)
            .placeholder_following(window, cx, || surface::REPLY_PLACEHOLDER)
            .submit_on_enter(false)
            .auto_grow(REPLY_ROWS, cap.get().rows().max(REPLY_ROWS))
    });
    let quoted = quote(&review, comment, cx);
    // One reply on its way at a time; the dialog stays until it lands.
    let sending = Rc::new(Cell::new(false));
    let title: SharedString = author_of(&review, comment, cx)
        .map_or_else(
            || String::from(surface::REPLY),
            |author| surface::reply_to(&author),
        )
        .into();
    // ⌘↵ sends from the field; Enter alone starts a new line.
    {
        // The callback gets its field as the emitter: holding a handle of
        // its own would keep the field alive after the dialog closes.
        let (review, sending) = (review.clone(), sending.clone());
        window
            .subscribe(&input, cx, move |field, event: &InputEvent, window, cx| {
                if matches!(
                    event,
                    InputEvent::PressEnter {
                        secondary: true,
                        ..
                    }
                ) {
                    send_reply(&review, comment, &field, &sending, window, cx);
                }
            })
            .detach();
    }
    let (field, shown) = (input.clone(), input.clone());
    dialog_kit::open(
        Kind::Form,
        Size::Medium,
        window,
        cx,
        move |dialog, window, cx| {
            // The words stay as sent until the daemon answers: a correction
            // typed meanwhile would close with the dialog, unsent.
            let held = sending.get();
            let (review, input, sending) = (review.clone(), input.clone(), sending.clone());
            // It grows with the reply to two fifths of the window, then scrolls.
            let mut grow = cap.get();
            grow.fit(&input, REPLY_LINE, window, cx);
            cap.set(grow);
            let send = Button::new("reply-send")
                .probe("reply-send")
                .dense()
                .primary()
                .label(surface::REPLY)
                .on_click(move |_, window, cx| {
                    send_reply(&review, comment, &input, &sending, window, cx);
                });
            let field = Textarea::new(&shown).disabled(held);
            (
                title.clone(),
                dialog
                    .children(
                        quoted
                            .as_ref()
                            .map(|(place, body)| quote_block(place, body, cx)),
                    )
                    .child(div().text_reading().child(field))
                    .footer(dialog_kit::footer(surface::CANCEL, send, false)),
            )
        },
    );
    // The dialog takes the keyboard as it opens, and a menu it came from
    // gives it back as it closes: the field takes it once both are done.
    window.defer(cx, move |window, cx| {
        field.update(cx, |field, cx| field.focus(window, cx));
    });
}

/// The least the reply field shows, in lines: room to write more than one.
const REPLY_ROWS: usize = 3;

/// The comment a reply answers: where it sits, and its words.
fn quote(
    review: &Entity<ReviewState>,
    comment: CommentId,
    cx: &App,
) -> Option<(SharedString, SharedString)> {
    let state = review.read(cx);
    let view = state
        .shown()
        .review
        .comments
        .iter()
        .find(|view| view.comment.id == comment)?;
    // Where the comment sits now, numbered as its thread row numbers it.
    let line = match view.placement {
        Placement::At { line } => Some(line),
        Placement::File | Placement::Outdated => view.comment.anchor.line,
    };
    let place = checks_words::place(view.comment.path.as_str(), line);
    Some((place.into(), view.comment.body.clone().into()))
}

/// Who wrote `comment`, as its thread names them.
fn author_of(review: &Entity<ReviewState>, comment: CommentId, cx: &App) -> Option<String> {
    let state = review.read(cx);
    let author = &state
        .shown()
        .review
        .comments
        .iter()
        .find(|view| view.comment.id == comment)?
        .comment
        .author;
    let session = match author {
        CommentAuthor::Agent { session } => state
            .app()
            .read(cx)
            .store()
            .sessions
            .get(session)
            .and_then(|summary| summary.name.clone()),
        _ => None,
    };
    Some(checks_words::author(author, session.as_deref()))
}

/// The quoted comment over the reply field, its words cut at four lines.
fn quote_block(place: &SharedString, body: &SharedString, cx: &App) -> gpui::Div {
    v_flex()
        .gap_1()
        .pl_3()
        .border_l_2()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_small()
                .font_family(cx.theme().mono_font_family.clone())
                .text_color(cx.theme().muted_foreground)
                .child(place.clone()),
        )
        .child(
            div()
                .text_body()
                .line_clamp(4)
                .text_ellipsis()
                .child(body.clone()),
        )
}

/// Sends the Reply dialog's text, when it has any and none is on its way,
/// and closes it once the daemon took it: a refusal keeps the words.
fn send_reply(
    review: &Entity<ReviewState>,
    comment: CommentId,
    input: &Entity<TextareaState>,
    sending: &Rc<Cell<bool>>,
    window: &mut Window,
    cx: &mut App,
) {
    let body = input.read(cx).value().trim().to_owned();
    if body.is_empty() || sending.replace(true) {
        return;
    }
    // The field is held from the next frame on, not the next unrelated one.
    window.refresh();
    let handle = window.window_handle();
    let sent = review.update(cx, |review, cx| review.reply(comment, body, cx));
    let (field, sending) = (input.downgrade(), sending.clone());
    cx.spawn(async move |cx| {
        let sent = sent.await;
        sending.set(false);
        match sent {
            // The field outlives the dialog only while it is open.
            Ok(_) if field.upgrade().is_some() => {
                let _closed = handle.update(cx, |_, window, cx| window.close_dialog(cx));
            }
            Ok(_) => {}
            Err(error) => {
                // Refused: the field takes the words again.
                let _gone = handle.update(cx, |_, window, _| window.refresh());
                cx.update(|cx| toast(handle, crate::state::toast::refusal(&error), cx));
            }
        }
    })
    .detach();
}

/// Asks before deleting `comment` with its replies.
pub(crate) fn delete_comment(
    review: Entity<ReviewState>,
    comment: CommentId,
    window: &mut Window,
    cx: &mut App,
) {
    dialog_kit::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let review = review.clone();
        alert
            .probe("delete-comment")
            .confirm()
            .title(words::DELETE_COMMENT_TITLE)
            .description(words::DELETE_COMMENT_BODY)
            .ok_text(surface::DELETE)
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(surface::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                review.update(cx, |review, cx| review.delete_comment(comment, handle, cx));
                true
            })
    });
}
