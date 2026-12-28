//! The Task header's Publish panel, the one popover no other scene shows
//! open: with two Published copies, and off while this Machine isn't signed
//! in to a Sync server. The Task has messages, so its composer offers no
//! Account or Harness choice.

use std::path::Path;

use concierge_client::{PublishedCopy, TaskInfo};
use concierge_core::AccountChoice;
use gpui_component::ThemeMode;

use super::surfaces::{Opened, open_main};
use super::{accounts, task_id, tasks};
use crate::state::now_ms;

const DAY: u64 = 24 * 60 * 60 * 1000;

/// What the panel has to show.
#[derive(Clone, Copy)]
enum Scene {
    Copies,
    SignedOut,
}

fn copies() -> Vec<PublishedCopy> {
    let now = now_ms();
    let copy = |id: &str, ago: u64| PublishedCopy {
        id: id.to_owned(),
        url: format!("https://sync.lovelace-labs.example/p/{id}"),
        published: now - ago,
    };
    vec![
        copy("k2r9m4xq", 2 * 60 * 60 * 1000),
        copy("a7c1d0ve", 3 * DAY),
    ]
}

/// The March invoices Task in `mode`'s theme, signed in to two Accounts
/// when `signed_in`, with its Project in the work one, or to none.
fn open_started_task(mode: ThemeMode, signed_in: bool) -> Opened {
    let mut opened = open_main(mode, |app, cx| {
        if signed_in {
            accounts::sign_in_to_both(app, cx);
        }
        app.select(Some(task_id(1)), cx);
    });
    opened.attach(TaskInfo {
        account: if signed_in {
            accounts::work()
        } else {
            AccountChoice::ThisMachineOnly
        },
        ..tasks().remove(0)
    });
    opened
}

/// The March invoices Task with its Publish panel open, in `mode`'s theme,
/// `signed_in` to a Sync server or not. Returns the window. The panel opens as
/// its button opens it, not by a press at a point: the header's buttons move
/// as their labels change.
pub(super) fn open_publish_panel(mode: ThemeMode, signed_in: bool) -> Opened {
    let mut opened = open_started_task(mode, signed_in);
    let main = opened.main.clone();
    opened.cx.update(|cx| {
        let model = main
            .read(cx)
            .task_view()
            .map(|view| view.read(cx).model().clone())
            .unwrap();
        model.update(cx, |model, cx| {
            let shown = if signed_in { copies() } else { Vec::new() };
            model.show_published_copies(signed_in, shown, cx);
        });
    });
    opened.redraw();
    opened.cx.update(|cx| {
        let view = main.read(cx).task_view().cloned().unwrap();
        view.update(cx, |view, cx| view.set_publish_open(true, cx));
    });
    opened.redraw();
    opened
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    open_publish_panel(mode, matches!(scene, Scene::Copies)).save(path);
}

/// Renders the Publish panel scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_popovers() {
    super::render_scenes(
        &[
            (Scene::Copies, "surface-publish-panel"),
            (Scene::SignedOut, "surface-publish-panel-signed-out"),
        ],
        render,
    );
}
