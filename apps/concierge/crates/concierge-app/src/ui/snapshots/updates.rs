//! The real General pane and Main window, seeded with local update snapshots.

use std::path::Path;

use ensemblr_ui::updates::fixtures::Case;
use gpui::{InputEvent as _, Point, ScrollDelta, ScrollEvent, TouchPhase, px};
use gpui_component::ThemeMode;

use super::{render_scenes, surfaces::open_main_size};
use crate::model::selection::SettingsSection;

/// What to render from a local update snapshot.
#[derive(Clone, Copy)]
enum Surface {
    Settings,
    Toast,
    TaskToast,
    Confirmation,
    AutomationPaused,
}

/// Renders each update state, toast and restart question in light and dark.
pub(super) fn render_updates() {
    use Surface::{AutomationPaused, Confirmation, Settings, TaskToast, Toast};
    let scenes = [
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
        ((Case::Ready, Toast), "updates-notice-ready"),
        ((Case::Blocked, Toast), "updates-notice-blocked"),
        ((Case::Ready, TaskToast), "updates-notice-task"),
        ((Case::Ready, Confirmation), "updates-busy"),
        ((Case::Ready, AutomationPaused), "updates-automation-paused"),
    ];
    let only = std::env::var(ensemblr_ui::snapshots::runner::ONLY).unwrap_or_default();
    let selected = only
        .split(',')
        .filter(|name| name.starts_with("updates-"))
        .collect::<Vec<_>>();
    for (name, size) in [("min", crate::app::MIN_SIZE), ("large", (1440., 900.))] {
        let names = scenes.map(|(_, scene)| format!("{scene}-{name}"));
        let sized = scenes
            .iter()
            .zip(&names)
            .filter_map(|(&(case, scene), name)| {
                (selected.is_empty() || selected.contains(&scene)).then_some((case, name.as_str()))
            })
            .collect::<Vec<_>>();
        render_scenes(&sized, |case, mode, path| render(case, mode, path, size));
    }
}

/// Seeds the requested `case` and captures its `surface` in `mode` at `path`.
fn render((case, surface): (Case, Surface), mode: ThemeMode, path: &Path, size: (f32, f32)) {
    let mut opened = open_main_size(mode, size, |app, cx| {
        app.preview_updates(case.snapshot(), cx);
        if matches!(surface, Surface::Settings) {
            app.show_settings_section(SettingsSection::General, cx);
        }
        if matches!(surface, Surface::AutomationPaused) {
            app.start_new_automation(cx);
        }
        if matches!(surface, Surface::TaskToast) {
            app.select(Some(super::task_id(1)), cx);
        }
    });
    if matches!(surface, Surface::TaskToast) {
        opened.attach(super::tasks().remove(0));
    }
    if matches!(surface, Surface::Settings) {
        let (width, height) = size;
        let scroll = ScrollEvent {
            position: Point::new(px(width - 100.), px(height * 0.6)),
            delta: ScrollDelta::Pixels(Point::new(px(0.), px(-height * 2.))),
            touch_phase: TouchPhase::Moved,
            ..ScrollEvent::default()
        };
        opened
            .cx
            .update_window(opened.window, |_, window, cx| {
                window.dispatch_event(scroll.to_platform_input(), cx);
            })
            .unwrap();
        opened.redraw();
    }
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
    if matches!(surface, Surface::AutomationPaused) {
        let app = opened.app.clone();
        opened.cx.update(|cx| {
            if let Some(updates) = app.read(cx).updates().cloned() {
                updates.update(cx, ensemblr_ui::updates::Updates::preview_restart_pending);
            }
        });
        opened.redraw();
    }
    opened.shoot(path);
}
