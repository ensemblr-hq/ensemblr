//! The sidebar's search results and Task row menu, and the Main window's
//! banners about the daemon.

use std::path::Path;

use concierge_client::{ClientError, EntryId, SearchHit, SnippetPart, TaskListEvent};
use concierge_core::MachineId;
use gpui_component::ThemeMode;

use super::open;
use crate::state::app::ListFeed;
use crate::ui::snapshots::{MACHINE, accounts, render_scenes, task_id, tasks};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// A search that found two Tasks.
    Results,
    /// A search that found nothing.
    NoMatch,
    /// The connection dropped and comes back by itself.
    Reconnecting,
    /// Something answers on the socket, but not properly.
    NotResponding,
    /// The daemon is older than the app.
    Mismatch,
    /// The menu of a Task outside a Project, with two Accounts signed in.
    RowMenu,
}

/// Returns the two Tasks a search for "march" finds.
fn hits() -> Vec<SearchHit> {
    let hit = |task, before: &str, after: &str| SearchHit {
        task: task_id(task),
        entry: EntryId {
            machine: MACHINE.parse::<MachineId>().unwrap(),
            sequence: 1,
        },
        at: 0,
        snippet: vec![
            SnippetPart::Text(before.to_owned()),
            SnippetPart::Match("March".to_owned()),
            SnippetPart::Text(after.to_owned()),
        ],
    };
    vec![
        hit(
            1,
            "Sort the ",
            " invoices into one summary I can send to my accountant.",
        ),
        hit(
            6,
            "Compare the receipts from January to ",
            " with the bank statement.",
        ),
    ]
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let mut opened = open(mode, |app, cx| match scene {
        Scene::Results | Scene::NoMatch => app.select(Some(task_id(1)), cx),
        Scene::Reconnecting => app.receive(ListFeed::Event(TaskListEvent::Disconnected), cx),
        Scene::NotResponding => app.receive(
            ListFeed::Failed(ClientError::Handshake(
                "it closed the connection".to_owned(),
            )),
            cx,
        ),
        Scene::Mismatch => app.daemon_version_checked("0.0.1".to_owned(), cx),
        Scene::RowMenu => accounts::sign_in_to_both(app, cx),
    });
    if matches!(scene, Scene::RowMenu) {
        opened.right_click(120., 158.);
    }
    let search = match scene {
        Scene::Results => Some(("march", hits())),
        Scene::NoMatch => Some(("quarterly forecast", Vec::new())),
        Scene::Reconnecting | Scene::NotResponding | Scene::Mismatch | Scene::RowMenu => None,
    };
    if let Some((query, hits)) = search {
        opened.attach(tasks().remove(0));
        opened.in_window(|main, window, cx| {
            main.update(cx, |main, cx| main.show_search(query, hits, window, cx));
        });
    }
    opened.save(path);
}

/// Renders the search and banner scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_guide_main_window() {
    render_scenes(
        &[
            (Scene::Results, "guide-search-results"),
            (Scene::NoMatch, "guide-search-no-match"),
            (Scene::Reconnecting, "guide-banner-reconnecting"),
            (Scene::NotResponding, "guide-banner-not-responding"),
            (Scene::Mismatch, "guide-banner-version-mismatch"),
            (Scene::RowMenu, "guide-task-row-move-to-account"),
        ],
        render,
    );
}
