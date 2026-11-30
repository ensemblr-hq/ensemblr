//! The real General pane and Main window, seeded with local update snapshots.

use std::path::Path;

use ensemblr_ui::updates::fixtures::Case;
use gpui_component::ThemeMode;

use super::{render_scenes, surfaces::open_main};
use crate::model::selection::SettingsSection;

/// What to render from a local update snapshot.
#[derive(Clone, Copy)]
enum Surface {
    Settings,
    Notice,
    Confirmation,
}

/// Renders each update state, notice and restart question in light and dark.
pub(super) fn render_updates() {
    use Surface::{Confirmation, Notice, Settings};
    render_scenes(
        &[
            ((Case::Idle, Settings), "updates-settings-idle"),
            ((Case::Off, Settings), "updates-settings-off"),
            ((Case::Checking, Settings), "updates-settings-checking"),
            (
                (Case::Downloading, Settings),
                "updates-settings-downloading",
            ),
            ((Case::Ready, Settings), "updates-settings-ready"),
            ((Case::Installing, Settings), "updates-settings-installing"),
            ((Case::Failed, Settings), "updates-settings-failed"),
            ((Case::Retry, Settings), "updates-settings-retry"),
            ((Case::Blocked, Settings), "updates-settings-blocked"),
            (
                (Case::Translocated, Settings),
                "updates-settings-translocated",
            ),
            ((Case::RolledBack, Settings), "updates-settings-rolled-back"),
            (
                (Case::Unsupported, Settings),
                "updates-settings-unsupported",
            ),
            ((Case::Developer, Settings), "updates-settings-developer"),
            ((Case::Nix, Settings), "updates-settings-nix"),
            ((Case::Homebrew, Settings), "updates-settings-homebrew"),
            ((Case::Ready, Notice), "updates-notice-ready"),
            ((Case::Blocked, Notice), "updates-notice-blocked"),
            ((Case::Ready, Confirmation), "updates-busy"),
        ],
        render,
    );
}

/// Seeds the requested `case` and captures its `surface` in `mode` at `path`.
fn render((case, surface): (Case, Surface), mode: ThemeMode, path: &Path) {
    let mut opened = open_main(mode, |app, cx| {
        app.preview_updates(case.snapshot(), cx);
        if matches!(surface, Surface::Settings) {
            app.show_settings_section(SettingsSection::General, cx);
        }
    });
    if matches!(surface, Surface::Confirmation) {
        let window = opened.window;
        let app = opened.app.clone();
        opened.cx.update(|cx| {
            if let Some(updates) = app.read(cx).updates().cloned() {
                updates.update(cx, |updates, cx| {
                    updates.preview_confirmation(3, window, cx);
                });
            }
        });
        opened.redraw();
    }
    opened.shoot(path);
}
