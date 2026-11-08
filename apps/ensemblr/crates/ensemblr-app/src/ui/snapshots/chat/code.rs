//! A code block in the agent's answer with the pointer over it, which
//! shows its "Copy code" in the header beside its language: the shared
//! Markdown draws it (`ensemblr_ui::markdown::Answer`), as in Concierge.
//! The `timeline-kinds` scene with the pointer on its TypeScript block,
//! at 1440×900 and 1280×800.

use std::path::Path;

use ensemblr_ui::snapshots::{Shot, shoot_with};
use ensemblr_ui::theme::Look;
use gpui::{
    AnyWindowHandle, AppContext as _, HeadlessAppContext, Modifiers, MouseMoveEvent, Point, px,
    size,
};
use gpui_component::ThemeMode;

use super::super::{Chromes, Shown};
use super::timeline::kinds;

/// The scene's name, the start of each file's.
pub(in crate::ui::snapshots) const NAME: &str = "timeline-code-hovered";

/// The sizes it renders at, and a point on the TypeScript block at each,
/// away from its button: the council's 1440×900 and the old 1280×800.
const SIZES: [((f32, f32), (f32, f32)); 2] =
    [((1440., 900.), (700., 290.)), ((1280., 800.), (700., 150.))];

/// Moves the pointer onto the block; panics, naming `name`, when that
/// changes nothing on screen, as the block has moved away.
fn hover(name: &str, on: (f32, f32), cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    let frame = |cx: &mut HeadlessAppContext| {
        cx.capture_screenshot(window)
            .unwrap_or_else(|error| panic!("{name}: couldn't capture the window: {error}"))
    };
    let before = frame(cx);
    cx.update_window(window, |_, window, cx| {
        let event = MouseMoveEvent {
            position: Point::new(px(on.0), px(on.1)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(gpui::InputEvent::to_platform_input(event), cx);
    })
    .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
    cx.run_until_parked();
    let after = frame(cx);
    assert!(
        after != before,
        "{name}: the hover at {on:?} changed nothing on screen; has the code block moved?"
    );
}

/// Renders the scene light and dark, in both chromes, into `dir`; answers
/// each file's name and hash.
pub(in crate::ui::snapshots) fn render(dir: &Path) -> Vec<(String, String)> {
    let mut shot_files = Vec::new();
    for ((width, height), on) in SIZES {
        for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            for (chrome_name, chrome) in Chromes::Both.each() {
                let name = format!("{NAME}-{width}x{height}-{mode_name}-{chrome_name}");
                let shot = Shot {
                    name: &name,
                    size: size(px(width), px(height)),
                    mode,
                    chrome,
                };
                let hash = shoot_with(
                    dir,
                    &shot,
                    Look::Ensemblr,
                    |window, cx| {
                        super::super::keys_follow(chrome, cx);
                        let view = kinds(chrome, window, cx);
                        cx.new(|_| Shown(view))
                    },
                    |cx, window| hover(&name, on, cx, window),
                );
                shot_files.push((format!("{name}.png"), hash));
            }
        }
    }
    shot_files
}
