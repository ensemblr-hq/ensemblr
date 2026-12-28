//! Where a child worktree shows outside the Agents panel (phase 21, part
//! C2): `title-band-child` (the chat tab's glyph, a sub-agent's header
//! line and the title band's branch chip), `sidebar-worktrees` and
//! `board-worktrees` (the count on a row and a card),
//! `timeline-worktree-cards` (the cut, the merge, a refused merge and the
//! discard as ledger lines) and `worktree-discard-confirm` (the question
//! before a discard).

use ensemblr_client::ClientError;
use ensemblr_client::{
    SessionDetail, SessionState, SessionSummary, WorkspaceSummary, WorkspacesEvent, WorktreeSummary,
};
use ensemblr_core::timeline::{EntryKind, TimelineEntry};
use ensemblr_core::{
    BranchName, HarnessId, SessionId, ThinkingLevel, WorktreeId, WorktreeName, WorktreeState,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};
use serde_json::json;

use super::chat::composer::{app_with, chat_window};
use super::chat::fixtures::{entry, prompt, text, tool_call};
use super::chat::timeline::idle_with_ledger;
use super::fixtures::{SELECTED, crowded};
use super::{Chromes, Scene};
use crate::model::chat::TabKey;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::review::agents::dialogs::{Choice, Pick, act, confirm_discard};

/// Every scene of this part.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("title-band-child", title_band_child),
        scene("sidebar-worktrees", sidebar_worktrees),
        scene("board-worktrees", board_worktrees),
        scene("timeline-worktree-cards", timeline_cards),
        scene("worktree-discard-confirm", discard_confirm),
        scene("worktree-merge-confirm", merge_confirm),
    ]
}

/// A live child worktree of the selected Workspace's root branch
/// `you/fix-the-login-redirect`.
fn child(n: u128, name: &str, working: u32) -> WorktreeSummary {
    WorktreeSummary {
        id: WorktreeId::from_uuid(uuid::Uuid::from_u128(
            0x0195_0000_0000_7000_8000_0000_0000_0000 + n,
        )),
        name: WorktreeName::new(name).unwrap_or_else(|_| unreachable!("fixture names are valid")),
        branch: BranchName::new(format!(
            "you/fix-the-login-redirect--{}",
            name.to_lowercase()
        ))
        .unwrap_or_else(|_| unreachable!("fixture branches are valid")),
        state: WorktreeState::Live,
        ahead: Some(2),
        behind: Some(0),
        dirty: Some(1),
        sessions: working.max(1),
        working,
        path: None,
    }
}

/// `app` with `children` on Workspace `n`.
fn with_children(app: &mut AppState, n: u128, children: Vec<WorktreeSummary>) {
    let Some(summary) = app.store().workspace(workspace_id(n)).cloned() else {
        return;
    };
    // Each child's branch hangs off the Workspace's own, as a real cut's does.
    let children = children
        .into_iter()
        .filter_map(|child| {
            let tail = child.name.as_str().to_lowercase();
            let branch = ensemblr_core::worktree::child_branch(&summary.branch, &tail).ok()?;
            Some(WorktreeSummary { branch, ..child })
        })
        .collect();
    app.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(
        WorkspaceSummary {
            children,
            ..summary
        },
    )));
}

/// The crowded fixtures with children on three Workspaces: the selected
/// one has three, one with a Session at work; the second has one; the third
/// two, both idle.
fn crowded_with_children() -> AppState {
    let mut app = crowded();
    with_children(
        &mut app,
        SELECTED,
        vec![
            child(1, "Auth", 1),
            child(2, "Docs", 0),
            child(3, "Cache", 0),
        ],
    );
    with_children(&mut app, 2, vec![child(4, "Spike", 0)]);
    with_children(
        &mut app,
        3,
        vec![child(5, "Redirects", 0), child(6, "Tests", 0)],
    );
    app
}

/// The question before a child worktree is discarded, over the crowded
/// window, drawn with `chrome` in `window` and built with `cx`.
fn discard_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded_with_children());
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let review = main.read(cx).review().clone();
    let pick = Pick {
        id: child(2, "Docs", 0).id,
        name: "Docs".to_owned(),
        branch: "you/fix-the-login-redirect--docs".to_owned(),
    };
    window.defer(cx, move |window, cx| {
        confirm_discard(review, workspace_id(SELECTED), &pick, window, cx);
    });
    main.into()
}

/// The question before a child worktree is merged back, over the crowded
/// window, drawn with `chrome` in `window` and built with `cx`.
fn merge_confirm(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded_with_children());
    let layout = cx.new(|_| Layout::in_memory());
    let state = app.clone();
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let review = main.read(cx).review().clone();
    let pick = Pick {
        id: child(2, "Docs", 0).id,
        name: "Docs".to_owned(),
        branch: "you/fix-the-login-redirect--docs".to_owned(),
    };
    window.defer(cx, move |window, cx| {
        let at = (&state, &review);
        act(Choice::Merge, at, workspace_id(SELECTED), &pick, window, cx);
    });
    main.into()
}

/// The Main window on `app`, drawn with `chrome` in `window` through `cx`.
/// Returns the view.
pub(super) fn window_on(
    app: AppState,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}

/// The Main window of an app that failed to reach its daemon with `error`,
/// drawn with `chrome` in `window` through `cx`. Returns the view.
pub(super) fn failed_window(
    error: ClientError,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let mut app = AppState::offline();
    app.fold(Feed::Failed(error));
    window_on(app, chrome, window, cx)
}

/// The sidebar's rows with the count of live children.
fn sidebar_worktrees(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    window_on(crowded_with_children(), chrome, window, cx)
}

/// The Board's cards with the count of live children.
fn board_worktrees(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    super::board::on_board(crowded_with_children(), |_, _| {}, chrome, window, cx)
}

/// Session `n` of the selected Workspace.
fn session(n: u128) -> SessionId {
    SessionId::from_uuid(uuid::Uuid::from_u128(
        0x0196_0000_0000_7000_8000_0000_0000_0000 + n,
    ))
}

/// A Session named `name`, `depth` deep under `parent`, in `worktree`.
fn session_in(
    n: u128,
    name: &str,
    (depth, parent): (u8, Option<u128>),
    worktree: Option<WorktreeId>,
) -> SessionSummary {
    SessionSummary {
        name: Some(name.to_owned()),
        rank: format!("{n:0>4}"),
        depth,
        parent: parent.map(session),
        worktree,
        thinking: Some(ThinkingLevel::High),
        ..SessionSummary::new(
            session(n),
            workspace_id(SELECTED),
            HarnessId::ClaudeCode,
            Some("claude-opus-4-1".to_owned()),
            SessionState::Running,
        )
    }
}

/// A root chat, a chat and a Leaf in the Auth child; the Leaf's tab open:
/// the fork glyph on the child's tab, the Leaf's header line and the title
/// band's chip.
fn title_band_child(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let auth = child(1, "Auth", 2);
    let sessions = vec![
        session_in(1, "Plan the redirect fix", (0, None), None),
        session_in(2, "Rewrite the login handler", (0, None), Some(auth.id)),
        session_in(3, "Read the session store", (2, Some(2)), Some(auth.id)),
    ];
    let mut app = app_with(sessions, TabKey::Session(session(3)), None);
    with_children(&mut app, SELECTED, vec![auth, child(2, "Docs", 0)]);
    chat_window(
        app,
        Some(SessionDetail::default()),
        chrome,
        window,
        cx,
        |_, _, _, _| {},
    )
}

/// The four ledger lines: a cut, a merge back, a refused merge and a
/// discard.
fn timeline_cards(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with_ledger(card_rows(), 1, chrome, window, cx)
}

/// A call's result as a follower of its line.
fn result(output: &serde_json::Value, failed: bool) -> TimelineEntry {
    entry(
        0,
        0,
        EntryKind::ToolResult {
            call: String::new(),
            output: output.to_string(),
            is_error: failed,
            truncated: false,
        },
    )
}

/// The daemon's answer to a merge that would conflict, as the agent gets it:
/// the envelope's words and the refusal's data. Returns the answer.
fn refused_merge() -> serde_json::Value {
    let files = ["docs/login.md", "docs/index.md"];
    json!({
        "ok": false,
        "code": "conflict",
        "error": "Merging would conflict in: docs/login.md, docs/index.md. Nothing changed. \
                  Ask the child's agent to merge the root branch into its own branch and resolve \
                  these files (send it a follow-up with `mcp__ensemblr__ensemblr_send_follow_up`), \
                  then merge again.",
        "refusal": {"code": "conflicts", "files": files},
    })
}

/// A turn's rows: the prompt, then the four worktree calls.
fn card_rows() -> Vec<crate::model::chat::timeline::Row> {
    let merge = |seq, worktree: &str, output: serde_json::Value, failed| {
        tool_call(
            seq,
            1,
            "mcp__ensemblr__ensemblr_merge_worktree",
            json!({"worktreeId": worktree}),
            &[result(&output, failed)],
        )
    };
    vec![
        prompt(
            1,
            1,
            "Split the login rewrite into two worktrees, then bring them back.",
        ),
        text(
            2,
            1,
            "Cutting one worktree for the handler and one for the docs.",
        ),
        tool_call(
            3,
            1,
            "mcp__ensemblr__ensemblr_start_conversation",
            json!({"title": "Rewrite the login handler", "worktreeName": "Auth"}),
            &[result(
                &json!({"worktree": "Auth", "rootBranch": "you/fix-the-login-redirect"}),
                false,
            )],
        ),
        merge(
            4,
            "Auth",
            json!({"name": "Auth", "rootBranch": "you/fix-the-login-redirect", "filesChanged": 4}),
            false,
        ),
        merge(5, "Docs", refused_merge(), true),
        tool_call(
            6,
            1,
            "mcp__ensemblr__ensemblr_discard_worktree",
            json!({"worktreeId": "Docs"}),
            &[result(
                &json!({
                    "name": "Docs",
                    "snapshotRef":
                        "refs/ensemblr/worktrees/01970000-0000-7000-8000-00000000d0c5",
                }),
                false,
            )],
        ),
    ]
}
