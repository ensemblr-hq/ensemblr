//! A row's worktree mark and menu in the Agents tab (phase 21, ADR 0206,
//! 0208): a Session that works in a Child worktree shows the fork glyph and
//! the child's name on its meta line, and what a header once showed in the
//! mark's tooltip. A right click on the row opens a menu with the child's
//! Merge, Open terminal here, Reveal and Discard. A worktree has no colour
//! of its own: the mark takes the line's quiet ink, and only a conflict
//! takes the failed one.

use ensemblr_core::WorkspaceId;
use ensemblr_ui::menu::{Menu, Row};
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::status_mark as marks;
use ensemblr_ui::tooltip::Tipped as _;
use gpui::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    SharedString, Styled as _, Window, div, px,
};
use gpui_component::menu::PopupMenu;
use gpui_component::{Icon, IconName, h_flex};

use super::dialogs::{self, Choice, Pick};
use crate::model::agents::worktrees::{Act, Child, WorktreeMark};
use crate::state::app::AppState;
use crate::state::review::ReviewState;
use crate::strings::child_worktrees as words;
use crate::ui::worktree_marks::glyph;

/// The most of a row's line its worktree name may take before it loses its
/// end, so the model's name keeps the rest.
const NAME_MAX: f32 = 96.;

/// What a row's menu acts through.
#[derive(Clone)]
pub(super) struct Reach {
    /// The Workspace the rows are of.
    pub(super) workspace: WorkspaceId,
    /// Merging and discarding go through the review state.
    pub(super) review: Entity<ReviewState>,
    /// Terminals and the folder's place come from the app.
    pub(super) app: Entity<AppState>,
}

/// `child`'s mark: the fork glyph and its name, its tooltip the header's
/// words.
pub(super) fn mark(child: &Child, cx: &App) -> AnyElement {
    let ink = if child.mark == WorktreeMark::Conflicts {
        ensemblr_ui::theme::hues(cx).failed_text
    } else {
        ensemblr_ui::ink::meta(cx)
    };
    h_flex()
        .id(SharedString::from(format!("worktree-mark-{}", child.id)))
        .probe("worktree-mark")
        .flex_none()
        .max_w(px(NAME_MAX))
        .items_center()
        .gap_1()
        .text_color(ink)
        .tip(child.tip())
        .child(glyph(cx).text_color(ink).flex_none())
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(child.name.clone())),
        )
        .into_any_element()
}

/// `child`'s menu: what a live child can be told to do, Discard last and
/// set apart.
pub(super) fn menu(
    popup: PopupMenu,
    child: &Child,
    reach: &Reach,
    window: &Window,
    cx: &App,
) -> PopupMenu {
    let pick = Pick {
        id: child.id,
        name: child.name.clone(),
        branch: child.branch.clone(),
    };
    let folder = reach
        .app
        .read(cx)
        .worktree_folder(reach.workspace, &child.branch, cx);
    let mut rows = Menu::new();
    for act in child.acts() {
        let row = Row::new(act.label()).icon(icon(*act));
        let row = match act {
            Act::Terminal | Act::Reveal if folder.is_none() => row.unavailable(words::NO_FOLDER),
            Act::Reveal if folder.as_ref().is_some_and(|(_, local)| !local) => {
                row.unavailable(words::FOLDER_ELSEWHERE)
            }
            Act::Discard => row.danger(),
            _ => row,
        };
        if *act == Act::Discard {
            rows = rows.separator();
        }
        let (reach, pick, choice) = (reach.clone(), pick.clone(), choice(*act));
        rows = rows.row(row.on_click(move |_, window, cx| {
            let (reach, pick) = (reach.clone(), pick.clone());
            // The menu closes and gives the keyboard back first, so a
            // dialog it opens keeps it.
            window.defer(cx, move |window, cx| {
                let at = (&reach.app, &reach.review);
                dialogs::act(choice, at, reach.workspace, &pick, window, cx);
            });
        }));
    }
    rows.build(popup, window, cx)
}

/// The dialog choice an act is.
const fn choice(act: Act) -> Choice {
    match act {
        Act::Merge => Choice::Merge,
        Act::Discard => Choice::Discard,
        Act::Terminal => Choice::Terminal,
        Act::Reveal => Choice::Reveal,
    }
}

/// The item's icon.
fn icon(act: Act) -> Icon {
    match act {
        Act::Merge => marks::Shape::Merged.icon(),
        Act::Discard => Icon::default().path("icons/trash.svg"),
        Act::Terminal => Icon::default().path("icons/terminal.svg"),
        Act::Reveal => Icon::from(IconName::FolderOpen),
    }
}
