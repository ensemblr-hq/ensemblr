//! The Share picker (ADR 0039), in the states a person should look at:
//! files sent with Open with, a page and its selected text from the browser
//! with a search typed, and a new Task in a Project.

use std::path::Path;

use concierge_client::{TaskInfo, TaskListEvent};
use concierge_core::Share;
use gpui::{AppContext as _, px, size};
use gpui_component::{Theme, ThemeMode};

use super::{headless_app, projects, tasks};
use crate::state::app::ListFeed;
use crate::state::now_ms;
use crate::state::share::SharePickerState;
use crate::ui::share_picker::{HEIGHT, SharePicker, WIDTH};

/// What the picker shows.
#[derive(Clone, Copy)]
enum Scene {
    /// Two files from Open with, nothing typed.
    Files,
    /// A page, its link and the text selected on it, and "lis" typed.
    Page,
    /// A screenshot, with a new Task's Project moved to "Taxes 2026".
    NewInProject,
    /// Opened by the selection shortcut, the text not here yet.
    Reading,
    /// More files and text than a Share takes.
    LeftOut,
    /// Opened by the selection shortcut with nothing to take.
    NoSelection,
}

const MINUTE: u64 = 60_000;

/// The sample Tasks, last active minutes to days ago.
fn recent_tasks() -> Vec<TaskInfo> {
    let now = now_ms();
    let ago = [12, 95, 60 * 5, 60 * 26, 60 * 24 * 3, 60 * 24 * 9];
    tasks()
        .into_iter()
        .zip(ago)
        .map(|(task, minutes)| TaskInfo {
            last_activity: now - minutes * MINUTE,
            ..task
        })
        .collect()
}

/// Returns what is shared with Concierge in `scene`.
fn share(scene: Scene) -> Share {
    match scene {
        Scene::Files => Share::new()
            .with_file("/home/me/Documents/Invoices/acme-march.pdf")
            .with_file("/home/me/Pictures/receipt-2026-03-14.jpg"),
        Scene::Page => Share::new()
            .with_text(
                "Trams 28 and 12 climb through Alfama to the castle. Buy a Viva Viagem card \
                 at any metro station; a day ticket covers trams, buses and the Santa Justa \
                 lift.",
            )
            .with_title("Getting around Lisbon — the complete guide")
            .with_link("https://example.com/lisbon/getting-around"),
        Scene::NewInProject => {
            Share::new().with_file("/home/me/Pictures/Screenshots/Screenshot_20261010_093012.png")
        }
        Scene::Reading | Scene::NoSelection => Share::new(),
        Scene::LeftOut => (1..=25)
            .fold(Share::new(), |share, n| {
                share.with_file(format!("/home/me/Pictures/Lisbon/photo-{n:02}.jpg"))
            })
            .with_text(&"Trams 28 and 12 climb through Alfama to the castle. ".repeat(2500)),
    }
}

/// Writes the Share picker in `scene` and `mode`'s theme to `path`. It notifies
/// the picker before the capture: a headless window draws again only when a
/// view in it notifies, so a scene that changes nothing after the theme would
/// keep its first, light frame.
fn render_share_picker(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.receive(
                ListFeed::Event(TaskListEvent::Resubscribed(recent_tasks())),
                cx,
            );
            app.projects_loaded(projects(), cx);
        });
    });
    let mut picker = None;
    let window = cx
        .open_window(size(px(WIDTH), px(HEIGHT)), |window, cx| {
            let selection = matches!(scene, Scene::Reading | Scene::NoSelection);
            let view =
                cx.new(|cx| SharePicker::new(app.clone(), share(scene), selection, window, cx));
            picker = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let picker = picker.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    match scene {
        Scene::Files | Scene::LeftOut => {}
        Scene::Reading => cx.update(|cx| {
            let state = picker.read(cx).state().clone();
            state.update(cx, SharePickerState::read_selection_again);
        }),
        Scene::NoSelection => cx.update(|cx| {
            let state = picker.read(cx).state().clone();
            state.update(cx, SharePickerState::read_selection);
        }),
        Scene::Page => cx
            .update_window(window.into(), |_, window, cx| {
                picker.update(cx, |picker, cx| picker.type_query("lis", window, cx));
            })
            .unwrap(),
        Scene::NewInProject => cx.update(|cx| {
            let state = picker.read(cx).state().clone();
            state.update(cx, |state, cx| state.cycle_project(1, cx));
        }),
    }
    cx.update(|cx| picker.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    super::save(&image, path);
}

/// Renders the Share picker scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_share_picker() {
    super::render_scenes(
        &[
            (Scene::Files, "share-files"),
            (Scene::Page, "share-page"),
            (Scene::NewInProject, "share-new-in-project"),
            (Scene::Reading, "share-reading-selection"),
            (Scene::LeftOut, "share-left-out"),
            (Scene::NoSelection, "share-no-selection"),
        ],
        render_share_picker,
    );
}
