//! The Setup screen in the Main window: Claude Code missing, signed out
//! after a sign-in failed, waiting for the browser, and found while the
//! daemon restarts to use it; and the Quick panel's line pointing to it.

use std::fs;
use std::path::Path;

use concierge_client::{ClaudeCheck, ClaudeStatus, SignInMethod, SignInProgress};
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::headless_app;
use crate::model::status::Tray;
use crate::ui::main_window::MainWindow;
use crate::ui::quick_panel::{COMPACT_HEIGHT, ERROR_HEIGHT, QuickPanel, WIDTH};

/// What `claude` is like.
#[derive(Clone, Copy)]
enum Scene {
    /// Not installed.
    Missing,
    /// Installed, signed out, and the last sign-in failed.
    SignInFailed,
    /// Waiting for the user to finish in the browser.
    Waiting,
    /// Found after the daemon started, which restarts to use it.
    Restarting,
}

fn check(scene: Scene) -> ClaudeCheck {
    let found = ClaudeCheck {
        status: ClaudeStatus::LoggedOut,
        program: Some("/home/me/.local/bin/claude".into()),
        version: Some("2.1.296".to_owned()),
        oldest_supported: "2.1.290".to_owned(),
        outdated: false,
        account: None,
        sign_in: None,
        restarting: false,
    };
    match scene {
        Scene::Missing => ClaudeCheck {
            status: ClaudeStatus::Missing,
            program: None,
            version: None,
            ..found
        },
        Scene::SignInFailed => ClaudeCheck {
            sign_in: Some(SignInProgress::Failed {
                method: SignInMethod::Subscription,
                message: "The sign-in ended before it finished: claude auth login exited with \
                          code 1."
                    .to_owned(),
            }),
            ..found
        },
        Scene::Waiting => ClaudeCheck {
            sign_in: Some(SignInProgress::Waiting {
                method: SignInMethod::Subscription,
            }),
            ..found
        },
        Scene::Restarting => ClaudeCheck {
            status: ClaudeStatus::Missing,
            version: Some("2.1.250".to_owned()),
            outdated: true,
            restarting: true,
            ..found
        },
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.set_tray(Tray::Shown, cx);
            app.claude_checked(Ok(check(scene)), cx);
        });
    });
    let mut main = None;
    let window = cx
        .open_window(size(px(1280.), px(820.)), |window, cx| {
            let view = cx.new(|cx| MainWindow::new(app.clone(), window, cx));
            main = Some(view.clone());
            cx.new(|cx| gpui::base::Root::new(view, window, cx))
        })
        .unwrap();
    let main: Entity<MainWindow> = main.unwrap();
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
        main.update(cx, |_, cx| cx.notify());
    });
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

fn render_quick_panel(mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.claude_checked(Ok(check(Scene::Missing)), cx);
        });
    });
    let mut panel = None;
    let window = cx
        .open_window(
            size(px(WIDTH), px(COMPACT_HEIGHT + ERROR_HEIGHT)),
            |window, cx| {
                let view = cx.new(|cx| QuickPanel::new(app.clone(), window, cx));
                panel = Some(view.clone());
                cx.new(|cx| gpui::base::Root::new(view, window, cx))
            },
        )
        .unwrap();
    let panel: Entity<QuickPanel> = panel.unwrap();
    // A headless window draws again only when a view it shows notifies.
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
        panel.update(cx, |_, cx| cx.notify());
    });
    cx.run_until_parked();
    let image = cx.capture_screenshot(window.into()).unwrap();
    image.save(path).unwrap();
}

#[test]
#[ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"]
fn render_the_setup_screen() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../target/ui-snapshots");
    fs::create_dir_all(&directory).unwrap();
    for (scene, name) in [
        (Scene::Missing, "setup-missing"),
        (Scene::SignInFailed, "setup-sign-in-failed"),
        (Scene::Waiting, "setup-waiting"),
        (Scene::Restarting, "setup-restarting"),
    ] {
        for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
            render(scene, mode, &directory.join(format!("{name}-{suffix}.png")));
        }
    }
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        render_quick_panel(mode, &directory.join(format!("quick-setup-{suffix}.png")));
    }
}
