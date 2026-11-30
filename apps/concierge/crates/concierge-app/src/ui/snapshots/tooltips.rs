//! Tooltips in the Task, hovered as the user hovers them: a long shell
//! command's row near the window's right edge (the tooltip that ran off the
//! window), a row reading a file by a long path, and the sidebar button's
//! short tooltip with its shortcut, near the left edge.

use std::path::Path;
use std::time::Duration;

use concierge_client::{Author, Entry, EntryKind, TaskInfo};
use gpui_component::ThemeMode;

use super::surfaces::{Opened, open_main};
use super::{entry, task_id, tasks};
use crate::state::shortcuts;
use crate::ui::main_window::key_binding;

/// The command from the owner's report, cut off at the window's edge.
const COMMAND: &str = "which figlet toilet 2>&1; timeout 90 nix shell nixpkgs#toilet \
    nixpkgs#figlet -c sh -c 'for f in future pagga smblock; do echo \"== toilet $f\"; \
    toilet -f $f ensemblr; done; for f in colossal; do echo \"== figlet $f\"; \
    figlet -f $f ensemblr; done'";

/// A file deep in a Project's folders.
const PATH: &str = "/home/ada/Documents/Lovelace Labs/Finance/Invoices/2026/Q1/March/\
    vendors/acme-gmbh/2026-03-14-invoice-INV-20931-final-signed.pdf";

/// The probe of the title band's button that shows or hides the sidebar.
const SIDEBAR_TOGGLE: &str = "toggle-sidebar";

/// Which tooltip the scene hovers.
#[derive(Clone, Copy)]
enum Scene {
    Command,
    Path,
    Button,
}

fn history() -> Vec<Entry> {
    let says = |sequence, author, text: &str| {
        entry(
            sequence,
            EntryKind::Message {
                author,
                text: text.to_owned(),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sender: None,
            },
        )
    };
    let calls = |sequence, call: &str, tool: &str, input: serde_json::Value| {
        entry(
            sequence,
            EntryKind::ToolCall {
                call: call.to_owned(),
                tool: tool.to_owned(),
                input: input.to_string(),
            },
        )
    };
    let returns = |sequence, call: &str| {
        entry(
            sequence,
            EntryKind::ToolResult {
                call: call.to_owned(),
                output: "ok".to_owned(),
                failed: false,
                refused: false,
            },
        )
    };
    vec![
        says(1, Author::User, "Sketch the wordmark in a few ASCII fonts."),
        says(
            2,
            Author::Claude,
            "Checking whether figlet and toilet are around first.",
        ),
        calls(
            3,
            "c1",
            "Bash",
            serde_json::json!({
                "command": COMMAND,
                "description": "Rendered wordmark sketches with toilet and figlet fonts",
            }),
        ),
        returns(4, "c1"),
        calls(5, "c2", "Read", serde_json::json!({ "file_path": PATH })),
        returns(6, "c2"),
        says(
            7,
            Author::Claude,
            "Both fonts rendered; the sketches are below.",
        ),
    ]
}

/// The Task with the sample history, the in-app shortcuts bound.
fn open(mode: ThemeMode) -> Opened {
    let mut opened = open_main(mode, |app, cx| app.select(Some(task_id(1)), cx));
    opened.cx.update(|cx| {
        shortcuts::start(None, key_binding, cx);
    });
    opened.attach_with(
        TaskInfo {
            ..tasks().remove(0)
        },
        history(),
    );
    opened
}

/// Hovers the scene's tooltip in `mode` and writes the window to `path`.
/// The button's scene hovers its probed middle, so a layout change can't
/// leave the pointer on empty space. GPUI shows a tooltip half a second after
/// the pointer stops, so the clock advances 600 ms before the shot.
///
/// # Parameters
/// - `scene`: which tooltip to hover.
/// - `mode`: the theme.
/// - `path`: where to write the PNG.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let mut opened = open(mode);
    match scene {
        Scene::Command => opened.hover(1100., 217.),
        Scene::Path => opened.hover(1100., 245.),
        Scene::Button => opened.hover_probed(SIDEBAR_TOGGLE),
    }
    opened.cx.advance_clock(Duration::from_millis(600));
    opened.redraw();
    opened.save(path);
}

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_tooltips() {
    super::render_scenes(
        &[
            (Scene::Command, "tooltip-command"),
            (Scene::Path, "tooltip-path"),
            (Scene::Button, "tooltip-button"),
        ],
        render,
    );
}
