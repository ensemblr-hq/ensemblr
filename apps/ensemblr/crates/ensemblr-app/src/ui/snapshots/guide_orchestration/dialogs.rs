//! The Child worktree dialogs over the Agents tab: a new chat in one, the
//! pickers of merge, discard, terminal and reveal, and the discard confirm.

use std::path::PathBuf;

use ensemblr_client::{WorkspacesEvent, WorktreeSummary};
use ensemblr_core::WorktreeState;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Entity, Window};

use super::super::chat::composer;
use super::super::fixtures;
use super::super::fleet_scenes::{fleet_entry, own};
use super::super::review::agents::{agents_worktrees_placed, child_id, child_worktrees};
use super::super::review::window_of;
use super::super::surface::{Driver, Surface};
use super::guide;
use crate::model::Connection;
use crate::model::review::PanelTab;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::prefs::Prefs;
use crate::state::review::ReviewState;
use crate::ui::chat::view::ChatTabsView;
use crate::ui::review::agents::dialogs::{self, Choice, Pick};

/// What opens a dialog over the built window.
type Open =
    fn(&Entity<AppState>, &Entity<ReviewState>, &Entity<ChatTabsView>, &mut Window, &mut App);

/// Checks that `d`'s window shows a dialog.
fn dialog_up(d: &mut Driver<'_>) {
    d.expect_dialog();
}

/// Returns the dialogs' guide scenes.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![
        guide(
            "guide-orch-new-chat-in-worktree",
            new_chat,
            Some(|d| {
                d.expect_dialog();
                d.keys("p a r s e r");
            }),
        ),
        guide("guide-orch-merge-worktree", merge, Some(dialog_up)),
        guide("guide-orch-discard-worktree", discard, Some(dialog_up)),
        guide("guide-orch-terminal-worktree", terminal, Some(dialog_up)),
        guide("guide-orch-reveal-worktree", reveal, Some(dialog_up)),
        guide("guide-orch-discard-confirm", confirm, Some(dialog_up)),
    ]
}

/// The two live children, the folder of each known when `known` says so for
/// its place in the list.
fn live(known: [bool; 2]) -> Vec<WorktreeSummary> {
    child_worktrees()
        .into_iter()
        .filter(|child| child.state == WorktreeState::Live)
        .zip(known)
        .map(|(mut child, known)| {
            child.path = known
                .then(|| PathBuf::from(format!("/home/you/Ensemblr/worktrees/{}", child.name)));
            child
        })
        .collect()
}

/// The Agents tab over `app` with the dialog `open` raises.
fn over(app: AppState, open: Open, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (main, review) = window_of(app, chrome, true, PanelTab::Agents, window, cx);
    let app = review.read(cx).app().clone();
    let chat = main.read(cx).chat().clone();
    Prefs::offline(&app, cx);
    if let Some(config) = Prefs::get(cx).map(|prefs| prefs.config.clone()) {
        config.update(cx, |config, cx| {
            config.set_catalogue(composer::catalogue(), cx);
        });
    }
    window.defer(cx, move |window, cx| {
        open(&app, &review, &chat, window, cx);
    });
    main.into()
}

/// The Agents tab of the Workspace with `children`, and `open`'s dialog.
fn with(
    children: Vec<WorktreeSummary>,
    open: Open,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = agents_worktrees_placed(children, &[(2, 1), (3, 1), (6, 2)]);
    over(app, open, chrome, window, cx)
}

/// New Chat in Child Worktree…, its name field empty.
fn new_chat(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        live([true, true]),
        |app, _, chat, window, cx| {
            dialogs::new_chat(app.clone(), chat.clone(), window, cx);
        },
        chrome,
        window,
        cx,
    )
}

/// The picker of a worktree to merge.
fn merge(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        live([true, true]),
        |app, review, _, window, cx| dialogs::pick(Choice::Merge, app, review, window, cx),
        chrome,
        window,
        cx,
    )
}

/// The picker of a worktree to discard.
fn discard(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        live([true, true]),
        |app, review, _, window, cx| dialogs::pick(Choice::Discard, app, review, window, cx),
        chrome,
        window,
        cx,
    )
}

/// The picker of a worktree to open a terminal in, the second one's folder
/// not known.
fn terminal(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        live([true, false]),
        |app, review, _, window, cx| dialogs::pick(Choice::Terminal, app, review, window, cx),
        chrome,
        window,
        cx,
    )
}

/// The picker of a worktree to reveal, in a Workspace another computer
/// holds.
///
/// # Remarks
///
/// Whether a folder is on this computer is a fact of the whole Workspace,
/// so the Workspace comes from a Fleet member and both children say so.
fn reveal(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let here = agents_worktrees_placed(live([true, true]), &[]);
    let id = workspace_id(fixtures::SELECTED);
    let mut there = AppState::offline().with_environments(
        Some(own()),
        vec![fleet_entry(2, "studio", Connection::Ready, false)],
    );
    if let Some(summary) = here.store().workspace(id).cloned() {
        let projects = here
            .store()
            .project(summary.project)
            .cloned()
            .into_iter()
            .collect();
        there.fold_into(
            Slot::Other(0),
            Feed::Event(WorkspacesEvent::Resubscribed {
                projects,
                workspaces: vec![summary],
                sessions: here.store().sessions_of(id).cloned().collect(),
                harnesses: Vec::new(),
            }),
        );
    }
    over(
        there.selecting(id),
        |app, review, _, window, cx| dialogs::pick(Choice::Reveal, app, review, window, cx),
        chrome,
        window,
        cx,
    )
}

/// The confirm of discarding a child named `parser`.
fn confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    with(
        live([true, true]),
        |_, review, _, window, cx| {
            let child = Pick {
                id: child_id(1),
                name: "parser".to_owned(),
                branch: "you/alpha--parser".to_owned(),
            };
            let workspace = workspace_id(fixtures::SELECTED);
            dialogs::confirm_discard(review.clone(), workspace, &child, window, cx);
        },
        chrome,
        window,
        cx,
    )
}
