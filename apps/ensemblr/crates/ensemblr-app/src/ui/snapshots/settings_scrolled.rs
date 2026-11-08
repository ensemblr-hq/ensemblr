//! Appearance scrolled down to its Timeline group, where *Load images from
//! the web* is (ADR 0132), at 1440×900, light and dark, in both chromes.

use std::path::Path;

use ensemblr_ui::snapshots::{Shot, shoot_with};
use ensemblr_ui::theme::Look;
use gpui::{
    AnyWindowHandle, AppContext as _, HeadlessAppContext, Modifiers, Point, ScrollDelta,
    ScrollWheelEvent, TouchPhase, px, size,
};
use gpui_component::ThemeMode;

use super::{Chromes, Shown};

/// The scene's name, the start of each file's.
pub(super) const NAME: &str = "settings-appearance-timeline";

/// Where the wheel turns: over the pane.
const ON_PANE: (f32, f32) = (900., 450.);

/// How far down: past Theme, Colour and Motion, so Code and Timeline show.
const DOWN: f32 = 1300.;

/// Turns the wheel over the pane.
fn scroll(name: &str, cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, window, cx| {
        let event = ScrollWheelEvent {
            position: Point::new(px(ON_PANE.0), px(ON_PANE.1)),
            delta: ScrollDelta::Pixels(Point::new(px(0.), px(-DOWN))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
        };
        window.dispatch_event(gpui::InputEvent::to_platform_input(event), cx);
    })
    .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
    cx.run_until_parked();
}

/// Renders the scene into `dir`; answers each file's name and hash.
pub(super) fn render(dir: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        for (chrome_name, chrome) in Chromes::Both.each() {
            let name = format!("{NAME}-1440x900-{mode_name}-{chrome_name}");
            let shot = Shot {
                name: &name,
                size: size(px(1440.), px(900.)),
                mode,
                chrome,
            };
            let hash = shoot_with(
                dir,
                &shot,
                Look::Ensemblr,
                |window, cx| {
                    super::keys_follow(chrome, cx);
                    let view = super::settings::appearance(chrome, window, cx);
                    cx.new(|_| Shown(view))
                },
                |cx, window| scroll(&name, cx, window),
            );
            files.push((format!("{name}.png"), hash));
        }
    }
    files
}
