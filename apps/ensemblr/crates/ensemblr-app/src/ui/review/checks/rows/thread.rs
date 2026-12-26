//! A comment thread in the Checks tab: one 28 px line (its author and an
//! excerpt) that opens, one at a time, to its whole body and its actions.

use ensemblr_client::ReviewView;
use ensemblr_core::forge::Forge;
use ensemblr_core::review::anchor::Placement;
use ensemblr_ui::focus::Reach as _;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, h_flex, v_flex};

use super::super::ChecksTab;
use super::provider_mark;
use crate::command::review::ReviewCommand;
use crate::model::review::checks::{excerpt, forge_of};
use crate::state::review::{ReviewState, ThreadRef};
use crate::strings::review::checks as words;
use crate::strings::review::surface;
use crate::ui::reveal::Reveal;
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
        forge: shown_forge(review, cx),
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
        forge: shown_forge(review, cx),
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
    forge: Option<Forge>,
}

/// The forge of the Workspace `review` shows.
fn shown_forge(review: &Entity<ReviewState>, cx: &App) -> Option<Forge> {
    forge_of(review.read(cx).shown().checks.as_deref())
}

/// The widest an author's name grows before it is cut.
const AUTHOR_MOST: f32 = 112.;

/// A thread's row: one 28 px line, its author and an excerpt; or, the open
/// one, that line over its whole body and its actions. A click opens or
/// closes it, a right click opens its menu.
fn note_row(
    tab: &Entity<ChecksTab>,
    review: &Entity<ReviewState>,
    note: &Note,
    cx: &App,
) -> AnyElement {
    let expanded = tab.read(cx).is_expanded(&note.thread);
    let (toggle, menu, hover) = (tab.clone(), tab.clone(), review.clone());
    let (opened, thread, hovered) = (
        note.thread.clone(),
        note.thread.clone(),
        note.thread.clone(),
    );
    let group = SharedString::from(format!("thread-row-{}", note.id));
    v_flex()
        .id(ElementId::from(SharedString::from(note.id.clone())))
        .group(group.clone())
        .probe(format!("thread-{}", note.author))
        .mx_1()
        .px_2()
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(parts::hover_fill(cx)))
        .when(expanded, |row| row.pb_2().bg(parts::hover_fill(cx)))
        .child(line(review, note, expanded, group, cx))
        .when(expanded, |row| {
            row.child(div().text_small().child(note.body.clone()))
                .child(actions(review, note, cx))
        })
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

/// The thread's line: its author's mark and name, then its words run
/// together (its place, once it is open), its pills, and under the
/// pointer Add to chat and Open diff.
fn line(
    review: &Entity<ReviewState>,
    note: &Note,
    expanded: bool,
    group: SharedString,
    cx: &App,
) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let text = if expanded {
        div()
            .font_family(cx.theme().mono_font_family.clone())
            .child(note.place.clone())
    } else {
        div()
            .when(note.resolved, gpui::Styled::line_through)
            .child(excerpt(&note.body))
    };
    h_flex()
        .h(px(parts::ROW))
        .gap_2()
        .text_small()
        .child(author_mark(note, cx))
        .child(
            div()
                .flex_none()
                .max_w(px(AUTHOR_MOST))
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .when(note.resolved, |author| author.text_color(muted))
                .child(note.author.clone()),
        )
        .child(text.flex_1().min_w_0().truncate().text_color(muted))
        .when(note.outdated, |row| {
            row.child(parts::pill(parts::Tone::Neutral, words::OUTDATED, cx))
        })
        .when(note.resolved, |row| {
            row.child(parts::pill(parts::Tone::Finished, words::RESOLVED, cx))
        })
        .child(Reveal::new(
            SharedString::from(format!("thread-tools-{}", note.id)),
            group,
            hover_tools(review, note),
        ))
        .into_any_element()
}

/// Who wrote it, as a mark: GitHub's provider mark, or Ensemblr's speech
/// bubble.
fn author_mark(note: &Note, cx: &App) -> AnyElement {
    if matches!(note.thread, ThreadRef::Github(_)) {
        return provider_mark(note.forge, cx);
    }
    Icon::default()
        .path("icons/message-square.svg")
        .size_3p5()
        .flex_none()
        .text_color(cx.theme().muted_foreground)
        .into_any_element()
}

/// Add to chat and Open diff, shown under the pointer; their clicks are
/// theirs, not the row's.
fn hover_tools(review: &Entity<ReviewState>, note: &Note) -> impl IntoElement {
    let (chat, thread) = (review.clone(), note.thread.clone());
    let to_chat = Button::new(SharedString::from(format!("thread-chat-{}", note.id)))
        .ghost()
        .dense()
        .icon(Icon::default().path("icons/message-square-plus.svg"))
        .tip(surface::TO_CHAT)
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            commands::on_thread(ReviewCommand::AddCommentToChat, &chat, &thread, window, cx);
        });
    let diff = note.path.clone().map(|path| {
        let review = review.clone();
        Button::new(SharedString::from(format!("thread-diff-{}", note.id)))
            .ghost()
            .dense()
            .icon(Icon::default().path("icons/file-diff.svg"))
            .tip(surface::OPEN_DIFF)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                commands::on_root_file(ReviewCommand::OpenDiff, &review, path.clone(), window, cx);
            })
    });
    h_flex().flex_none().child(to_chat).children(diff)
}

/// A thread action's button label, in sentence case: the same words as
/// its command, which menus and the palette show in Title Case.
fn button_label(command: ReviewCommand, resolved: bool, forge: Option<Forge>) -> SharedString {
    match command {
        ReviewCommand::ReplyToComment => surface::REPLY.get().into(),
        ReviewCommand::AddCommentToChat => surface::TO_CHAT.get().into(),
        ReviewCommand::ResolveComment if resolved => surface::REOPEN.get().into(),
        ReviewCommand::ResolveComment => surface::RESOLVE.get().into(),
        ReviewCommand::OpenOnGithub => surface::on_forge(forge).into(),
        _ => menus::item_label(command, resolved).into(),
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
        .label(button_label(command, note.resolved, note.forge))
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
                commands::on_root_file(ReviewCommand::OpenDiff, &review, path.clone(), window, cx);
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
