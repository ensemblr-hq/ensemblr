//! A comment thread in the Checks tab: a compact row (author, place and a
//! three-line excerpt) that opens, one at a time, to its whole body and its
//! actions.

use ensemblr_client::ReviewView;
use ensemblr_core::review::anchor::Placement;
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    div,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, h_flex, v_flex};

use super::super::ChecksTab;
use crate::command::review::ReviewCommand;
use crate::model::review::checks::excerpt;
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::review::checks as words;
use crate::strings::review::surface;
use crate::ui::review::{commands, menus, parts};

/// One of Ensemblr's comments.
pub(super) fn comment(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    view: &ReviewView,
    index: usize,
    cx: &App,
) -> AnyElement {
    let Some(comment) = view.comments.get(index) else {
        return gpui::Empty.into_any_element();
    };
    let line = match comment.placement {
        Placement::At { line } => Some(line),
        Placement::File | Placement::Outdated => comment.comment.anchor.line,
    };
    let session = match &comment.comment.author {
        ensemblr_core::review::comment::CommentAuthor::Agent { session } => review
            .read(cx)
            .app()
            .read(cx)
            .store()
            .sessions
            .get(session)
            .and_then(|summary| summary.name.clone()),
        _ => None,
    };
    let note = Note {
        id: format!("comment-{}", comment.comment.id),
        author: words::author(&comment.comment.author, session.as_deref()),
        place: words::place(comment.comment.path.as_str(), line),
        body: comment.comment.body.clone(),
        resolved: comment.comment.resolved.is_some(),
        outdated: comment.placement == Placement::Outdated,
        thread: ThreadRef::Local(comment.comment.id),
        path: Some(comment.comment.path.clone()),
    };
    note_row(tab, review, &note, cx)
}

/// One of GitHub's threads.
pub(super) fn github(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    view: &ReviewView,
    index: usize,
    cx: &App,
) -> AnyElement {
    let Some(thread) = view.github.threads.get(index) else {
        return gpui::Empty.into_any_element();
    };
    let Some(first) = thread.comments.first() else {
        return gpui::Empty.into_any_element();
    };
    let note = Note {
        id: format!("github-{}", first.url),
        author: format!("@{}", first.login),
        place: thread
            .path
            .as_ref()
            .map_or_else(String::new, |path| words::place(path.as_str(), thread.line)),
        body: first.body.clone(),
        resolved: thread.resolved,
        outdated: thread.outdated,
        thread: ThreadRef::Github(first.url.clone()),
        path: thread.path.clone(),
    };
    note_row(tab, review, &note, cx)
}

/// What a comment row shows.
struct Note {
    id: String,
    author: String,
    place: String,
    body: String,
    resolved: bool,
    outdated: bool,
    thread: ThreadRef,
    path: Option<ensemblr_core::RepoPath>,
}

/// How many lines a compact thread's words take before the ellipsis.
const PREVIEW_LINES: usize = 3;

/// A thread's row: compact, its caption over a three-line excerpt; or, the
/// open one, its whole body and its actions. A click opens or closes it,
/// a right click opens its menu.
fn note_row(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    note: &Note,
    cx: &App,
) -> AnyElement {
    let muted = ensemblr_ui::ink::meta(cx);
    let expanded = tab.read(cx).is_expanded(&note.thread);
    let (toggle, menu, hover) = (tab.clone(), tab.clone(), review.clone());
    let (opened, thread, hovered) = (
        note.thread.clone(),
        note.thread.clone(),
        note.thread.clone(),
    );
    let body = if expanded {
        note.body.clone()
    } else {
        excerpt(&note.body)
    };
    let actions = expanded.then(|| actions(review, note, cx));
    v_flex()
        .id(ElementId::from(SharedString::from(note.id.clone())))
        .probe(format!("thread-{}", note.author))
        .mx_1()
        .mb_1()
        .px_2()
        .py_1()
        .gap_1()
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(parts::hover_fill(cx)))
        .when(expanded, |row| row.py_2().bg(parts::hover_fill(cx)))
        .child(caption(note, muted, cx))
        .child(
            div()
                .text_body()
                .when(!expanded, |body| {
                    body.line_clamp(PREVIEW_LINES).text_ellipsis()
                })
                .when(note.resolved, |body| body.text_color(muted))
                .child(body),
        )
        .children(actions)
        .on_hover(move |hovering, _, cx| {
            if *hovering {
                hover.update(cx, |review, _| review.set_thread(hovered.clone()));
            }
        })
        .on_click(move |_, _, cx| {
            let thread = opened.clone();
            toggle.update(cx, |tab, cx| tab.toggle_thread(thread, cx));
        })
        .on_mouse_down(MouseButton::Right, move |event, window, cx| {
            let thread = thread.clone();
            menu.update(cx, |tab, cx| {
                tab.open_menu(thread, event.position, window, cx);
            });
        })
        .reachable()
        .into_any_element()
}

/// Who and where, as a muted caption over the words, with the thread's
/// pills.
fn caption(note: &Note, muted: gpui::Hsla, cx: &App) -> AnyElement {
    h_flex()
        .gap_2()
        .text_small()
        .text_color(muted)
        .child(
            div()
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .child(note.author.clone()),
        )
        .children(note.path.as_ref().map(|path| {
            gpui_component::Icon::new(ensemblr_ui::file_icon::file(path.file_name()))
                .size(gpui::px(ensemblr_ui::icon_size::META))
                .flex_none()
        }))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family(cx.theme().mono_font_family.clone())
                .child(note.place.clone()),
        )
        .child(div().flex_1())
        .when(note.outdated, |row| {
            row.child(parts::pill(parts::Tone::Neutral, words::OUTDATED, cx))
        })
        .when(note.resolved, |row| {
            row.child(parts::pill(parts::Tone::Finished, words::RESOLVED, cx))
        })
        .into_any_element()
}

/// A thread action's button label, in sentence case: the same words as
/// its command, which menus and the palette show in Title Case.
fn button_label(command: ReviewCommand, resolved: bool) -> &'static str {
    match command {
        ReviewCommand::ReplyToComment => surface::REPLY,
        ReviewCommand::AddCommentToChat => surface::TO_CHAT,
        ReviewCommand::ResolveComment if resolved => surface::REOPEN,
        ReviewCommand::ResolveComment => surface::RESOLVE,
        ReviewCommand::OpenOnGithub => surface::ON_GITHUB,
        _ => menus::item_label(command, resolved),
    }
}

/// The open thread's actions: Ensemblr's can be replied to, added to the
/// chat and resolved; GitHub's added to the chat and opened there. Either
/// opens its file's diff.
fn actions(review: &Entity<ReviewState>, note: &Note, cx: &App) -> AnyElement {
    let github = matches!(note.thread, ThreadRef::Github(_));
    let commands: &[ReviewCommand] = if github {
        &[ReviewCommand::AddCommentToChat, ReviewCommand::OpenOnGithub]
    } else {
        &[
            ReviewCommand::ReplyToComment,
            ReviewCommand::AddCommentToChat,
            ReviewCommand::ResolveComment,
        ]
    };
    let busy = review.read(cx).busy();
    let buttons = commands.iter().map(|&command| {
        let (review, thread) = (review.clone(), note.thread.clone());
        Button::new(ElementId::from(SharedString::from(format!(
            "thread-action-{command:?}"
        ))))
        .dense()
        .label(button_label(command, note.resolved))
        .disabled(busy)
        .on_click(move |_, window, cx| {
            // The click is the button's, not the row's: the row stays open.
            cx.stop_propagation();
            commands::on_thread(command, &review, &thread, window, cx);
        })
    });
    let diff = note.path.clone().map(|path| {
        let review = review.clone();
        Button::new("thread-open-diff")
            .ghost()
            .dense()
            .label(surface::OPEN_DIFF)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                commands::on_file(ReviewCommand::OpenDiff, &review, path.clone(), window, cx);
            })
    });
    h_flex()
        .pt_1()
        .gap_2()
        .flex_wrap()
        .children(buttons)
        .children(diff)
        .into_any_element()
}
