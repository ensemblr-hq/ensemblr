//! Tooltips, hovered as the user hovers them, at 1280×800, over a timeline
//! with a long shell command: the Plan toggle's long tooltip with its
//! shortcut, which wraps; the panel toggle at the window's top right
//! corner, which shifts left to stay inside; and the sidebar's Settings
//! button at the bottom, whose tooltip goes above it.

use std::path::Path;
use std::time::Duration;

use ensemblr_ui::snapshots::{Shot, shoot_with};
use ensemblr_ui::theme::Look;
use gpui::{
    AnyWindowHandle, AppContext as _, HeadlessAppContext, Modifiers, MouseMoveEvent, Point, px,
    size,
};
use gpui_component::ThemeMode;
use serde_json::json;

use super::chat::fixtures::{prompt, text, tool_call};
use super::chat::timeline::idle_with;
use super::{Chromes, Shown};
use crate::model::chat::timeline::Row;

/// The start of each file's name.
pub(super) const NAME: &str = "tooltip";

/// The command from the owner's report, cut off at the window's edge.
const COMMAND: &str = "which figlet toilet 2>&1; timeout 90 nix shell nixpkgs#toilet \
    nixpkgs#figlet -c sh -c 'for f in future pagga smblock; do echo \"== toilet $f\"; \
    toilet -f $f ensemblr; done; for f in colossal; do echo \"== figlet $f\"; \
    figlet -f $f ensemblr; done'";

/// A file deep in a repository.
const PATH: &str = "/home/you/code/ensemblr/apps/ensemblr/crates/ensemblr-app/src/ui/\
    chat/composer/attachments/preview/thumbnails.rs";

/// Each scene: its name and where the pointer rests in the Linux chrome
/// and in the Mac one, whose title band has no window controls.
/// A point in the window, in px.
type At = (f32, f32);

const SCENES: [(&str, At, At); 3] = [
    ("long", (610., 733.), (610., 733.)),
    ("edge", (1163., 18.), (1257., 18.)),
    ("button", (242., 780.), (242., 780.)),
];

fn rows() -> Vec<Row> {
    vec![
        prompt(1, 1, "Sketch the wordmark in a few ASCII fonts."),
        text(2, 1, "Checking whether figlet and toilet are around first."),
        tool_call(3, 1, "Bash", json!({ "command": COMMAND }), &[]),
        tool_call(4, 1, "Read", json!({ "file_path": PATH }), &[]),
        text(5, 1, "Both fonts rendered; the sketches are below."),
    ]
}

/// Rests the pointer at `at` until its tooltip shows; panics, naming
/// `name`, when that changes nothing on screen, as the control has moved
/// away, and leaves the window as it was beside the scenes.
fn hover(
    name: &str,
    scene: &str,
    fixed: At,
    dir: &Path,
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
) {
    let frame = |cx: &mut HeadlessAppContext| {
        cx.capture_screenshot(window)
            .unwrap_or_else(|error| panic!("{name}: couldn't capture the window: {error}"))
    };
    let before = frame(cx);
    let at = resting_place(scene, fixed);
    cx.update_window(window, |_, window, cx| {
        let event = MouseMoveEvent {
            position: Point::new(px(at.0), px(at.1)),
            pressed_button: None,
            modifiers: Modifiers::default(),
        };
        window.dispatch_event(gpui::InputEvent::to_platform_input(event), cx);
    })
    .unwrap_or_else(|error| panic!("{name}: the window is gone: {error}"));
    cx.run_until_parked();
    // GPUI shows a tooltip half a second after the pointer stops.
    cx.advance_clock(Duration::from_millis(600));
    cx.run_until_parked();
    if frame(cx) == before {
        let missed = dir.join(format!("{name}-missed.png"));
        let _ = std::fs::create_dir_all(dir).map(|()| before.save(&missed));
        panic!(
            "{name}: the hover at {at:?} changed nothing on screen; has its control moved? \
             The window is in {}",
            missed.display()
        );
    }
}

/// Where the pointer rests for `scene`: on the control it names, wherever
/// the composer's toolbar puts it, else at `fixed`.
fn resting_place(scene: &str, fixed: At) -> At {
    let control = match scene {
        "long" => "composer-plan-mode",
        _ => return fixed,
    };
    ensemblr_ui::probe::bounds(control).map_or(fixed, |bounds| {
        let centre = bounds.center();
        (f32::from(centre.x), f32::from(centre.y))
    })
}

/// Renders each scene light and dark, in both chromes, into `dir`;
/// answers each file's name and hash.
pub(super) fn render(dir: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for (scene, on_linux, on_mac) in SCENES {
        for (mode_name, mode) in [("light", ThemeMode::Light), ("dark", ThemeMode::Dark)] {
            for (chrome_name, chrome) in Chromes::Both.each() {
                let at = if chrome_name == "mac" {
                    on_mac
                } else {
                    on_linux
                };
                let name = format!("{NAME}-{scene}-1280x800-{mode_name}-{chrome_name}");
                let shot = Shot {
                    name: &name,
                    size: size(px(1280.), px(800.)),
                    mode,
                    chrome,
                };
                let hash = shoot_with(
                    dir,
                    &shot,
                    Look::Ensemblr,
                    |window, cx| {
                        super::keys_follow(chrome, cx);
                        let view = idle_with(rows(), chrome, window, cx);
                        cx.new(|_| Shown(view))
                    },
                    |cx, window| hover(&name, scene, at, dir, cx, window),
                );
                files.push((format!("{name}.png"), hash));
            }
        }
    }
    files
}
