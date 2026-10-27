//! Settings' Hotkeys pane, on a page framed as the Settings screen frames
//! it: once with the global shortcut bound, two in-app shortcuts on one
//! keystroke and the recorder waiting, and once on a desktop without the
//! shortcuts portal, sending with Ctrl+Enter.

use std::fs;
use std::path::Path;

use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _, Window,
    div, px, size,
};
use gpui_component::{ActiveTheme as _, Theme, ThemeMode};

use super::headless_app;
use crate::model::shortcuts::{Command, Keys, SendKey};
use crate::model::status::{Hotkey, Trigger};
use crate::state::shortcuts;
use crate::ui::main_window::key_binding;
use crate::ui::settings::hotkeys::HotkeysPane;

/// What the pane shows.
#[derive(Clone, Copy)]
enum Scene {
    /// The portal bound Ctrl+Alt+Space; New Chat is on Quit's keys, Search
    /// on a key text fields use, and Next Task is being recorded.
    Bound,
    /// No portal: the command to bind by hand. Ctrl+Enter sends.
    NoPortal,
}

/// The pane with room around it, as the Settings screen lays it out.
struct Page {
    pane: Entity<HotkeysPane>,
}

impl Render for Page {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .px_8()
            .py_6()
            .child(div().max_w(px(760.)).child(self.pane.clone()))
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let model = cx.update(|cx| shortcuts::start(None, key_binding, cx));
    cx.update(|cx| {
        let hotkey = match scene {
            Scene::Bound => Hotkey::Bound {
                triggers: vec![Trigger {
                    id: "quick-panel".to_owned(),
                    keys: "Ctrl+Alt+Space".to_owned(),
                }],
                configurable: true,
            },
            Scene::NoPortal => Hotkey::Unavailable {
                reason: "the desktop has no GlobalShortcuts portal".to_owned(),
            },
        };
        app.update(cx, |app, cx| app.set_hotkey(hotkey, cx));
        model.update(cx, |model, cx| match scene {
            Scene::Bound => {
                model.rebind(Command::NewChat, Keys::ctrl("q"), cx);
                model.rebind(Command::SearchTasks, Keys::ctrl("v"), cx);
            }
            Scene::NoPortal => model.set_send_key(SendKey::CtrlEnter, cx),
        });
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window = cx
        .open_window(size(px(860.), px(1280.)), |window, cx| {
            let pane = cx.new(|cx| HotkeysPane::new(app.clone(), window, cx));
            if matches!(scene, Scene::Bound) {
                pane.update(cx, |pane, cx| pane.record(Command::NextTask, window, cx));
            }
            let view = cx.new(|_| Page { pane });
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_hotkeys_pane() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Bound, "settings-hotkeys"),
        (Scene::NoPortal, "settings-hotkeys-no-portal"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
}
