//! The Setup screen in the Main window: both cards with Install on a Mac and
//! with the setup guides on Linux, both with Sign in, an Install running
//! with "Show details" shut and open, an Install that failed, Claude Code
//! signed out after a sign-in failed, Claude Code and Codex waiting for the
//! browser, and either found while the daemon restarts to use it; and the
//! Quick panel's line pointing to it.

use std::path::Path;

use concierge_client::{
    ClaudeCheck, ClaudeStatus, Fixes, HarnessCheck, HarnessStatus, InstallProgress, InstallWay,
    SetupCheck, SignInMethod, SignInProgress,
};
use concierge_core::Harness;
use gpui::{AppContext as _, Entity, px, size};
use gpui_component::{Theme, ThemeMode};

use super::headless_app;
use crate::model::status::Tray;
use crate::ui::main_window::MainWindow;
use crate::ui::quick_panel::{COMPACT_HEIGHT, ERROR_HEIGHT, QuickPanel, WIDTH};

/// What the Harnesses are like.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scene {
    /// Not installed, on a Mac: the vendor's installers, and Homebrew for
    /// Claude Code.
    Missing,
    /// Not installed, on Linux: the setup guides.
    MissingOnLinux,
    /// Both installed and signed out.
    SignedOut,
    /// Installed, signed out, and the last sign-in failed.
    SignInFailed,
    /// Waiting for the user to finish in the browser.
    Waiting,
    /// Claude Code's Install runs.
    Installing,
    /// The same, with "Show details" open.
    InstallingDetails,
    /// Codex's Install failed, with the last lines and the command.
    InstallFailed,
    /// Codex waits for the browser; Claude Code is signed out.
    CodexSigningIn,
    /// Found after the daemon started, which restarts to use it.
    Restarting,
    /// Claude Code isn't installed, and Codex is installed but signed out.
    CodexSignedOut,
    /// Claude Code isn't installed; Codex was found after the daemon
    /// started, which restarts to use it.
    CodexRestarting,
}

/// What a Mac offers to install: the vendor's script, and Homebrew too.
fn mac_ways(homebrew: bool) -> Fixes {
    Fixes {
        install_ways: if homebrew {
            vec![InstallWay::Vendor, InstallWay::Homebrew]
        } else {
            vec![InstallWay::Vendor]
        },
        install: None,
    }
}

/// A Codex check: not installed, or `status` at `0.163.0`.
fn codex(status: HarnessStatus, restarting: bool) -> HarnessCheck {
    let found = status != HarnessStatus::Missing;
    HarnessCheck {
        harness: Harness::Codex,
        status,
        program: found.then(|| "/home/me/.local/bin/codex".into()),
        version: found.then(|| "0.163.0".to_owned()),
        oldest_supported: "0.163.0".to_owned(),
        outdated: false,
        sign_in: None,
        fixes: Fixes::default(),
        restarting,
    }
}

/// What the installer printed so far.
fn install_lines() -> Vec<String> {
    [
        "Downloading claude 2.1.296 (darwin-arm64)",
        "Verifying the download",
        "Installing to /Users/me/.local/share/claude/versions/2.1.296",
    ]
    .map(str::to_owned)
    .to_vec()
}

fn check(scene: Scene) -> SetupCheck {
    let mut codex = match scene {
        Scene::SignedOut | Scene::CodexSignedOut | Scene::CodexSigningIn => {
            codex(HarnessStatus::LoggedOut, false)
        }
        Scene::CodexRestarting => codex(HarnessStatus::Missing, true),
        _ => codex(HarnessStatus::Missing, false),
    };
    if scene != Scene::MissingOnLinux {
        codex.fixes = mac_ways(false);
    }
    match scene {
        Scene::InstallFailed => {
            codex.fixes.install = Some(InstallProgress::Failed {
                way: InstallWay::Vendor,
                message: "The installer failed (exit code 22).".to_owned(),
                lines: vec!["curl: (22) The requested URL returned error: 404".to_owned()],
                command: "curl -fsSL https://chatgpt.com/codex/install.sh | sh".to_owned(),
            });
        }
        Scene::CodexSigningIn => {
            codex.sign_in = Some(SignInProgress::Waiting {
                method: SignInMethod::Browser,
                lines: vec![
                    "Starting local login server on http://localhost:1455.".to_owned(),
                    "If your browser did not open, navigate to this URL to authenticate."
                        .to_owned(),
                ],
            });
        }
        _ => {}
    }
    SetupCheck {
        claude: claude_check(scene),
        harnesses: vec![codex],
    }
}

fn claude_check(scene: Scene) -> ClaudeCheck {
    let found = ClaudeCheck {
        status: ClaudeStatus::LoggedOut,
        program: Some("/home/me/.local/bin/claude".into()),
        version: Some("2.1.296".to_owned()),
        oldest_supported: "2.1.290".to_owned(),
        outdated: false,
        account: None,
        sign_in: None,
        fixes: Fixes::default(),
        restarting: false,
    };
    let missing = ClaudeCheck {
        status: ClaudeStatus::Missing,
        program: None,
        version: None,
        fixes: if scene == Scene::MissingOnLinux {
            Fixes::default()
        } else {
            mac_ways(true)
        },
        ..found.clone()
    };
    match scene {
        Scene::Missing
        | Scene::MissingOnLinux
        | Scene::InstallFailed
        | Scene::CodexSignedOut
        | Scene::CodexRestarting => missing,
        Scene::Installing | Scene::InstallingDetails => ClaudeCheck {
            fixes: Fixes {
                install_ways: vec![InstallWay::Vendor, InstallWay::Homebrew],
                install: Some(InstallProgress::Running {
                    way: InstallWay::Vendor,
                    lines: install_lines(),
                }),
            },
            ..missing
        },
        Scene::SignedOut | Scene::CodexSigningIn => found,
        Scene::SignInFailed => ClaudeCheck {
            sign_in: Some(SignInProgress::Failed {
                method: SignInMethod::Subscription,
                message: "The sign-in ended before it finished: claude auth login exited with \
                          code 1."
                    .to_owned(),
                lines: vec!["Error: the browser didn't answer".to_owned()],
            }),
            ..found
        },
        Scene::Waiting => ClaudeCheck {
            sign_in: Some(SignInProgress::Waiting {
                method: SignInMethod::Subscription,
                lines: Vec::new(),
            }),
            ..found
        },
        Scene::Restarting => ClaudeCheck {
            version: Some("2.1.250".to_owned()),
            outdated: true,
            restarting: true,
            ..missing
        },
    }
}

fn render(scene: Scene, mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.set_tray(Tray::Shown, cx);
            app.setup_checked(Ok(check(scene)), cx);
            if scene == Scene::InstallingDetails {
                app.toggle_details(Harness::ClaudeCode, cx);
            }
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
            app.setup_checked(Ok(check(Scene::Missing)), cx);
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

#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_setup_screen() {
    super::render_scenes(
        &[
            (Scene::Missing, "setup-missing"),
            (Scene::MissingOnLinux, "setup-missing-linux"),
            (Scene::SignedOut, "setup-signed-out"),
            (Scene::Installing, "setup-installing"),
            (Scene::InstallingDetails, "setup-installing-details"),
            (Scene::InstallFailed, "setup-install-failed"),
            (Scene::CodexSigningIn, "setup-codex-signing-in"),
            (Scene::SignInFailed, "setup-sign-in-failed"),
            (Scene::Waiting, "setup-waiting"),
            (Scene::Restarting, "setup-restarting"),
            (Scene::CodexSignedOut, "setup-codex-signed-out"),
            (Scene::CodexRestarting, "setup-codex-restarting"),
        ],
        render,
    );
    let directory = super::directory();
    for (mode, suffix) in [(ThemeMode::Light, "light"), (ThemeMode::Dark, "dark")] {
        render_quick_panel(mode, &directory.join(format!("quick-setup-{suffix}.png")));
    }
}
