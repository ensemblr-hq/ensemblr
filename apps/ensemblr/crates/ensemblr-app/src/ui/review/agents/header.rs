//! A worktree group's header in the Agents tab (phase 21, ADR 0206): the
//! worktree's glyph and name, its state mark, and for a live child its
//! Merge, Discard, Open terminal here and Reveal actions; under it the
//! branch, how far it is from the root, its uncommitted files, and the last
//! merge back's refusal in plain words. A worktree has no colour of its own:
//! the fork glyph, then its name.

use std::path::PathBuf;

use ensemblr_core::WorkspaceId;
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use ensemblr_ui::{space, status_mark as marks};
use gpui::{
    AnyElement, App, Entity, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, Styled as _, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::{ActiveTheme as _, Disableable as _, Icon, IconName, h_flex, v_flex};

use super::dialogs::{self, Choice, Pick};
use super::{INSET, PAD, TEXT_INDENT};
use crate::model::agents::worktrees::{Group, Header, WorktreeMark};
use crate::state::app::AppState;
use crate::state::review::ReviewState;
use crate::strings::child_worktrees as words;
use crate::ui::status_mark::TAB_ICON;

/// What a header acts through.
pub(super) struct Reach<'a> {
    /// The Workspace the groups are of.
    pub(super) workspace: WorkspaceId,
    /// Merging and discarding go through the review state.
    pub(super) review: &'a Entity<ReviewState>,
    /// Terminals and the folder's place come from the app.
    pub(super) app: &'a Entity<AppState>,
}

/// `group`'s header and, under a live child's, its last refusal.
pub(super) fn header(group: &Group, reach: &Reach<'_>, cx: &App) -> Option<AnyElement> {
    let head = group.header.as_ref()?;
    let theme = cx.theme();
    let (foreground, muted) = (theme.foreground, theme.muted_foreground);
    let glyph = Icon::default()
        .path(if head.worktree.is_some() {
            "icons/git-fork.svg"
        } else {
            "icons/git-branch.svg"
        })
        .size(px(TAB_ICON))
        .text_color(muted)
        .flex_none();
    let title = h_flex()
        .w_full()
        .gap_2()
        .items_center()
        .child(glyph)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_body()
                .font_weight(FontWeight::MEDIUM)
                .text_color(foreground)
                .child(SharedString::from(head.name.clone())),
        )
        .children(head.mark.map(|mark| state_mark(head, mark, cx)))
        .children(actions(head, reach, cx));
    let branch = div()
        .w_full()
        .pl(px(TEXT_INDENT))
        .truncate()
        .text_small()
        .font_family(theme.mono_font_family.clone())
        .text_color(muted)
        .child(SharedString::from(head.branch.clone()));
    let numbers = numbers(head).map(|line| {
        div()
            .w_full()
            .pl(px(TEXT_INDENT))
            .truncate()
            .text_small()
            .text_color(muted)
            .child(SharedString::from(line))
    });
    Some(
        v_flex()
            .w_full()
            .px(px(INSET + PAD))
            .pt(px(space::INLINE))
            .pb(px(space::TIGHT))
            .child(title)
            .child(branch)
            .children(numbers)
            .children(refusal(group, cx))
            .into_any_element(),
    )
}

/// "3 ahead · 1 behind · 2 uncommitted files", hidden piece by piece while
/// unknown.
fn numbers(head: &Header) -> Option<String> {
    let parts: Vec<String> = words::drift(head.ahead, head.behind)
        .into_iter()
        .chain(
            head.dirty
                .filter(|files| *files > 0)
                .map(words::uncommitted),
        )
        .collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// The state mark of a child, with what it says in its tooltip.
fn state_mark(head: &Header, mark: WorktreeMark, cx: &App) -> AnyElement {
    let (shape, tone) = mark.look();
    let said = match mark {
        WorktreeMark::Idle => words::MARK_IDLE,
        WorktreeMark::Working => words::MARK_WORKING,
        WorktreeMark::Ready => words::MARK_READY,
        WorktreeMark::Conflicts => words::MARK_CONFLICTS,
        WorktreeMark::Merged => words::MARK_MERGED,
        WorktreeMark::Discarded => words::MARK_DISCARDED,
    };
    let id = head.worktree.map_or_else(String::new, |id| id.to_string());
    div()
        .id(SharedString::from(format!("worktree-mark-{id}")))
        .probe("worktree-mark")
        .flex_none()
        .tip(said)
        .child(marks::mark(shape, tone, cx))
        .into_any_element()
}

/// The four actions of a live child; none for the root or an ended child.
fn actions(head: &Header, reach: &Reach<'_>, cx: &App) -> Option<AnyElement> {
    let id = head.worktree.filter(|_| head.live())?;
    let pick = Pick {
        id,
        name: head.name.clone(),
        branch: head.branch.clone(),
    };
    let workspace = reach.workspace;
    let folder = reach
        .app
        .read(cx)
        .worktree_folder(workspace, &head.branch, cx);
    let (merge, discard) = (pick.clone(), pick);
    let (review_merge, review_discard) = (reach.review.clone(), reach.review.clone());
    let tool = |name: &'static str| {
        Button::new(SharedString::from(format!("worktree-{name}-{id}")))
            .probe(name)
            .ghost()
            .dense()
    };
    let terminal = terminal_button(tool("worktree-terminal"), workspace, folder.clone(), reach);
    let reveal = tool("worktree-reveal")
        .icon(IconName::FolderOpen)
        .tip(words::REVEAL_TIP)
        .disabled(!folder.as_ref().is_some_and(|(_, local)| *local))
        .on_click({
            let folder = folder.map(|(folder, _)| folder);
            move |_, _, cx| {
                if let Some(folder) = &folder {
                    cx.reveal_path(folder);
                }
            }
        });
    Some(
        h_flex()
            .flex_none()
            .gap_1()
            .child(
                tool("worktree-merge")
                    .icon(marks::Shape::Merged.icon())
                    .tip(words::MERGE_TIP)
                    .on_click(move |_, window, cx| {
                        dialogs::act(Choice::Merge, &review_merge, workspace, &merge, window, cx);
                    }),
            )
            .child(
                tool("worktree-discard")
                    .icon(Icon::default().path("icons/trash.svg"))
                    .tip(words::DISCARD_TIP)
                    .on_click(move |_, window, cx| {
                        dialogs::act(
                            Choice::Discard,
                            &review_discard,
                            workspace,
                            &discard,
                            window,
                            cx,
                        );
                    }),
            )
            .child(terminal)
            .child(reveal)
            .into_any_element(),
    )
}

/// The Open terminal here button: it types `cd` into a new Shell of the
/// Workspace; disabled while the child's folder isn't known.
fn terminal_button(
    button: Button,
    workspace: WorkspaceId,
    folder: Option<(PathBuf, bool)>,
    reach: &Reach<'_>,
) -> Button {
    let app = reach.app.clone();
    button
        .icon(Icon::default().path("icons/terminal.svg"))
        .tip(words::TERMINAL_TIP)
        .disabled(folder.is_none())
        .on_click(move |_, window, cx| {
            let Some((folder, _)) = &folder else {
                return;
            };
            let handle = Some(window.window_handle());
            app.update(cx, |app, cx| {
                app.open_terminal_in(workspace, folder, handle, cx).detach();
            });
        })
}

/// The last refused merge back under a live child's header: what went
/// wrong, then at most five files and "and N more".
fn refusal(group: &Group, cx: &App) -> Option<AnyElement> {
    let text = words::refusal(group.refusal.as_ref()?);
    let theme = cx.theme();
    let failed = ensemblr_ui::theme::hues(cx).failed_text;
    let files = text.files.iter().map(|file| {
        div()
            .w_full()
            .truncate()
            .font_family(theme.mono_font_family.clone())
            .text_color(theme.muted_foreground)
            .child(SharedString::from(file.clone()))
    });
    let more = text.more_line().map(|line| {
        div()
            .text_color(theme.muted_foreground)
            .child(SharedString::from(line))
    });
    Some(
        v_flex()
            .probe("worktree-refusal")
            .w_full()
            .pl(px(TEXT_INDENT))
            .pt(px(space::TIGHT))
            .gap(px(space::TIGHT))
            .text_small()
            .child(
                div()
                    .text_color(failed)
                    .child(SharedString::from(text.headline.clone())),
            )
            .children(files)
            .children(more)
            .into_any_element(),
    )
}
