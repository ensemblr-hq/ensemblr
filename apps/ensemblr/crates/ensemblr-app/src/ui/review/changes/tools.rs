//! The Changes tab's tools. On the island: the source, as a picker that names
//! it, the lines the list adds and removes, and the grouping toggle. In the
//! tab strip: the toggle, then the source menu while All changes shows, or a
//! chip naming the source picked that goes back to All changes. The source's
//! button keeps the keyboard whichever of the three it is.

use ensemblr_client::DiscardScope;
use ensemblr_core::review::DiffSource;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::parts::{Dense as _, MenuCaret as _};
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

use super::super::{menus, parts, worktree_picker};
use super::ChangesTab;
use crate::command::review::ReviewCommand;
use crate::model::review::changes::Grouping;
use crate::state::review::ReviewState;
use crate::strings::review::panel as words;

/// The widest the source chip grows before its label is cut.
const CHIP_MOST: f32 = 160.;

/// The tools while Changes shows, `floating` or in the tab strip; none before
/// a Workspace shows.
pub(crate) fn tools(tab: &Entity<ChangesTab>, floating: bool, cx: &App) -> Option<AnyElement> {
    let review = tab.read(cx).review.clone();
    let state = review.read(cx);
    let workspace = state.shown().workspace?;
    let (grouping, source) = (state.view().grouping, state.view().source);
    let button = Button::new("changes-source")
        .track_focus(&tab.read(cx).source_focus)
        .dense();
    if floating {
        return Some(island(button, &review, workspace, grouping, cx));
    }
    let source_tool = if source == DiffSource::AllChanges {
        source_menu(button, &review, workspace, cx).into_any_element()
    } else {
        chip(button, &review, workspace, source, cx)
    };
    Some(
        h_flex()
            .min_w_0()
            .gap_1()
            .children(worktree_picker::picker(
                "changes-worktree",
                &review,
                workspace,
                floating,
                cx,
            ))
            .child(grouping_toggle(&review, workspace, grouping))
            .child(source_tool)
            .into_any_element(),
    )
}

/// The tools on the island: the worktree picker while there is one to pick,
/// the source as a picker that names it, then the lines the list adds and
/// removes and the grouping toggle. The lines and a commit's subject give way
/// to the worktree picker. `button` becomes the source picker.
fn island(
    button: Button,
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    grouping: Grouping,
    cx: &App,
) -> AnyElement {
    let worktree = worktree_picker::picker("changes-worktree", review, workspace, true, cx);
    let alone = worktree.is_none();
    let divider = worktree.is_some().then(|| parts::island_divider(cx));
    let totals = review
        .read(cx)
        .shown()
        .changes
        .as_ref()
        .filter(|list| alone && !list.files.is_empty())
        .and_then(|list| parts::change_stats_in_color(Some(&list.totals), cx))
        .map(|stats| stats.px_1().into_any_element());
    let context = h_flex()
        .flex_1()
        .min_w_0()
        .gap_1()
        .children(worktree)
        .children(divider)
        .child(source_picker(button, review, workspace, alone, cx));
    let toggle = grouping_toggle(review, workspace, grouping).into_any_element();
    parts::island_row(context, totals.into_iter().chain([toggle]).collect()).into_any_element()
}

/// The source on the island: `button` named for the one shown, a commit by
/// its id and, while the picker is `alone`, its subject, opening the source
/// menu.
fn source_picker(
    button: Button,
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    alone: bool,
    cx: &App,
) -> AnyElement {
    let state = review.read(cx);
    let source = state.view().source;
    let (probe, label): (&str, SharedString) = match source {
        DiffSource::AllChanges => ("changes-source", words::ALL_CHANGES.into()),
        DiffSource::Uncommitted => (
            "changes-source-uncommitted",
            words::UNCOMMITTED_SHORT.into(),
        ),
        DiffSource::Commit { commit } => ("changes-source-commit", words::commit_id(commit).into()),
    };
    let name = div().min_w_0().truncate().text_left();
    let name = match source {
        DiffSource::AllChanges | DiffSource::Uncommitted => name.child(label.clone()),
        DiffSource::Commit { commit } => {
            let subject = state
                .shown()
                .commits
                .iter()
                .find(|info| alone && info.id == commit)
                .map(words::commit_subject);
            name.flex()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(cx.theme().muted_foreground)
                        .child(label.clone()),
                )
                .children(subject.map(|subject| div().min_w_0().truncate().child(subject)))
        }
    };
    let button = button
        .probe(probe)
        .ghost()
        .max_w_full()
        .accessibility_label(label)
        .child(name)
        .menu_caret(false)
        .tip(words::CHOOSE_SOURCE);
    div()
        .min_w_0()
        .child(with_source_menu(
            button,
            Anchor::TopLeft,
            review,
            workspace,
            cx,
        ))
        .into_any_element()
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

/// `button` as the chip for `source`, the one picked other than All changes
/// for the `workspace` `review` shows, drawn with `cx`: its short name, a click
/// going back to All changes. It and the worktree picker are the tools that
/// give way in the tab strip, their names cut. Its probe names the source, so a
/// scene can tell which one it picked.
fn chip(
    button: Button,
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    source: DiffSource,
    cx: &App,
) -> AnyElement {
    let (label, mono, probe): (SharedString, bool, &str) = match source {
        DiffSource::Commit { commit } => (
            words::commit_id(commit).into(),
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
    let button = button
        .probe(probe)
        .outline()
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

/// `button` as the ⋮ that opens the source menu, in the tab strip.
fn source_menu(
    button: Button,
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    cx: &App,
) -> impl IntoElement {
    let button = button
        .probe("changes-source")
        .ghost()
        .icon(IconName::EllipsisVertical)
        .tip(words::CHOOSE_SOURCE);
    with_source_menu(button, Anchor::TopRight, review, workspace, cx)
}

/// `button` opening the source menu from `anchor`: All changes, Uncommitted,
/// the branch's commits, and Discard all uncommitted….
fn with_source_menu(
    button: Button,
    anchor: Anchor,
    review: &Entity<ReviewState>,
    workspace: ensemblr_core::WorkspaceId,
    cx: &App,
) -> impl IntoElement + use<> {
    let state = review.read(cx);
    let commits = state.shown().commits.clone();
    let source = state.view().source;
    let review = review.clone();
    button.dropdown_menu_with_anchor(anchor, move |menu, window, cx| {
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
                        .badge(words::commit_id(info.id))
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
