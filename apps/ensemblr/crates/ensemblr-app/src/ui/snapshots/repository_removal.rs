//! The dialog that removes a repository from every computer (ADR 0286): with
//! clones here and on a member, with one computer that can't be reached, blocked by
//! another computer's live Workspaces, and with long names.

use ensemblr_client::{WorkspaceSummary, WorkspacesEvent};
use ensemblr_core::Lifecycle;
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fleet_scenes::{fleet_entry, own};
use super::{Chromes, Scene};
use crate::model::Connection;
use crate::model::workspaces::testing::{project, project_id, workspace};
use crate::state::app::{AppState, Feed};
use crate::state::environments::Slot;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;
use crate::ui::sidebar::dialogs::delete_project;

/// What a scene's computers hold of the repository.
struct Held {
    /// The repository's name.
    name: &'static str,
    /// The Fleet member that has a clone too.
    member: &'static str,
    /// Whether that member has live Workspaces of it rather than archived.
    live_there: bool,
    /// The members that can't be reached.
    away: &'static [&'static str],
}

/// Returns the dialog's scenes.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("repository-delete", |chrome, window, cx| {
            over_main(
                &Held {
                    name: "website",
                    member: "studio",
                    live_there: false,
                    away: &["build-box"],
                },
                chrome,
                window,
                cx,
            )
        }),
        scene("repository-delete-blocked", |chrome, window, cx| {
            over_main(
                &Held {
                    name: "website",
                    member: "studio",
                    live_there: true,
                    away: &[],
                },
                chrome,
                window,
                cx,
            )
        }),
        scene("repository-delete-long", |chrome, window, cx| {
            over_main(
                &Held {
                    name: "internationalization-toolkit-for-storefronts",
                    member: "rendering-workstation-under-the-desk",
                    live_there: false,
                    away: &[
                        "travel-laptop-with-the-long-name",
                        "build-server-in-the-basement-rack",
                        "conference-room-mac-mini",
                    ],
                },
                chrome,
                window,
                cx,
            )
        }),
    ]
}

/// Workspace `n` of Project `of`, archived unless `live`.
///
/// # Arguments
///
/// * `n` - the Workspace's number.
/// * `of` - its Project's.
/// * `live` - whether it stays live.
///
/// # Returns
///
/// Its summary.
fn made(n: u128, of: u128, live: bool) -> WorkspaceSummary {
    let mut made = workspace(n, of, "balakirev");
    if !live {
        made.lifecycle = Lifecycle::Archived;
    }
    made
}

/// The summaries of one computer: clone `n` of `name`, with `workspaces`.
///
/// # Arguments
///
/// * `n` - the clone's number.
/// * `name` - the repository's name.
/// * `workspaces` - its Workspaces there.
///
/// # Returns
///
/// What a subscription starts from.
fn holding(n: u128, name: &str, workspaces: Vec<WorkspaceSummary>) -> Feed {
    let mut clone = project(n, name);
    clone.origin = Some("github.com/acme/web".to_owned());
    Feed::Event(WorkspacesEvent::Resubscribed {
        projects: vec![clone],
        workspaces,
        sessions: Vec::new(),
        harnesses: Vec::new(),
    })
}

/// The Main window with the dialog over it.
///
/// # Arguments
///
/// * `held` - what the computers hold.
/// * `chrome` - the window's chrome.
/// * `window` - the window drawn.
/// * `cx` - the app's context.
///
/// # Returns
///
/// The Main window's view.
fn over_main(held: &Held, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let member = fleet_entry(2, held.member, Connection::Ready, false);
    let away = held
        .away
        .iter()
        .zip(3u8..)
        .map(|(name, n)| fleet_entry(n, name, Connection::Unreachable, false));
    let mut app = AppState::offline()
        .with_environments(Some(own()), std::iter::once(member).chain(away).collect());
    app.fold_into(
        Slot::Own,
        holding(1, held.name, vec![made(1, 1, false), made(2, 1, false)]),
    );
    app.fold_into(
        Slot::Other(0),
        holding(101, held.name, vec![made(101, 101, held.live_there)]),
    );
    let app = cx.new(|_| app);
    let layout = cx.new(|_| Layout::in_memory());
    let shown = app.clone();
    let view = cx.new(|cx| MainWindow::new(shown, layout, chrome, window, cx));
    window.defer(cx, move |window, cx| {
        delete_project(app, project_id(1), window, cx);
    });
    view.into()
}
