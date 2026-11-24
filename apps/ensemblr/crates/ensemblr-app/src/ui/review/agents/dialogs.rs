//! The dialogs of the Child worktree commands (phase 21, ADR 0206, 0208): New
//! Chat in Child Worktree… asks a name, cuts, and opens a chat there; Merge
//! Worktree…, Discard Worktree…, Open Terminal in Child Worktree… and Reveal
//! Child Worktree Folder… ask which live child, a row's menu naming it
//! already; a discard asks once more, saying its work is kept as a snapshot
//! ref. Cancel, Escape or a click outside does nothing.

use std::rc::Rc;

use ensemblr_core::{WorkspaceId, WorktreeId, WorktreeState};
use ensemblr_ui::dialog::{self, Kind, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Entity, IntoElement as _, ParentElement as _, SharedString, Styled as _,
    Window, div,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, WindowExt as _, v_flex};

use crate::model::agents::worktrees::{Act, unavailable};
use crate::state::app::AppState;
use crate::state::review::ReviewState;
use crate::strings::child_worktrees as words;
use crate::ui::chat::view::ChatTabsView;

/// A live child of the selected Workspace, as a picker lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pick {
    /// Its id.
    pub(crate) id: WorktreeId,
    /// Its name.
    pub(crate) name: String,
    /// Its branch.
    pub(crate) branch: String,
}

/// The selected Workspace's live children, in cut order.
pub(crate) fn live_children(app: &AppState, workspace: WorkspaceId) -> Vec<Pick> {
    app.store()
        .workspace(workspace)
        .map(|summary| {
            summary
                .children
                .iter()
                .filter(|child| child.state == WorktreeState::Live)
                .map(|child| Pick {
                    id: child.id,
                    name: child.name.to_string(),
                    branch: child.branch.as_str().to_owned(),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Asks the new worktree's name, cuts it in the selected Workspace and
/// opens a chat there. Answers its field, for the tests.
pub(crate) fn new_chat(
    app: Entity<AppState>,
    chat: Entity<ChatTabsView>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<InputState>> {
    let workspace = app.read(cx).target()?;
    let input = cx.new(|cx| InputState::new(window, cx));
    let shown = input.clone();
    let submit = Rc::new(move |window: &mut Window, cx: &mut App| {
        let name = shown.read(cx).value().trim().to_owned();
        // A worktree needs a name: an empty one keeps the dialog up.
        if name.is_empty() {
            return false;
        }
        cut_and_open(&app, &chat, workspace, name, window, cx);
        true
    });
    let field = input.clone();
    dialog::open(Kind::Form, Size::Small, window, cx, move |dialog, _, cx| {
        let (on_ok, on_click) = (Rc::clone(&submit), Rc::clone(&submit));
        let ok = Button::new("new-worktree-chat-ok")
            .primary()
            .dense()
            .label(words::NEW_CHAT_OK)
            .on_click(move |_, window, cx| {
                if on_click(window, cx) {
                    window.close_dialog(cx);
                }
            });
        let body = v_flex()
            .probe("new-worktree-chat-dialog")
            .gap_2()
            .child(Input::new(&field))
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::NEW_CHAT_NOTE),
            );
        (
            words::NEW_CHAT_TITLE.into(),
            dialog
                .child(body)
                .footer(dialog::footer(words::CANCEL, ok, false))
                .on_ok(move |_, window, cx| on_ok(window, cx)),
        )
    });
    input.update(cx, |input, cx| input.focus(window, cx));
    Some(input)
}

/// Cuts `name` in `workspace`, then opens a draft chat tab whose Session
/// runs in it, and says when the cut left the root's uncommitted files
/// behind.
fn cut_and_open(
    app: &Entity<AppState>,
    chat: &Entity<ChatTabsView>,
    workspace: WorkspaceId,
    name: String,
    window: &mut Window,
    cx: &mut App,
) {
    let handle = window.window_handle();
    let cutting = app.update(cx, |app, cx| {
        app.cut_worktree(workspace, name, Some(handle), cx)
    });
    let chat = chat.clone();
    cx.spawn(async move |cx| {
        let Some(cut) = cutting.await else {
            return;
        };
        cx.update(|cx| {
            if cut.root_uncommitted > 0 {
                crate::state::toast::info(handle, words::cut_without(cut.root_uncommitted), cx);
            }
            let Some(tabs) = chat.read(cx).current().cloned() else {
                return;
            };
            if tabs.read(cx).workspace() == workspace {
                tabs.update(cx, |tabs, cx| tabs.new_tab_in_worktree(cut.summary.id, cx));
            }
        });
    })
    .detach();
}

/// What a picker's choice does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// Merge it back.
    Merge,
    /// Discard it, after asking.
    Discard,
    /// Open a terminal in its folder.
    Terminal,
    /// Show its folder.
    Reveal,
}

/// Asks which live child of the selected Workspace `choice` is for; a
/// Workspace with none says so.
pub(crate) fn pick(
    choice: Choice,
    app: &Entity<AppState>,
    review: &Entity<ReviewState>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(workspace) = app.read(cx).target() else {
        return;
    };
    let children = live_children(app.read(cx), workspace);
    let title = match choice {
        Choice::Merge => words::MERGE_TITLE,
        Choice::Discard => words::DISCARD_PICK_TITLE,
        Choice::Terminal => words::TERMINAL_PICK_TITLE,
        Choice::Reveal => words::REVEAL_PICK_TITLE,
    };
    let app = app.clone();
    let review = review.clone();
    dialog::open(Kind::Info, Size::Small, window, cx, move |dialog, _, cx| {
        let rows: Vec<_> = children
            .iter()
            .map(|child| {
                let (app, review, child) = (app.clone(), review.clone(), child.clone());
                let label: SharedString = format!("{} · {}", child.name, child.branch).into();
                let folder = app.read(cx).worktree_folder(workspace, &child.branch);
                let reason = match choice {
                    Choice::Terminal => unavailable(Act::Terminal, folder.as_ref()),
                    Choice::Reveal => unavailable(Act::Reveal, folder.as_ref()),
                    Choice::Merge | Choice::Discard => None,
                };
                let button = Button::new(SharedString::from(format!("pick-worktree-{}", child.id)))
                    .probe("pick-worktree")
                    .ghost()
                    .dense()
                    .w_full()
                    .label(label)
                    .on_click(move |_, window, cx| {
                        window.close_dialog(cx);
                        act(choice, (&app, &review), workspace, &child, window, cx);
                    });
                // The reason is written out, not only a tip, so the keyboard
                // reaches it too.
                match reason {
                    Some(reason) => v_flex()
                        .child(button.disabled(true))
                        .child(
                            div()
                                .px_2()
                                .text_small()
                                .text_color(cx.theme().muted_foreground)
                                .child(reason),
                        )
                        .into_any_element(),
                    None => button.into_any_element(),
                }
            })
            .collect();
        let body = if rows.is_empty() {
            div()
                .text_color(cx.theme().muted_foreground)
                .child(words::NO_CHILDREN)
                .into_any_element()
        } else {
            v_flex().gap_1().children(rows).into_any_element()
        };
        (
            title.into(),
            dialog.child(v_flex().probe("pick-worktree-dialog").child(body)),
        )
    });
}

/// Does `choice` to `child`: a merge at once, a discard after its confirm, a
/// terminal or a reveal where the daemon says its folder is.
pub(crate) fn act(
    choice: Choice,
    (app, review): (&Entity<AppState>, &Entity<ReviewState>),
    workspace: WorkspaceId,
    child: &Pick,
    window: &mut Window,
    cx: &mut App,
) {
    match choice {
        Choice::Merge => {
            let handle = Some(window.window_handle());
            let id = child.id;
            review.update(cx, |review, cx| {
                review.merge_worktree(workspace, id, handle, cx);
            });
        }
        Choice::Discard => confirm_discard(review.clone(), workspace, child, window, cx),
        Choice::Terminal => open_terminal(app, workspace, &child.branch, window, cx),
        Choice::Reveal => reveal(app, workspace, &child.branch, cx),
    }
}

/// Types `cd` into a new Shell of `workspace` in the child on `branch`;
/// nothing while its folder isn't known.
fn open_terminal(
    app: &Entity<AppState>,
    workspace: WorkspaceId,
    branch: &str,
    window: &Window,
    cx: &mut App,
) {
    let Some((folder, _)) = app.read(cx).worktree_folder(workspace, branch) else {
        return;
    };
    let handle = Some(window.window_handle());
    app.update(cx, |app, cx| {
        app.open_terminal_in(workspace, &folder, handle, cx)
            .detach();
    });
}

/// Shows the folder of the child on `branch`, when it is on this computer.
fn reveal(app: &Entity<AppState>, workspace: WorkspaceId, branch: &str, cx: &mut App) {
    if let Some((folder, true)) = app.read(cx).worktree_folder(workspace, branch) {
        cx.reveal_path(&folder);
    }
}

/// Asks before discarding `child`: its Sessions close and its folder goes,
/// and its work stays as a snapshot ref.
pub(crate) fn confirm_discard(
    review: Entity<ReviewState>,
    workspace: WorkspaceId,
    child: &Pick,
    window: &mut Window,
    cx: &mut App,
) {
    let title = words::discard_title(&child.name);
    let id = child.id;
    dialog::open_alert(Size::Small, window, cx, move |alert, _, _| {
        let review = review.clone();
        alert
            .probe("discard-worktree-dialog")
            .confirm()
            .title(title.clone())
            .description(words::DISCARD_BODY)
            .ok_text(words::DISCARD)
            .ok_variant(ButtonVariant::Danger)
            .cancel_text(words::CANCEL)
            .on_ok(move |_, window, cx| {
                let handle = Some(window.window_handle());
                review.update(cx, |review, cx| {
                    review.discard_worktree(workspace, id, handle, cx);
                });
                true
            })
    });
}
