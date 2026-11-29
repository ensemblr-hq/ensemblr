//! The Changes tab's tools at the tab strip's end: the grouping toggle,
//! then the source menu while All changes shows, or a chip naming the
//! source picked that goes back to All changes.

use ensemblr_client::DiscardScope;
use ensemblr_core::WorktreeId;
use ensemblr_core::review::DiffSource;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Anchor, AnyElement, App, Entity, IntoElement, ParentElement as _, SharedString, Styled as _,
    Window, div, px,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::DropdownMenu as _;
use gpui_component::{ActiveTheme as _, Icon, IconName, Selectable as _, h_flex};

use super::super::menus;
use super::ChangesTab;
use crate::command::review::ReviewCommand;
use crate::model::review::changes::Grouping;
use crate::state::review::ReviewState;
use crate::strings::child_worktrees as worktree_words;
use crate::strings::review::panel as words;
use crate::ui::review::agents::dialogs::live_children;

/// The widest the source chip grows before its label is cut.
const CHIP_MOST: f32 = 160.;

/// The tools for the tab strip's end while Changes shows; none before a
/// Workspace shows.
pub(crate) fn tools(tab: &Entity<ChangesTab>, cx: &App) -> Option<AnyElement> {
    let review = tab.read(cx).review.clone();
    let state = review.read(cx);
    let workspace = state.shown().workspace?;
    let (grouping, source) = (state.view().grouping, state.view().source);
    let source_tool = if source == DiffSource::AllChanges {
        source_menu(&review, workspace, cx).into_any_element()
    } else {
        chip(&review, workspace, source, cx)
    };
    Some(
        h_flex()
            .min_w_0()
            .gap_1()
            .children(worktree_picker(&review, workspace, cx))
            .child(grouping_toggle(&review, workspace, grouping))
            .child(source_tool)
            .into_any_element(),
    )
}

/// The worktree picker: Root, the default, and each live Child worktree.
/// It shows only while the Workspace has a child, and names the one picked
/// (a child's changes are read-only); that name is cut when the strip runs
/// short.
fn worktree_picker(
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    cx: &App,
) -> Option<AnyElement> {
    let state = review.read(cx);
    let children = live_children(state.app().read(cx), workspace);
    if children.is_empty() {
        return None;
    }
    let picked = state.view().worktree;
    let named = picked.and_then(|id| children.iter().find(|child| child.id == id));
    let label: Option<SharedString> = named.map(|child| child.name.clone().into());
    let review = review.clone();
    let button = Button::new("changes-worktree")
        .probe("changes-worktree")
        .when(label.is_some(), Button::outline)
        .when(label.is_none(), Button::ghost)
        .dense()
        .max_w_full()
        .icon(Icon::default().path("icons/git-fork.svg"))
        .when_some(label, Button::label)
        .tip(worktree_words::PICKER_TIP)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |popup, window, cx| {
            let pick = |worktree: Option<WorktreeId>| {
                let review = review.clone();
                move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                    review.update(cx, |review, cx| {
                        review.pick_worktree(workspace, worktree, cx);
                    });
                }
            };
            let mut menu = Menu::new().row(
                Row::new(worktree_words::PICKER_ROOT)
                    .checked(picked.is_none())
                    .on_click(pick(None)),
            );
            for child in &children {
                menu = menu.row(
                    Row::new(child.name.clone())
                        .checked(picked == Some(child.id))
                        .on_click(pick(Some(child.id))),
                );
            }
            menu.build(popup, window, cx)
        });
    Some(
        div()
            .min_w_0()
            .max_w(px(CHIP_MOST))
            .child(button)
            .into_any_element(),
    )
}

/// A click that sets the view's source to `source`.
fn set_source(
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    source: DiffSource,
) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
    let review = review.clone();
    move |_, _, cx| {
        review.update(cx, |review, cx| {
            review.update_view(workspace, |view| view.source = source, cx);
        });
    }
}

/// Flat or by folder: one icon that shows what a click turns it to.
fn grouping_toggle(
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    grouping: Grouping,
) -> impl IntoElement {
    let folders = grouping == Grouping::Folders;
    let (icon, tip, next) = if folders {
        ("icons/list.svg", words::SHOW_AS_LIST, Grouping::Flat)
    } else {
        (
            "icons/list-tree.svg",
            words::GROUP_BY_FOLDER,
            Grouping::Folders,
        )
    };
    let review = review.clone();
    Button::new("changes-grouping")
        .probe("changes-grouping")
        .ghost()
        .dense()
        .icon(Icon::default().path(icon))
        .selected(folders)
        .tip(tip)
        .on_click(move |_, _, cx| {
            review.update(cx, |review, cx| {
                review.update_view(workspace, |view| view.grouping = next, cx);
            });
        })
}

/// The source picked other than All changes: its short name, a click
/// going back to All changes. It is the one tool that gives way when the
/// strip runs short, its name cut rather than the tabs before it.
fn chip(
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    source: DiffSource,
    cx: &App,
) -> AnyElement {
    // The probe names the source, so a scene can tell which one it picked.
    let (label, mono, probe): (SharedString, bool, &str) = match source {
        DiffSource::Commit { commit } => (
            commit
                .to_string()
                .chars()
                .take(7)
                .collect::<String>()
                .into(),
            true,
            "changes-source-commit",
        ),
        DiffSource::Uncommitted | DiffSource::AllChanges => (
            words::UNCOMMITTED_SHORT.into(),
            false,
            "changes-source-uncommitted",
        ),
    };
    let mono_font = cx.theme().mono_font_family.clone();
    let button = Button::new("changes-source")
        .probe(probe)
        .outline()
        .dense()
        .max_w_full()
        .icon(Icon::new(IconName::Close).size_3())
        .when(mono, |chip| {
            chip.child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_family(mono_font)
                    .child(label.clone()),
            )
        })
        .when(!mono, |chip| chip.label(label.clone()))
        .tip(words::SHOW_ALL)
        .on_click(set_source(review, workspace, DiffSource::AllChanges));
    div()
        .min_w_0()
        .max_w(px(CHIP_MOST))
        .child(button)
        .into_any_element()
}

/// The source menu: All changes, Uncommitted, the branch's commits, and
/// Discard all uncommitted….
fn source_menu(
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    cx: &App,
) -> impl IntoElement {
    let state = review.read(cx);
    let commits = state.shown().commits.clone();
    let source = state.view().source;
    let review = review.clone();
    Button::new("changes-source")
        .probe("changes-source")
        .ghost()
        .dense()
        .icon(IconName::EllipsisVertical)
        .tip(words::CHOOSE_SOURCE)
        .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
            let set = |source| set_source(&review, workspace, source);
            let mut rows = Menu::new()
                .row(
                    Row::new(words::ALL_CHANGES)
                        .checked(source == DiffSource::AllChanges)
                        .on_click(set(DiffSource::AllChanges)),
                )
                .row(
                    Row::new(words::UNCOMMITTED)
                        .checked(source == DiffSource::Uncommitted)
                        .on_click(set(DiffSource::Uncommitted)),
                );
            if !commits.is_empty() {
                rows = rows.heading(words::COMMITS);
                for info in &commits {
                    let commit = DiffSource::Commit { commit: info.id };
                    rows = rows.row(
                        Row::new(words::commit_subject(info))
                            .badge(words::commit_id(info))
                            .checked(source == commit)
                            .on_click(set(commit)),
                    );
                }
            }
            rows.row(discard_row(&review, cx)).build(menu, window, cx)
        })
}

/// Discard all uncommitted…, live only while there is something to
/// discard.
fn discard_row(review: &Entity<ReviewState>, cx: &App) -> Row {
    let id = crate::command::CommandId::Review(ReviewCommand::DiscardAllUncommitted);
    let live = crate::command::availability(id, &menus::ctx(review, cx)).is_live();
    let review = review.clone();
    crate::ui::destructive::menu_row(
        Row::new(crate::strings::commands::label(id))
            .shortcut(crate::command::action(id))
            .disabled(!live)
            .on_click(move |_, window, cx| {
                super::super::dialogs::discard(
                    review.clone(),
                    DiscardScope::AllUncommitted,
                    None,
                    window,
                    cx,
                );
            }),
    )
}
