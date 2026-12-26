//! A thread under its line (plan §3.2): who wrote it (You, the agent's
//! Session, @login, stamped by the daemon), when, its body and replies as
//! Markdown, and its actions; a resolved one collapses to one struck-
//! through line. GitHub's are read-only with Open on GitHub. Under it,
//! the composer: ⌘↵ posts, Escape cancels.

use ensemblr_core::review::anchor::Side;
use ensemblr_core::review::comment::{Comment, CommentAuthor};
use ensemblr_core::review::pr::ForgeThread;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::parts::PrimaryAction as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::{Enter, Escape, Textarea};
use gpui_component::text::TextView;
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

use super::{CodeSurface, Under};
use crate::command::review::{COMPOSER_CONTEXT, ReviewCommand, SubmitComment};
use crate::model::review::diff_rows::Note;
use crate::state::review::code_doc::Composer;
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::review::{self as review_words, checks as checks_words, surface as words};
use crate::ui::review::commands::on_thread;
use crate::ui::review::parts;

/// What a thread shows, Ensemblr's or GitHub's.
struct Shown {
    id: String,
    author: String,
    at: i64,
    body: String,
    replies: Vec<(String, i64, String)>,
    /// What the collapsed card's pill says, once resolved.
    resolved: Option<String>,
    thread: ThreadRef,
    own: bool,
    /// The side its line is on; GitHub's threads are on the new side.
    side: Side,
}

/// The thread `note` names, under its line's text column.
pub(super) fn thread(
    surface: &Entity<CodeSurface>,
    review: &Entity<ReviewState>,
    note: Note,
    under: Under,
    cx: &App,
) -> AnyElement {
    let state = review.read(cx);
    let shown = match note {
        Note::Local(index) => state
            .shown()
            .review
            .comments
            .get(index)
            .map(|view| local(&view.comment, review, cx)),
        Note::Github(index) => state
            .shown()
            .review
            .github
            .threads
            .get(index)
            .and_then(github),
    };
    let Some(shown) = shown else {
        return gpui::Empty.into_any_element();
    };
    let now = i64::try_from(ensemblr_ui::clock::now_ms(cx)).unwrap_or(i64::MAX);
    let card = match &shown.resolved {
        Some(label) => collapsed(&shown, label, review, cx),
        None => open(&shown, now, review, cx),
    };
    let (menu, thread) = (surface.clone(), shown.thread.clone());
    under
        .frame(shown.side, card, cx)
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            cx.stop_propagation();
            let thread = thread.clone();
            menu.update(cx, |surface, cx| {
                surface.open_thread_menu(thread, event.position, window, cx);
            });
        })
        .into_any_element()
}

/// One of Ensemblr's comments.
fn local(comment: &Comment, review: &Entity<ReviewState>, cx: &App) -> Shown {
    let name = |author: &CommentAuthor| {
        let session = match author {
            CommentAuthor::Agent { session } => review
                .read(cx)
                .app()
                .read(cx)
                .store()
                .sessions
                .get(session)
                .and_then(|summary| summary.name.clone()),
            _ => None,
        };
        checks_words::author(author, session.as_deref())
    };
    Shown {
        id: comment.id.to_string(),
        author: name(&comment.author),
        at: comment.at,
        body: comment.body.clone(),
        replies: comment
            .replies
            .iter()
            .map(|reply| (name(&reply.author), reply.at, reply.body.clone()))
            .collect(),
        resolved: comment
            .resolved
            .as_ref()
            .map(|resolution| words::resolved(&name(&resolution.by))),
        thread: ThreadRef::Local(comment.id),
        own: comment.author == CommentAuthor::User,
        side: comment.anchor.side,
    }
}

/// One of the forge's threads, read-only; `None` for one with no comment.
/// The forge doesn't say who resolved one, so its pill names nobody.
fn github(thread: &ForgeThread) -> Option<Shown> {
    let (first, rest) = thread.comments.split_first()?;
    Some(Shown {
        id: first.url.clone(),
        author: format!("@{}", first.login),
        at: first.at,
        body: first.body.clone(),
        replies: rest
            .iter()
            .map(|reply| (format!("@{}", reply.login), reply.at, reply.body.clone()))
            .collect(),
        resolved: thread
            .resolved
            .then(|| checks_words::RESOLVED.get().to_owned()),
        thread: ThreadRef::Github(first.url.clone()),
        own: false,
        side: thread.side,
    })
}

/// A card's frame.
fn card(cx: &App) -> gpui::Div {
    v_flex()
        .max_w(px(720.))
        .px_3()
        .py_2()
        .gap_1()
        .rounded_lg()
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().popover)
        .font_family(cx.theme().font_family.clone())
}

/// An action on the thread.
fn action(
    id: &str,
    label: impl Into<SharedString>,
    command: ReviewCommand,
    thread: &ThreadRef,
    review: &Entity<ReviewState>,
) -> Button {
    let label: SharedString = label.into();
    let (review, thread) = (review.clone(), thread.clone());
    Button::new(SharedString::from(format!("{id}-{label}")))
        .ghost()
        .dense()
        .label(label)
        .on_click(move |_, window, cx| on_thread(command, &review, &thread, window, cx))
}

/// An unresolved thread: header, body, replies, actions.
fn open(shown: &Shown, now: i64, review: &Entity<ReviewState>, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let head = |author: &str, at: i64| {
        h_flex()
            .gap_2()
            .text_small()
            .child(
                div()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(cx.theme().foreground)
                    .child(author.to_owned()),
            )
            .child(div().text_color(muted).child(review_words::ago(at, now)))
    };
    let body = |id: String, text: &str| {
        div().text_body().child(
            TextView::markdown(SharedString::from(id), text.to_owned())
                .on_link_click(ensemblr_ui::markdown::open_address),
        )
    };
    let github = matches!(shown.thread, ThreadRef::Github(_));
    let actions = if github {
        h_flex()
            .gap_1()
            .child(action(
                &shown.id,
                words::on_forge(crate::model::review::checks::forge_of(
                    review.read(cx).shown().checks.as_deref(),
                )),
                ReviewCommand::OpenOnGithub,
                &shown.thread,
                review,
            ))
            .child(action(
                &shown.id,
                words::TO_CHAT.get(),
                ReviewCommand::AddCommentToChat,
                &shown.thread,
                review,
            ))
    } else {
        h_flex()
            .gap_1()
            .child(action(
                &shown.id,
                words::REPLY.get(),
                ReviewCommand::ReplyToComment,
                &shown.thread,
                review,
            ))
            .child(action(
                &shown.id,
                words::RESOLVE.get(),
                ReviewCommand::ResolveComment,
                &shown.thread,
                review,
            ))
            .child(action(
                &shown.id,
                words::TO_CHAT.get(),
                ReviewCommand::AddCommentToChat,
                &shown.thread,
                review,
            ))
            .when(shown.own, |row| {
                row.child(crate::ui::destructive::ghost(
                    action(
                        &shown.id,
                        words::DELETE.get(),
                        ReviewCommand::DeleteComment,
                        &shown.thread,
                        review,
                    ),
                    cx,
                ))
            })
    };
    card(cx)
        .child(head(&shown.author, shown.at))
        .child(body(format!("thread-{}", shown.id), &shown.body))
        .children(
            shown
                .replies
                .iter()
                .enumerate()
                .map(|(index, (author, at, text))| {
                    v_flex()
                        .pl_3()
                        .gap_1()
                        .child(head(author, *at))
                        .child(body(format!("reply-{}-{index}", shown.id), text))
                }),
        )
        .child(actions.ml(px(-6.)))
        .into_any_element()
}

/// A resolved thread: one muted line under its pill saying `label`, and
/// Reopen for Ensemblr's own.
fn collapsed(shown: &Shown, label: &str, review: &Entity<ReviewState>, cx: &App) -> AnyElement {
    let first = shown.body.lines().next().unwrap_or_default().to_owned();
    let local = matches!(shown.thread, ThreadRef::Local(_));
    card(cx)
        .py_1()
        .child(
            h_flex()
                .gap_2()
                .text_small()
                .text_color(cx.theme().muted_foreground)
                .child(parts::pill(parts::Tone::Finished, label.to_owned(), cx))
                .child(div().flex_1().min_w_0().truncate().child(first))
                .when(local, |row| {
                    row.child(action(
                        &shown.id,
                        words::REOPEN.get(),
                        ReviewCommand::ResolveComment,
                        &shown.thread,
                        review,
                    ))
                }),
        )
        .into_any_element()
}

/// The composer, under its line or at the top for the file.
pub(super) fn composer(
    surface: &Entity<CodeSurface>,
    composer: &Composer,
    under: Under,
    cx: &App,
) -> AnyElement {
    let (cancel, submit) = (surface.clone(), surface.clone());
    let escape = surface.clone();
    let chord = crate::strings::commands::chord("secondary-enter");
    let card = card(cx)
        .key_context(COMPOSER_CONTEXT)
        .capture_action(move |action: &Enter, window, cx| {
            if action.secondary {
                cx.stop_propagation();
                window.dispatch_action(Box::new(SubmitComment), cx);
            }
        })
        .capture_action(move |_: &Escape, window, cx| {
            cx.stop_propagation();
            escape.update(cx, |surface, cx| surface.cancel_comment(window, cx));
        })
        .when(composer.line.is_none(), |card| {
            card.child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::ON_FILE),
            )
        })
        .child(
            div()
                .text_body()
                // Held while it is on its way: a correction typed meanwhile
                // would close with the composer, unsent.
                .child(
                    Textarea::new(&composer.input)
                        .appearance(false)
                        .disabled(composer.sending),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .child(div().flex_1())
                .child(parts::quiet(chord, cx).px_0().py_0().text_small())
                .child(
                    Button::new("composer-cancel")
                        .dense()
                        .outline()
                        .label(words::CANCEL)
                        .on_click(move |_, window, cx| {
                            cancel.update(cx, |surface, cx| {
                                surface.cancel_comment(window, cx);
                            });
                        }),
                )
                .child(
                    Button::new("composer-post")
                        .dense()
                        .primary_action(!composer.sending, cx)
                        .label(if composer.sending {
                            words::POSTING
                        } else {
                            words::POST
                        })
                        .on_click(move |_, window, cx| {
                            submit.update(cx, |surface, cx| {
                                surface.submit_comment(window, cx);
                            });
                        }),
                ),
        );
    under.frame(composer.side, card, cx).into_any_element()
}

#[cfg(test)]
mod tests {
    use ensemblr_core::review::anchor::Side;
    use ensemblr_core::review::pr::{ForgeComment, ForgeThread};

    use super::github;

    #[test]
    fn a_resolved_forge_thread_names_no_resolver() {
        let thread = ForgeThread {
            path: None,
            line: None,
            original_line: None,
            side: Side::New,
            resolved: true,
            outdated: false,
            comments: vec![ForgeComment {
                login: "alice".to_owned(),
                body: "Off by one?".to_owned(),
                url: "https://github.com/o/r/pull/1#discussion_r1".to_owned(),
                at: 0,
            }],
        };

        let shown = github(&thread).expect("it has a comment");

        assert_eq!(shown.resolved.as_deref(), Some("Resolved"));
    }
}
