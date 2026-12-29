//! The dialogs of the Child worktree commands (phase 21, ADR 0206, 0208): New
//! Chat in Child Worktree… asks a name, cuts, and opens a chat there; Merge
//! Worktree…, Discard Worktree…, Open Terminal in Child Worktree… and Reveal
//! Child Worktree Folder… ask which live child, a row's menu naming it
//! already; a discard asks once more, saying its work is kept as a snapshot
//! ref. Cancel, Escape or a click outside does nothing.

use ensemblr_core::{WorkspaceId, WorktreeId, WorktreeState};
use ensemblr_ui::dialog::{self, Dialog, Question, Size};
use ensemblr_ui::parts::Dense as _;
use ensemblr_ui::probe::Probe as _;
use ensemblr_ui::type_ramp::TypeRamp as _;
use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    SharedString, Styled as _, Task, Window, div,
};
use gpui_component::button::{Button, ButtonVariant, ButtonVariants as _};
use gpui_component::input::{Input, InputState};
use gpui_component::{ActiveTheme as _, Disableable as _, v_flex};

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
    let view = cx.new(|_| NewChat {
        app,
        chat,
        workspace,
        input: input.clone(),
    });
    dialog::open(Size::Small, &view, window, cx);
    Some(input)
}

/// The New Chat in Child Worktree… dialog.
struct NewChat {
    app: Entity<AppState>,
    chat: Entity<ChatTabsView>,
    workspace: WorkspaceId,
    input: Entity<InputState>,
}

impl Render for NewChat {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .probe("new-worktree-chat-dialog")
            .gap_2()
            .child(Input::new(&self.input))
            .child(
                div()
                    .text_small()
                    .text_color(cx.theme().muted_foreground)
                    .child(words::NEW_CHAT_NOTE),
            )
    }
}

impl Dialog for NewChat {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::NEW_CHAT_TITLE.into())
    }

    fn button(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        Some(words::NEW_CHAT_OK.into())
    }

    fn first(&self, cx: &App) -> Option<gpui::FocusHandle> {
        Some(self.input.focus_handle(cx))
    }

    /// A worktree needs a name: an empty one keeps the dialog up.
    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        let name = self.input.read(cx).value().trim().to_owned();
        if name.is_empty() {
            return Task::ready(Ok(false));
        }
        cut_and_open(&self.app, &self.chat, self.workspace, name, window, cx);
        Task::ready(Ok(true))
    }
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
    let view = cx.new(|_| PickChild {
        app: app.clone(),
        review: review.clone(),
        workspace,
        choice,
        children,
        chosen: None,
    });
    dialog::open(Size::Small, &view, window, cx);
}

/// The picker of a live child for a command that asks which.
struct PickChild {
    app: Entity<AppState>,
    review: Entity<ReviewState>,
    workspace: WorkspaceId,
    choice: Choice,
    children: Vec<Pick>,
    /// The row picked.
    chosen: Option<Pick>,
}

impl PickChild {
    /// The row of `child`, off with why written out when its folder can't be
    /// opened or shown.
    fn row(&self, child: &Pick, cx: &Context<'_, Self>) -> gpui::AnyElement {
        let label: SharedString = format!("{} · {}", child.name, child.branch).into();
        let folder = self
            .app
            .read(cx)
            .worktree_folder(self.workspace, &child.branch);
        let reason = match self.choice {
            Choice::Terminal => unavailable(Act::Terminal, folder.as_ref()),
            Choice::Reveal => unavailable(Act::Reveal, folder.as_ref()),
            Choice::Merge | Choice::Discard => None,
        };
        let picked = child.clone();
        let button = Button::new(SharedString::from(format!("pick-worktree-{}", child.id)))
            .probe("pick-worktree")
            .ghost()
            .dense()
            .w_full()
            .label(label)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.chosen = Some(picked.clone());
                dialog::submit(window, cx);
            }));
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
    }
}

impl Render for PickChild {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let body = if self.children.is_empty() {
            div()
                .text_color(cx.theme().muted_foreground)
                .child(words::NO_CHILDREN)
                .into_any_element()
        } else {
            v_flex()
                .gap_1()
                .children(self.children.iter().map(|child| self.row(child, cx)))
                .into_any_element()
        };
        v_flex().probe("pick-worktree-dialog").child(body)
    }
}

impl Dialog for PickChild {
    fn title(&self, _cx: &Context<'_, Self>) -> Option<SharedString> {
        let title = match self.choice {
            Choice::Merge => words::MERGE_TITLE,
            Choice::Discard => words::DISCARD_PICK_TITLE,
            Choice::Terminal => words::TERMINAL_PICK_TITLE,
            Choice::Reveal => words::REVEAL_PICK_TITLE,
        };
        Some(title.into())
    }

    fn submit(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Task<Result<bool, SharedString>> {
        if let Some(child) = self.chosen.take() {
            let (choice, workspace) = (self.choice, self.workspace);
            let (app, review) = (self.app.clone(), self.review.clone());
            window.defer(cx, move |window, cx| {
                act(choice, (&app, &review), workspace, &child, window, cx);
            });
        }
        Task::ready(Ok(true))
    }
}

/// Does `choice` to `child`: a merge or a discard after its confirm, a
/// terminal or a reveal where the daemon says its folder is.
///
/// `app` and `review` hold what it acts on, `workspace` and `child` name the
/// Child worktree, and `window` and `cx` show the confirm.
pub(crate) fn act(
    choice: Choice,
    (app, review): (&Entity<AppState>, &Entity<ReviewState>),
    workspace: WorkspaceId,
    child: &Pick,
    window: &mut Window,
    cx: &mut App,
) {
    match choice {
        Choice::Merge => confirm_merge(review.clone(), workspace, child, window, cx),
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

/// Asks before merging `child` back: Ensemblr removes its folder after the
/// merge, and the files git ignores there go with it.
///
/// `review` sends the merge, `workspace` and `child` name it, and `window`
/// and `cx` show the question.
fn confirm_merge(
    review: Entity<ReviewState>,
    workspace: WorkspaceId,
    child: &Pick,
    window: &mut Window,
    cx: &mut App,
) {
    let id = child.id;
    let handle = Some(window.window_handle());
    dialog::confirm(
        Question {
            title: words::merge_confirm_title(&child.name).into(),
            description: words::MERGE_CONFIRM_BODY.into(),
            ok: words::ROW_MERGE.into(),
            variant: ButtonVariant::Primary,
        },
        move |cx| {
            review.update(cx, |review, cx| {
                review.merge_worktree(workspace, id, handle, cx);
            });
        },
        window,
        cx,
    );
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
    let id = child.id;
    let handle = Some(window.window_handle());
    dialog::confirm(
        Question {
            title: words::discard_title(&child.name).into(),
            description: words::DISCARD_BODY.into(),
            ok: words::DISCARD.into(),
            variant: ButtonVariant::Danger,
        },
        move |cx| {
            review.update(cx, |review, cx| {
                review.discard_worktree(workspace, id, handle, cx);
            });
        },
        window,
        cx,
    );
}

#[cfg(test)]
mod tests;
