//! Tooltips, hovered as the user hovers them, at every size, over a timeline
//! with a long shell command: the Plan toggle's long tooltip with its
//! shortcut, which wraps; the panel toggle at the window's top right
//! corner, which shifts left to stay inside; the sidebar's Settings
//! button at the bottom, whose tooltip goes above it; a Read's path, a
//! link under the pointer whose tip holds the full path in mono; an image
//! read's picture, which opens in a tab; and History's lock on an unlocked
//! row, shown under the pointer, and a locked row's box, which says why it
//! can't be ticked.

use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use serde_json::json;

use super::Chromes;
use super::chat::fixtures::{prompt, text, tool_call};
use super::chat::timeline::idle_with;
use super::surface::{Driver, Surface};
use crate::model::chat::timeline::Row;
use crate::model::workspaces::testing::workspace_id;

/// The command from the owner's report, cut off at the window's edge.
const COMMAND: &str = "which figlet toilet 2>&1; timeout 90 nix shell nixpkgs#toilet \
    nixpkgs#figlet -c sh -c 'for f in future pagga smblock; do echo \"== toilet $f\"; \
    toilet -f $f ensemblr; done; for f in colossal; do echo \"== figlet $f\"; \
    figlet -f $f ensemblr; done'";

/// A file deep in a repository.
const PATH: &str = "/home/you/code/ensemblr/apps/ensemblr/crates/ensemblr-app/src/ui/\
    chat/composer/attachments/preview/thumbnails.rs";

/// How long the pointer rests: GPUI shows a tooltip half a second after
/// it stops.
const REST: u64 = 600;

/// The sizes where the open ledger's tool lines are on screen: at the
/// smallest the answer below them fills the timeline, and its rows sit
/// above the view out of the scroller's reach.
const LEDGER_SHOWN: [(&str, f32, f32); 4] = [SIZES[1], SIZES[2], SIZES[3], SIZES[4]];

/// Each scene, the pointer resting on its control until the tooltip shows.
pub(super) fn surfaces() -> Vec<Surface> {
    let scene = |name, act: fn(&mut Driver<'_>)| Surface {
        name,
        sizes: &SIZES,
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
        scene("tooltip-button", |d| {
            d.hover("sidebar-settings");
            d.wait(REST);
        }),
        Surface {
            name: "tooltip-history-lock",
            sizes: &SIZES,
            chromes: Chromes::Both,
            build: super::shell::history_locked,
            act: Some(|d| {
                d.hover(&format!("history-lock-{}", workspace_id(52)));
                d.wait(REST);
            }),
        },
        Surface {
            name: "tooltip-history-locked-tick",
            sizes: &SIZES,
            chromes: Chromes::Both,
            build: super::shell::history_locked,
            act: Some(|d| {
                d.hover(&format!("history-tick-slot-{}", workspace_id(55)));
                d.wait(REST);
            }),
        },
        Surface {
            name: "tooltip-path-link",
            sizes: &LEDGER_SHOWN,
            chromes: Chromes::Both,
            build: super::chat::timeline::ledger_open,
            act: Some(|d| {
                d.hover("tool-path-detail");
                d.wait(REST);
            }),
        },
        Surface {
            name: "tooltip-answer-path-chip",
            sizes: &SIZES,
            chromes: Chromes::Both,
            build: super::chat::rich::answer_path_chips,
            act: Some(|d| {
                d.hover("answer-path-chip");
                d.wait(REST);
            }),
        },
        Surface {
            name: "tooltip-read-picture",
            sizes: &SIZES,
            chromes: Chromes::Both,
            build: super::chat::rich::image_read,
            act: Some(|d| {
                d.hover("read-picture");
                d.wait(REST);
            }),
        },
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
