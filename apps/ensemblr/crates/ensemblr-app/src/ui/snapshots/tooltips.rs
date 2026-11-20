//! Tooltips, hovered as the user hovers them, at 1280×800, over a timeline
//! with a long shell command: the Plan toggle's long tooltip with its
//! shortcut, which wraps; the panel toggle at the window's top right
//! corner, which shifts left to stay inside; and the sidebar's Settings
//! button at the bottom, whose tooltip goes above it.

use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use serde_json::json;

use super::Chromes;
use super::chat::fixtures::{prompt, text, tool_call};
use super::chat::timeline::idle_with;
use super::surface::{Driver, Surface};
use crate::model::chat::timeline::Row;

/// The command from the owner's report, cut off at the window's edge.
const COMMAND: &str = "which figlet toilet 2>&1; timeout 90 nix shell nixpkgs#toilet \
    nixpkgs#figlet -c sh -c 'for f in future pagga smblock; do echo \"== toilet $f\"; \
    toilet -f $f ensemblr; done; for f in colossal; do echo \"== figlet $f\"; \
    figlet -f $f ensemblr; done'";

/// A file deep in a repository.
const PATH: &str = "/home/you/code/ensemblr/apps/ensemblr/crates/ensemblr-app/src/ui/\
    chat/composer/attachments/preview/thumbnails.rs";

/// 1280×800, alone.
const AT_1280: [(&str, f32, f32); 1] = [("1280x800", 1280., 800.)];

/// How long the pointer rests: GPUI shows a tooltip half a second after
/// it stops.
const REST: u64 = 600;

/// Each scene, the pointer resting on its control until the tooltip shows.
pub(super) fn surfaces() -> Vec<Surface> {
    let scene = |name, act: fn(&mut Driver<'_>)| Surface {
        name,
        sizes: &AT_1280,
        chromes: Chromes::Both,
        build: timeline,
        act: Some(act),
    };
    vec![
        scene("tooltip-long", |d| {
            d.hover("composer-plan-mode");
            d.wait(REST);
        }),
        scene("tooltip-edge", |d| {
            d.hover("toggle-right-panel");
            d.wait(REST);
        }),
        // The sidebar's Settings button, which no probe names.
        scene("tooltip-button", |d| {
            d.hover_at(242., 780.);
            d.wait(REST);
        }),
    ]
}

/// The timeline with the long command.
fn timeline(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    idle_with(rows(), chrome, window, cx)
}

fn rows() -> Vec<Row> {
    vec![
        prompt(1, 1, "Sketch the wordmark in a few ASCII fonts."),
        text(2, 1, "Checking whether figlet and toilet are around first."),
        tool_call(3, 1, "Bash", json!({ "command": COMMAND }), &[]),
        tool_call(4, 1, "Read", json!({ "file_path": PATH }), &[]),
        text(5, 1, "Both fonts rendered; the sketches are below."),
    ]
}
