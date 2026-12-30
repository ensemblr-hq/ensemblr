//! The file chips of a chat, for the surfaces that open their menus: a prompt
//! with one in its words and a stored text under its bubble, and an answer
//! that cites a file.

use ensemblr_client::{SessionState, SessionSummary, WorkspacesEvent};
use ensemblr_core::attachment::{Attachment, AttachmentKind};
use ensemblr_core::message::Token;
use ensemblr_core::timeline::{EntryKind, TimelineSeq};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::composer::{MakeTimeline, open_tab};
use super::fixtures;
use super::timeline::app;
use crate::model::chat::timeline::Row;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::chat::timeline::SessionTimeline;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::snapshots::fixtures::SELECTED;
use crate::ui::snapshots::open_in::offer_targets;

/// What the owner asked.
const ASKED: &str = "Where does redirect.rs check the origin? The log is attached.";
/// What the agent answered.
const ANSWERED: &str =
    "In `src/auth/origin.rs:18`, which the redirect calls before it leaves the app.";

/// The prompt: a file of the worktree in its words, a paste under it.
fn prompt() -> Row {
    let file = |kind, name: &str, path: &str| Attachment {
        kind,
        name: name.to_owned(),
        path: path.into(),
        bytes: 2_048,
        preview: None,
    };
    let name = "redirect.rs";
    let start = ASKED.find(name).unwrap_or_default();
    let at = |byte: usize| u32::try_from(byte).unwrap_or_default();
    let token = Token {
        range: at(start)..at(start + name.len()),
        attachment: file(AttachmentKind::File, name, "src/auth/redirect.rs"),
    };
    let log = Attachment {
        preview: Some("302 /login\n302 //evil.example".to_owned()),
        ..file(
            AttachmentKind::Text,
            "access.log",
            ".context/attachments/3f9a/access.log",
        )
    };
    fixtures::alone(fixtures::entry(
        1,
        1,
        EntryKind::UserPrompt {
            text: ASKED.to_owned(),
            steered: false,
            tokens: vec![token],
            tray: vec![log],
            linked: Vec::new(),
            checkpoint: None,
            prompt_id: None,
            continued_by: None,
        },
    ))
}

/// The state of [`app`] with its open Session a sub-agent's, whose chat has no
/// composer under it.
pub(crate) fn sub_agents() -> AppState {
    let mut app = app(SessionState::Idle);
    let session = app.store().sessions[&fixtures::session()].clone();
    let sub_agent = SessionSummary {
        depth: 1,
        ..session
    };
    app.fold(Feed::Event(WorkspacesEvent::SessionsChanged(vec![
        sub_agent,
    ])));
    app
}

/// The Main window in `chrome`, its open chat showing the exchange, built with
/// `window` and `cx`.
pub(in crate::ui::snapshots) fn exchange(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let rows = vec![prompt(), fixtures::text(2, 1, ANSWERED)];
    showing(app(SessionState::Idle), rows, chrome, window, cx)
}

/// The Main window in `chrome`, its open chat a sub-agent's that was only just
/// asked, so the prompt's chip is near the window's bottom, built with
/// `window` and `cx`.
pub(in crate::ui::snapshots) fn asked_of_a_sub_agent(
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    showing(sub_agents(), vec![prompt()], chrome, window, cx)
}

/// The Main window over `app` in `chrome`, its open chat showing `rows`, its
/// Workspace's worktree at `/work` and Open in's targets found, built with
/// `window` and `cx`.
fn showing(
    app: AppState,
    rows: Vec<Row>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| app);
    app.update(cx, |app, cx| {
        app.place_worktree(workspace_id(SELECTED), "/work".into(), cx);
    });
    offer_targets(&app, chrome, cx);
    let layout = cx.new(|_| Layout::in_memory());
    let main = cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx));
    let timeline: MakeTimeline = Box::new(|session, cx| {
        let cited = ("src/auth/origin.rs:18", "/work/src/auth/origin.rs");
        cx.new(|_| {
            SessionTimeline::with_rows(session, rows, Vec::new(), Some(fixtures::idle_detail()))
                .with_paths(TimelineSeq(2), [(cited.0.to_owned(), cited.1.into())])
        })
    });
    open_tab(&main, Some(timeline), window, cx, |_, _, _, _| {});
    main.into()
}
