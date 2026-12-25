//! The comment dialogs: Reply, with the comment it answers quoted over a
//! field that grows with the reply and sends on ⌘↵, and Delete comment,
//! which asks before the comment goes with its replies.

use ensemblr_core::review::CommentId;
use ensemblr_core::review::anchor::Placement;
use ensemblr_core::review::comment::CommentAuthor;
use ensemblr_ui::dialog::{self as dialog_kit, Dialog, Question, Size};
use ensemblr_ui::grow::GrowCap;
use ensemblr_ui::language::FollowsLanguage as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, IntoElement,
    ParentElement as _, Render, SharedString, Styled as _, Subscription, Task, Window, div,
};
use gpui_component::button::ButtonVariant;
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::{ActiveTheme as _, v_flex};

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
    let cap = GrowCap::for_window(window, REPLY_LINE);
    let input = cx.new(|cx| {
        TextareaState::new(window, cx)
            .placeholder_following(window, cx, || surface::REPLY_PLACEHOLDER)
            .submit_on_enter(false)
            .auto_grow(REPLY_ROWS, cap.rows().max(REPLY_ROWS))
    });
    let quoted = quote(&review, comment, cx);
    let title: SharedString = author_of(&review, comment, cx)
        .map_or_else(
            || String::from(surface::REPLY),
            |author| surface::reply_to(&author),
        )
        .into();
    let view = cx.new(|cx| {
        // ⌘↵ sends from the field; Enter alone starts a new line.
        let chord = cx.subscribe_in(&input, window, |_, _, event: &InputEvent, window, cx| {
            if matches!(
                event,
                InputEvent::PressEnter {
                    secondary: true,
                    ..
                }
            ) {
                dialog_kit::submit(window, cx);
            }
        });
        Reply {
            review,
            comment,
            input,
            cap,
            title,
            quoted,
            _chord: chord,
        }
    });
    dialog_kit::open_view(Size::Medium, &view, window, cx);
}

/// The Reply dialog.
struct Reply {
    review: Entity<ReviewState>,
    comment: CommentId,
    input: Entity<TextareaState>,
    /// How tall the field may grow in this window.
    cap: GrowCap,
    title: SharedString,
    /// The comment it answers: where it sits, and its words.
    quoted: Option<(SharedString, SharedString)>,
    _chord: Subscription,
}

impl Render for Reply {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        // It grows with the reply to two fifths of the window, then scrolls.
        self.cap.fit(&self.input, REPLY_LINE, window, cx);
        // The words stay as sent until the daemon answers: a correction typed
        // meanwhile would close with the dialog, unsent.
        let held = dialog_kit::working(cx.entity_id());
        v_flex()
            .children(
                self.quoted
                    .as_ref()
                    .map(|(place, body)| quote_block(place, body, cx)),
            )
            .child(
                div()
                    .text_reading()
                    .child(Textarea::new(&self.input).disabled(held)),
            )
    }
}

impl Dialog for Reply {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(self.title.clone())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(surface::REPLY.into())
    }

    fn first(&self, cx: &App) -> Option<FocusHandle> {
        Some(self.input.focus_handle(cx))
    }

    /// Sends the field's text, when it has any, and closes once the daemon
    /// took it: a refusal is a toast and keeps the words.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let body = self.input.read(cx).value().trim().to_owned();
        if body.is_empty() {
            return Task::ready(Ok(false));
        }
        let handle = window.window_handle();
        let comment = self.comment;
        let sent = self
            .review
            .update(cx, |review, cx| review.reply(comment, body, cx));
        cx.spawn(async move |_, cx| {
            let sent = sent.await;
            if let Err(error) = &sent {
                let said = crate::state::toast::refusal(error);
                cx.update(|cx| toast(handle, said, cx));
            }
            Ok(sent.is_ok())
        })
    }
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

/// Asks before deleting `comment` with its replies.
pub(crate) fn delete_comment(
    review: Entity<ReviewState>,
    comment: CommentId,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = Some(window.window_handle());
    dialog_kit::confirm(
        Question {
            title: words::DELETE_COMMENT_TITLE.into(),
            description: words::DELETE_COMMENT_BODY.into(),
            ok: surface::DELETE.into(),
            variant: ButtonVariant::Danger,
        },
        move |cx| {
            review.update(cx, |review, cx| review.delete_comment(comment, handle, cx));
        },
        window,
        cx,
    );
}
