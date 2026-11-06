//! Builder B's scenes (phase 12): the confirmation card in the composer's
//! place, at every size, light and dark, both chromes, from fixtures alone:
//! a control write under Approval required, a peer, a frontier model, a
//! settings change with a second confirmation waiting, a Workspace's
//! terminal asking, and another tab's confirmation over the tab in front.

use ensemblr_client::{
    ConfirmationKind, PendingConfirmation, SessionState, SessionSummary, WorkspacesEvent,
};
use ensemblr_core::control::ConfirmationId;
use ensemblr_core::{SessionId, WorkspaceId};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::chat::{fixtures, timeline};
use super::fixtures::SELECTED;
use super::{Chromes, Scene};
use crate::model::chat::timeline::Row;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::Feed;
use crate::state::chat::timeline::SessionTimeline;
use crate::state::control::Confirmations;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

/// Every confirmation scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("confirm-control-write", case::<0>),
        scene("confirm-peer", case::<1>),
        scene("confirm-frontier", case::<2>),
        scene("confirm-settings-two", case::<3>),
        scene("confirm-terminal", case::<4>),
        scene("confirm-other-tab", case::<5>),
    ]
}

/// The selected Workspace.
fn workspace() -> WorkspaceId {
    workspace_id(SELECTED)
}

/// Confirmation `n` of the selected Workspace, asked by `session`.
fn pending(n: u128, session: Option<SessionId>, kind: ConfirmationKind) -> PendingConfirmation {
    PendingConfirmation {
        id: ConfirmationId::from_uuid(uuid::Uuid::from_u128(
            0x0197_0000_0000_7000_8000_0000_0000_0c00 + n,
        )),
        workspace: workspace(),
        session,
        kind,
    }
}

/// The open tab's turn: the user's prompt and the agent's answer so far,
/// which ends on the call that waits.
fn turn(prompt: &str, answer: &str) -> Vec<Row> {
    vec![fixtures::prompt(1, 1, prompt), fixtures::text(2, 1, answer)]
}

/// The Main window with the selected Workspace's own Session open and
/// running, showing `rows`, while `waiting` wait.
fn shown(
    rows: Vec<Row>,
    waiting: Vec<PendingConfirmation>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    // A Session a confirmation waits for reads as awaiting approval, as the
    // daemon sends it, so its tab shows Needs you.
    let asks = |session: SessionId| {
        waiting
            .iter()
            .any(|pending| pending.session == Some(session))
    };
    let state = |session| {
        if asks(session) {
            SessionState::AwaitingApproval
        } else {
            SessionState::Running
        }
    };
    let mut app = timeline::app(state(fixtures::session()));
    let others: Vec<SessionSummary> = app
        .store()
        .sessions
        .values()
        .filter(|summary| summary.id != fixtures::session() && asks(summary.id))
        .map(|summary| SessionSummary {
            state: SessionState::AwaitingApproval,
            ..summary.clone()
        })
        .collect();
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(others)));
    Confirmations::showing(waiting, cx);
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let chat = main.read(cx).chat().clone();
    if let Some(tabs) = chat.read(cx).current().cloned() {
        let timeline = cx.new(|_| {
            SessionTimeline::with_rows(
                fixtures::session(),
                rows,
                Vec::new(),
                Some(fixtures::idle_detail()),
            )
        });
        tabs.update(cx, |tabs, cx| tabs.show_timeline(timeline, cx));
    }
    chat.update(cx, |chat, cx| chat.build_views(window, cx));
    main.into()
}

/// Scene `N` of [`scenes`]: its turn and what waits, in the Main window.
fn case<const N: usize>(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let (rows, waiting) = setting(N);
    shown(rows, waiting, chrome, window, cx)
}

/// Scene `n`'s open turn and the confirmations waiting:
///
/// 0. a control write under Approval required: the agent moves its
///    Workspace on the board;
/// 1. a peer conversation, with its title;
/// 2. a named frontier model;
/// 3. a settings change, a second confirmation waiting behind it;
/// 4. a Workspace's terminal asks: an agent the user started in the dock;
/// 5. another tab's confirmation, over the tab in front.
fn setting(n: usize) -> (Vec<Row>, Vec<PendingConfirmation>) {
    let own = Some(fixtures::session());
    let write = |op: &str| ConfirmationKind::ControlWrite { op: op.to_owned() };
    match n {
        0 => (
            turn(
                "Open the pull request, then move this workspace to In review.",
                "The pull request is open as #42. Moving the workspace to In review.",
            ),
            vec![pending(1, own, write("setWorkspaceStatus"))],
        ),
        1 => (
            turn(
                "Get a second agent to go over the parser while you finish the lexer.",
                "Starting a peer on the parser, so the two of us don't collide in the lexer.",
            ),
            vec![pending(
                2,
                own,
                ConfirmationKind::Peer {
                    title: Some("Review the parser's error recovery".to_owned()),
                },
            )],
        ),
        2 => (
            turn(
                "The scheduler proof keeps failing. Try something stronger.",
                "Handing the proof to a sub-agent on the strongest model available.",
            ),
            vec![pending(
                3,
                own,
                ConfirmationKind::Frontier {
                    model: "gpt-5-pro".to_owned(),
                },
            )],
        ),
        3 => (
            turn(
                "Make Sonnet the default model and stop deleting branches on archive.",
                "Changing both settings now.",
            ),
            vec![
                pending(
                    4,
                    own,
                    ConfirmationKind::AppSettings {
                        sections: vec!["models".to_owned(), "git".to_owned()],
                        changes: vec![
                            ensemblr_client::SettingChange {
                                key: "app.models.defaultModel".to_owned(),
                                value: Some("claude-sonnet-4-5".into()),
                            },
                            ensemblr_client::SettingChange {
                                key: "app.git.deleteLocalBranchOnArchive".to_owned(),
                                value: Some(false.into()),
                            },
                        ],
                    },
                ),
                pending(5, None, write("runQueued")),
            ],
        ),
        4 => (
            turn(
                "Look over the diff and leave comments where it needs work.",
                "I've read the whole diff. Waiting on the terminal agent's comments before I sum up.",
            ),
            vec![pending(6, None, write("addDiffComments"))],
        ),
        _ => {
            let other = timeline::app(SessionState::Running)
                .store()
                .sessions
                .values()
                .filter(|summary| {
                    summary.workspace == workspace() && summary.id != fixtures::session()
                })
                .min_by(|a, b| a.rank.cmp(&b.rank))
                .map(|summary| summary.id);
            (
                turn(
                    "Fix the login redirect for deep links.",
                    "Reading `auth/callback.rs` and `auth/redirect.rs` first.",
                ),
                vec![pending(7, other, write("mergePullRequest"))],
            )
        }
    }
}
