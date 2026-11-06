//! The Task header's Publish panel, the one popover no other scene shows
//! open: with two Published copies, and off while this Machine isn't signed
//! in to a Sync server.

use std::path::Path;

use concierge_client::PublishedCopy;
use gpui_component::ThemeMode;

use super::surfaces::{Opened, render_each};
use super::surfaces_menus::open_task;
use crate::ui::parts::now_ms;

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

/// The March invoices Task with its Publish panel open.
pub(super) fn open_publish_panel(mode: ThemeMode, signed_in: bool) -> Opened {
    let mut opened = open_task(mode);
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
    // Opened as its button does, not by a press at a point: the header's
    // buttons move as their labels change.
    opened.cx.update(|cx| {
        let view = main.read(cx).task_view().cloned().unwrap();
        view.update(cx, |view, cx| view.set_publish_open(true, cx));
    });
    opened.redraw();
    opened
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    open_publish_panel(mode, matches!(scene, Scene::Copies)).save(path);
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_popovers() {
    render_each(
        &[
            (Scene::Copies, "surface-publish-panel"),
            (Scene::SignedOut, "surface-publish-panel-signed-out"),
        ],
        render,
    );
}
