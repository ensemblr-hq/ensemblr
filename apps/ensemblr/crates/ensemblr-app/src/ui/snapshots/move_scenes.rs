//! Part C4's scenes: the Move dialog and what it says (clean, busy, a
//! Harness the target can't run, too large), a Move running on a row and a
//! card, and History's lines for a copy a Move left (phase 19, part C4 §8.4).

use std::path::{Path, PathBuf};

use ensemblr_client::move_workspace::MoveStep;
use ensemblr_client::{DaemonStatus, SshTarget};
use ensemblr_client::{HarnessInfo, MoveBusy, MoveCheck, Readiness, WorkspacesEvent};
use ensemblr_core::paths::Places;
use ensemblr_core::product::Product;
use ensemblr_core::{EnvironmentId, HarnessId, MoveId, MovedTo, SessionId};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::{self, SELECTED};
use super::{Chromes, Scene};
use crate::model::Connection;
use crate::model::View;
use crate::model::environment::Reach;
use crate::model::moving::MoveProgress;
use crate::model::workspaces::testing::workspace_id;
use crate::state::app::{AppState, Feed};
use crate::state::environments::EnvironmentConn;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::move_to;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("move-dialog", |chrome, window, cx| {
            dialog(clean(), ready(), chrome, window, cx)
        }),
        scene("move-dialog-busy", |chrome, window, cx| {
            dialog(busy(), ready(), chrome, window, cx)
        }),
        scene("move-dialog-harness-warning", |chrome, window, cx| {
            dialog(clean(), signed_out(), chrome, window, cx)
        }),
        scene("move-dialog-too-large", |chrome, window, cx| {
            dialog(too_large(), ready(), chrome, window, cx)
        }),
        scene("move-progress", progress),
        scene("moved-away-history-row", |chrome, window, cx| {
            history(false, chrome, window, cx)
        }),
        scene("move-unfinished-banner", |chrome, window, cx| {
            history(true, chrome, window, cx)
        }),
    ]
}

fn env(n: u128) -> EnvironmentId {
    EnvironmentId::from_uuid(uuid::Uuid::from_u128(n))
}

/// The crowded fixtures with a second Environment connected and a third
/// that can't be reached, both reached over `ssh` so they carry their names.
fn state() -> AppState {
    let saved = |n, name: &str, host: &str, connection| {
        let target = SshTarget {
            host: host.to_owned(),
            user: Some("you".to_owned()),
            port: None,
            identity: None,
        };
        let mut conn = EnvironmentConn::saved(env(n), name.to_owned(), Reach::Ssh(target, None));
        conn.connection = connection;
        conn
    };
    let own = DaemonStatus {
        product: Product::built(),
        version: "0.3.0".to_owned(),
        pid: 4242,
        places: Places::under(Path::new("/home/you/.local/share/dev.ensemblr.app")),
        environment: env(1),
        machine: "ci-mac".to_owned(),
        home: PathBuf::from("/home/you"),
        addresses: Vec::new(),
    };
    fixtures::crowded().with_environments(
        Some(own),
        vec![
            saved(2, "Studio server", "studio.local", Connection::Ready),
            saved(3, "Build box", "build.example.com", Connection::Unreachable),
        ],
    )
}

fn main_window(
    app: &gpui::Entity<AppState>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Entity<MainWindow> {
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app.clone(), layout, chrome, window, cx))
}

/// The selected Workspace's first Session, for the busy lines to name.
fn session() -> SessionId {
    state()
        .store()
        .sessions_of(workspace_id(SELECTED))
        .next()
        .map_or_else(
            || SessionId::from_uuid(uuid::Uuid::nil()),
            |session| session.id,
        )
}

const MIB: u64 = 1024 * 1024;

fn clean() -> MoveCheck {
    MoveCheck {
        busy: Vec::new(),
        harnesses: vec![HarnessId::ClaudeCode, HarnessId::Codex],
        estimate: 120 * MIB,
        limit: 4 * 1024 * MIB,
        origin: Some("github.com/you/ensemblr".to_owned()),
    }
}

fn busy() -> MoveCheck {
    MoveCheck {
        busy: vec![
            MoveBusy::Turn { session: session() },
            MoveBusy::Queued {
                session: session(),
                count: 2,
            },
            MoveBusy::RunScript {
                name: "dev".to_owned(),
            },
        ],
        ..clean()
    }
}

fn too_large() -> MoveCheck {
    MoveCheck {
        estimate: 5 * 1024 * MIB,
        ..clean()
    }
}

fn info(harness: HarnessId, readiness: Readiness) -> HarnessInfo {
    HarnessInfo {
        harness,
        readiness,
        program: None,
        can_branch: true,
    }
}

/// Returns a Harness that runs at a tested version.
fn running() -> Readiness {
    Readiness::Ready {
        version: "2.1.0".to_owned(),
        fit: ensemblr_client::VersionFit::Tested,
    }
}

fn ready() -> Vec<HarnessInfo> {
    vec![
        info(HarnessId::ClaudeCode, running()),
        info(HarnessId::Codex, running()),
    ]
}

fn signed_out() -> Vec<HarnessInfo> {
    vec![
        info(HarnessId::ClaudeCode, running()),
        info(HarnessId::Codex, Readiness::NotSignedIn),
    ]
}

/// The dialog open over the selected Workspace, answered as `check` and
/// `harnesses` say.
fn dialog(
    check: MoveCheck,
    harnesses: Vec<HarnessInfo>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| state());
    let main = main_window(&app, chrome, window, cx);
    window.defer(cx, move |window, cx| {
        if let Some(view) = move_to::open(&app, workspace_id(SELECTED), window, cx) {
            view.update(cx, |view, cx| view.answered(&check, &harnesses, cx));
        }
    });
    main.into()
}

/// Two Moves on the Board, a card and its row each: one sending, one
/// unpacking.
fn progress(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut state = state();
    let (sending, unpacking) = (fixtures::in_progress(), workspace_id(3));
    let steps = [
        (
            sending,
            MoveStep::Sending {
                sent: 40 * MIB,
                total: 100 * MIB,
            },
        ),
        (unpacking, MoveStep::Unpacking),
    ];
    for (workspace, step) in steps {
        let key = state.key(workspace);
        let mut moving = MoveProgress::begin("Studio server".to_owned());
        moving.step = step;
        state.moves_mut().show(key, moving);
    }
    crate::ui::snapshots::board::on_board(state, |_, _| {}, chrome, window, cx)
}

/// History with a copy that moved away (`unfinished` false) or one whose
/// Move waits for its target.
fn history(unfinished: bool, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut state = state();
    let moved = workspace_id(52);
    if let Some(mut summary) = state.store().workspace(moved).cloned() {
        summary.moved_to = Some(MovedTo {
            environment: env(2),
            machine: "Studio server".to_owned(),
            mv: MoveId::from_uuid(uuid::Uuid::from_u128(77)),
        });
        state.fold(Feed::Event(WorkspacesEvent::WorkspaceChanged(summary)));
    }
    if unfinished {
        let waiting = workspace_id(53);
        let key = state.key(waiting);
        state.moves_mut().show_unfinished(key, "Studio server");
    }
    let app = cx.new(|_| state);
    let main = main_window(&app, chrome, window, cx);
    app.update(cx, |app, cx| app.show(View::History, cx));
    main.into()
}
