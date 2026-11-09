//! Settings panes scrolled down to a group the window's first screen
//! doesn't reach, light and dark, in both chromes: Appearance's Timeline,
//! where *Load images from the web* is (ADR 0132), at 1440×900, and
//! Models' Text generation with Advanced open (ADR 0147) at the smallest
//! size.

use std::path::Path;

use ensemblr_ui::snapshots::{Shot, shoot_with};
use ensemblr_ui::theme::Look;
use ensemblr_ui::title_bar::Chrome;
use gpui::{
    AnyView, AnyWindowHandle, App, AppContext as _, HeadlessAppContext, Modifiers, Point,
    ScrollDelta, ScrollEvent, TouchPhase, Window, px, size,
};
use gpui_component::ThemeMode;

use super::{Chromes, Shown};

/// The scene's name, the start of each file's.
pub(super) const NAME: &str = "settings-appearance-timeline";

/// The Text generation scene's name.
pub(super) const TEXT_GENERATION: &str = "settings-models-text-generation-scrolled";

/// Where the wheel turns: over the pane, at every size.
const ON_PANE: (f32, f32) = (700., 400.);

/// How far down Appearance goes: past Theme, Colour and Motion, so Code
/// and Timeline show.
const DOWN: f32 = 1300.;

/// How far down Models goes: past New Sessions and Review.
const TO_TEXT_GENERATION: f32 = 430.;

/// Turns the wheel `down` over the pane.
fn scroll(name: &str, down: f32, cx: &mut HeadlessAppContext, window: AnyWindowHandle) {
    cx.update_window(window, |_, window, cx| {
        let event = ScrollEvent {
            position: Point::new(px(ON_PANE.0), px(ON_PANE.1)),
            delta: ScrollDelta::Pixels(Point::new(px(0.), px(-down))),
            modifiers: Modifiers::default(),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        };
        window.dispatch_event(gpui::InputEvent::to_platform_input(event), cx);
    })
    .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
    cx.run_until_parked();
}

/// What builds a scrolled scene's view.
type Build = fn(Chrome, &mut Window, &mut App) -> AnyView;

/// Renders Appearance's Timeline into `dir`; answers each file's name and
/// hash.
pub(super) fn render(dir: &Path) -> Vec<(String, String)> {
    shoot_scrolled(
        dir,
        NAME,
        ("1440x900", 1440., 900.),
        DOWN,
        super::settings::appearance,
    )
}

/// Renders Models' Text generation at the smallest size into `dir`.
pub(super) fn render_text_generation(dir: &Path) -> Vec<(String, String)> {
    shoot_scrolled(
        dir,
        TEXT_GENERATION,
        ensemblr_ui::snapshots::SIZES[0],
        TO_TEXT_GENERATION,
        super::settings::models_text_generation,
    )
}

/// `build`'s view at `size`, turned `down`, light and dark, both chromes.
fn shoot_scrolled(
    dir: &Path,
    scene: &str,
    (size_name, width, height): (&str, f32, f32),
    down: f32,
    build: Build,
) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
        for (chrome_name, chrome) in Chromes::Both.each() {
            let name = format!("{scene}-{size_name}-{mode_name}-{chrome_name}");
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
                    super::keys_follow(chrome, cx);
                    let view = build(chrome, window, cx);
                    cx.new(|_| Shown(view))
                },
                |cx, window| scroll(&name, down, cx, window),
            );
            files.push((format!("{name}.png"), hash));
        }
    }
    files
}
