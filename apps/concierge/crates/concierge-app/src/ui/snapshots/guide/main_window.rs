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
    /// A search whose excerpts are longer than the sidebar shows.
    LongResults,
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

/// Returns hits whose excerpts need more lines than the sidebar shows: words
/// with matches all through them, line breaks, and one word without a space.
fn long_hits() -> Vec<SearchHit> {
    let text = |part: &str| SnippetPart::Text(part.to_owned());
    let found = |part: &str| SnippetPart::Match(part.to_owned());
    let hit = |task, snippet| SearchHit {
        task: task_id(task),
        snippet,
        ..hits().remove(0)
    };
    vec![
        hit(
            1,
            vec![
                text("Sort the "),
                found("March"),
                text(" invoices, then the "),
                found("March"),
                text(" receipts, then the "),
                found("March"),
                text(" statements into one summary for "),
                found("March"),
                text(" that the accountant can read without opening any of them."),
            ],
        ),
        hit(
            6,
            vec![
                text("Totals by week:\n"),
                found("March"),
                text(" 2\n"),
                found("March"),
                text(" 9\n"),
                found("March"),
                text(" 16\n"),
                found("March"),
                text(" 23"),
            ],
        ),
        hit(2, vec![found("March"), text(&"/receipts".repeat(20))]),
    ]
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let mut opened = open(mode, |app, cx| match scene {
        Scene::Results | Scene::LongResults | Scene::NoMatch => app.select(Some(task_id(1)), cx),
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
        Scene::LongResults => Some(("march", long_hits())),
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
            (Scene::LongResults, "search-long-excerpt"),
            (Scene::NoMatch, "guide-search-no-match"),
            (Scene::Reconnecting, "guide-banner-reconnecting"),
            (Scene::NotResponding, "guide-banner-not-responding"),
            (Scene::Mismatch, "guide-banner-version-mismatch"),
            (Scene::RowMenu, "guide-task-row-move-to-account"),
        ],
        render,
    );
}
