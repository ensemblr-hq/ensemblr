//! The banners the Main window stacks for what works only in part: a missing
//! tray icon, global shortcuts that couldn't be bound, a Claude Code that is
//! too old or couldn't be checked, and a daemon that can't be reached.

use std::path::Path;
use std::time::Duration;

use concierge_client::{
    ClaudeCheck, ClaudeStatus, ClientError, Fixes, HarnessCheck, HarnessStatus, SetupCheck,
};
use concierge_core::Harness;
use gpui_component::ThemeMode;

use super::open;
use crate::model::status::{Hotkey, Tray};
use crate::state::app::{AppState, ListFeed};
use crate::ui::snapshots::{render_scenes, task_id, tasks};

/// What the window shows.
#[derive(Clone, Copy)]
enum Scene {
    /// No tray icon, no global shortcuts and a Claude Code too old.
    Desktop,
    /// Claude Code and Codex couldn't be checked, and asking again failed.
    Checks,
    /// The daemon took the connection and never answered.
    CantReach,
}

/// How long the app waits for the daemon's answer.
const ANSWER_WITHIN: Duration = Duration::from_secs(120);

/// Returns why the system's own code can't put the tray icon up: the menu
/// bar's words on macOS, the desktop's on Linux.
const fn no_tray() -> &'static str {
    if cfg!(target_os = "macos") {
        "not on the main thread"
    } else {
        "no status notifier host"
    }
}

/// Returns what the daemon says of a Harness's `program` that took too long.
fn no_answer(program: &str) -> String {
    format!("{program} didn't answer within 30 seconds")
}

/// Returns what the daemon found of a Claude Code at `version`, in `status`.
fn claude(status: ClaudeStatus, version: Option<&str>, outdated: bool) -> ClaudeCheck {
    ClaudeCheck {
        status,
        program: Some("/home/me/.local/bin/claude".into()),
        version: version.map(str::to_owned),
        oldest_supported: "2.1.290".to_owned(),
        outdated,
        account: None,
        sign_in: None,
        fixes: Fixes::default(),
        restarting: false,
    }
}

/// Puts `app` in the state whose banners `scene` shows, through `cx`.
fn prepare(scene: Scene, app: &mut AppState, cx: &mut gpui::Context<'_, AppState>) {
    app.select(Some(task_id(1)), cx);
    match scene {
        Scene::Desktop => {
            app.set_tray(
                Tray::Unavailable {
                    reason: no_tray().to_owned(),
                },
                cx,
            );
            app.set_hotkey(
                Hotkey::Unavailable {
                    reason: "another app holds the keys".to_owned(),
                },
                cx,
            );
            app.setup_checked(
                Ok(SetupCheck {
                    claude: claude(ClaudeStatus::Ready, Some("2.1.250"), true),
                    harnesses: Vec::new(),
                }),
                cx,
            );
        }
        Scene::Checks => {
            app.set_tray(Tray::Shown, cx);
            let unknown = ClaudeStatus::Unknown {
                message: no_answer("/home/me/.local/bin/claude"),
            };
            app.setup_checked(
                Ok(SetupCheck {
                    claude: claude(unknown, Some("2.1.296"), false),
                    harnesses: vec![HarnessCheck {
                        harness: Harness::Codex,
                        status: HarnessStatus::Unknown {
                            message: no_answer("/home/me/.local/bin/codex"),
                        },
                        program: Some("/home/me/.local/bin/codex".into()),
                        version: Some("0.166.0".to_owned()),
                        oldest_supported: "0.166.0".to_owned(),
                        outdated: false,
                        sign_in: None,
                        fixes: Fixes::default(),
                        restarting: false,
                    }],
                }),
                cx,
            );
            let late = ClientError::TimedOut {
                after: ANSWER_WITHIN,
            };
            app.setup_checked(Err(late.to_string()), cx);
        }
        Scene::CantReach => {
            app.set_tray(Tray::Shown, cx);
            app.receive(
                ListFeed::Failed(ClientError::TimedOut {
                    after: ANSWER_WITHIN,
                }),
                cx,
            );
        }
    }
}

/// Writes `scene`'s window in `mode`'s theme to `path`.
fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let mut opened = open(mode, |app, cx| prepare(scene, app, cx));
    opened.attach(tasks().remove(0));
    opened.save(path);
}

/// Renders the banner scenes, light and dark.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(in crate::ui::snapshots) fn render_the_guide_banners() {
    render_scenes(
        &[
            (Scene::Desktop, "guide-banners-desktop"),
            (Scene::Checks, "guide-banners-checks"),
            (Scene::CantReach, "guide-banner-cant-reach"),
        ],
        render,
    );
}
