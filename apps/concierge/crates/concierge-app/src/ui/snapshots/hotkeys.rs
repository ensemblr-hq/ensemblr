//! Settings' Hotkeys pane, on a page framed as the Settings screen frames
//! it: once with the global shortcut bound, two in-app shortcuts on one
//! keystroke and the recorder waiting, once on a desktop without the
//! shortcuts portal, sending with Ctrl+Enter, and once on a Mac where
//! another app holds the global keys, or one of them.

use std::path::Path;

use ensemblr_ui::keys::KeyStyle;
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
    /// The global shortcuts alone, bound, as Linux shows them.
    BoundLinux,
    /// No portal: the command to bind by hand. Ctrl+Enter sends.
    NoPortal,
    /// A Mac where another app holds both global shortcuts' keys.
    TakenMac,
    /// A Mac where another app holds only the copied-text shortcut's keys.
    OneTakenMac,
}

/// The hotkeys a desktop bound, each shortcut's id and keys, with whether it
/// offers to change them.
fn bound(shortcuts: [(&str, &str); 2], configurable: bool) -> Hotkey {
    Hotkey::Bound {
        triggers: shortcuts
            .map(|(id, keys)| Trigger {
                id: id.to_owned(),
                keys: keys.to_owned(),
            })
            .to_vec(),
        configurable,
    }
}

/// How tall the window is for `scene`. A Mac build writes the in-app
/// shortcuts with the Mac's keys, so a Linux scene there ends above them.
fn height(scene: Scene) -> f32 {
    match scene {
        _ if !cfg!(target_os = "macos") => 1280.,
        Scene::Bound => 1280.,
        Scene::BoundLinux | Scene::TakenMac | Scene::OneTakenMac => 405.,
        Scene::NoPortal => 490.,
    }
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

/// Draws the pane in `scene` and `mode` and saves the picture at `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    let model = cx.update(|cx| shortcuts::start(None, key_binding, cx));
    cx.update(|cx| {
        match scene {
            Scene::Bound => {}
            Scene::BoundLinux | Scene::NoPortal => cx.set_global(KeyStyle { mac: false }),
            Scene::TakenMac | Scene::OneTakenMac => cx.set_global(KeyStyle { mac: true }),
        }
        let hotkey = match scene {
            Scene::Bound if cfg!(target_os = "macos") => bound(
                [("quick-panel", "⌃⌥Space"), ("share-selection", "⌃⌥S")],
                false,
            ),
            Scene::Bound | Scene::BoundLinux => bound(
                [
                    ("quick-panel", "Ctrl+Alt+Space"),
                    ("share-selection", "Ctrl+Alt+S"),
                ],
                true,
            ),
            Scene::NoPortal => Hotkey::Unavailable {
                reason: "the desktop has no GlobalShortcuts portal".to_owned(),
            },
            Scene::TakenMac => Hotkey::Unavailable {
                reason: "another app holds the keys".to_owned(),
            },
            Scene::OneTakenMac => {
                bound([("quick-panel", "⌃⌥Space"), ("share-selection", "")], false)
            }
        };
        app.update(cx, |app, cx| app.set_hotkey(hotkey, cx));
        model.update(cx, |model, cx| match scene {
            Scene::Bound | Scene::BoundLinux => {
                model.rebind(Command::NewChat, Keys::ctrl("q"), cx);
                model.rebind(Command::SearchTasks, Keys::ctrl("v"), cx);
            }
            Scene::NoPortal => model.set_send_key(SendKey::CtrlEnter, cx),
            Scene::TakenMac | Scene::OneTakenMac => {}
        });
        Theme::change(mode, None, cx);
        cx.refresh_windows();
    });
    let window = cx
        .open_window(size(px(860.), px(height(scene))), |window, cx| {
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
    super::save(&image, path);
}

/// Renders the Hotkeys pane scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_hotkeys_pane() {
    super::render_scenes(
        &[
            (Scene::Bound, "settings-hotkeys"),
            (Scene::BoundLinux, "settings-hotkeys-linux"),
            (Scene::NoPortal, "settings-hotkeys-no-portal"),
            (Scene::TakenMac, "settings-hotkeys-taken-mac"),
            (Scene::OneTakenMac, "settings-hotkeys-one-taken-mac"),
        ],
        render,
    );
}
