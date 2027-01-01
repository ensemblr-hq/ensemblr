//! The Setup screen in the Main window: every card with Install on a Mac and
//! with the setup guides on Linux, every one with Sign in, an Install running
//! with "Show details" shut and open, an Install that failed, Claude Code
//! signed out after a sign-in failed, Claude Code and Codex waiting for the
//! browser, Muse Code getting its code and showing it, Codex and Muse Code too old
//! to run, and Claude Code or Codex found while the daemon restarts to use it,
//! some also in the smallest window and in one as narrow; and the Quick panel's
//! line pointing to it.

use super::open_root;
use std::path::Path;

use concierge_client::{
    ClaudeCheck, ClaudeSignInFailure, ClaudeStatus, Fixes, HarnessCheck, HarnessStatus,
    InstallProgress, InstallWay, SetupCheck, SignInCode, SignInMethod, SignInProgress,
};
use concierge_core::Harness;
use gpui::{AppContext as _, px, size};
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
    /// All installed and signed out.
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
    /// Muse Code asks for its sign-in code; the others are signed out.
    MuseGettingCode,
    /// Muse Code shows the code to enter; the others are signed out.
    MuseSigningIn,
    /// Muse Code is older than Concierge can run; the others are signed out.
    MuseTooOld,
    /// The same, installed by Homebrew, whose cask updates it.
    MuseTooOldFromHomebrew,
    /// The cask updates it.
    MuseUpdating,
    /// Too old on Linux, which updates nothing.
    MuseTooOldOnLinux,
    /// Codex is older than Concierge can run; the others are signed out.
    CodexTooOld,
    /// The same, installed by Homebrew, whose cask updates it.
    CodexTooOldFromHomebrew,
    /// The cask updates it.
    CodexUpdating,
    /// The cask didn't update it.
    CodexUpdateFailed,
    /// Too old on Linux, which updates nothing.
    CodexTooOldOnLinux,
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

/// The check of `harness`: not installed, or `status` at `version`.
fn other(harness: Harness, version: &str, status: HarnessStatus, restarting: bool) -> HarnessCheck {
    let found = status != HarnessStatus::Missing;
    HarnessCheck {
        harness,
        status,
        program: found.then(|| format!("/home/me/.local/bin/{}", harness.program()).into()),
        version: found.then(|| version.to_owned()),
        oldest_supported: version.to_owned(),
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

/// A Codex check: not installed, or `status` at `0.163.0`.
fn codex(status: HarnessStatus, restarting: bool) -> HarnessCheck {
    other(Harness::Codex, "0.163.0", status, restarting)
}

/// What updates a Harness too old to run that Homebrew installed, with the
/// `install` that runs or failed, if any.
fn cask_first(install: Option<InstallProgress>) -> Fixes {
    Fixes {
        install_ways: vec![InstallWay::Homebrew, InstallWay::Vendor],
        install,
    }
}

/// The cask that updates a Harness, running.
fn cask_running() -> InstallProgress {
    InstallProgress::Running {
        way: InstallWay::Homebrew,
        lines: Vec::new(),
    }
}

/// The check of a Codex too old to run in `scene`, or `None` in a scene about
/// something else.
fn old_codex(scene: Scene) -> Option<HarnessCheck> {
    let fixes = match scene {
        Scene::CodexTooOld => mac_ways(true),
        Scene::CodexTooOldFromHomebrew => cask_first(None),
        Scene::CodexUpdating => cask_first(Some(cask_running())),
        Scene::CodexUpdateFailed => cask_first(Some(InstallProgress::Failed {
            way: InstallWay::Homebrew,
            message: "The installer failed (exit code 1).".to_owned(),
            lines: vec!["Error: Download failed on Cask 'codex'".to_owned()],
            command: "brew install --cask codex".to_owned(),
        })),
        Scene::CodexTooOldOnLinux => Fixes::default(),
        _ => return None,
    };
    Some(HarnessCheck {
        version: Some("0.165.0".to_owned()),
        outdated: true,
        fixes,
        ..other(Harness::Codex, "0.166.0", HarnessStatus::Ready, false)
    })
}

/// What the daemon found of Muse Code in `scene`: signed out where every
/// Harness is, with its sign-in under way in its own scenes, else missing.
fn muse_check(scene: Scene) -> HarnessCheck {
    let signing_in = matches!(scene, Scene::MuseGettingCode | Scene::MuseSigningIn);
    let status = if signing_in || scene == Scene::SignedOut || old_codex(scene).is_some() {
        HarnessStatus::LoggedOut
    } else {
        HarnessStatus::Missing
    };
    if matches!(
        scene,
        Scene::MuseTooOld
            | Scene::MuseTooOldFromHomebrew
            | Scene::MuseUpdating
            | Scene::MuseTooOldOnLinux
    ) {
        return HarnessCheck {
            version: Some("1.4.0".to_owned()),
            outdated: true,
            fixes: match scene {
                Scene::MuseTooOldOnLinux => Fixes::default(),
                Scene::MuseTooOld => mac_ways(true),
                _ => cask_first((scene == Scene::MuseUpdating).then(cask_running)),
            },
            ..other(Harness::Muse, "1.5.5", HarnessStatus::Ready, false)
        };
    }
    HarnessCheck {
        sign_in: signing_in.then(|| SignInProgress::Waiting {
            method: SignInMethod::DeviceCode,
            lines: Vec::new(),
            code: (scene != Scene::MuseGettingCode).then(|| SignInCode {
                code: "WXYZ-1234".to_owned(),
                url: "https://auth.meta.com/device".to_owned(),
            }),
        }),
        fixes: if scene == Scene::MissingOnLinux {
            Fixes::default()
        } else {
            mac_ways(true)
        },
        ..other(Harness::Muse, "1.5.5", status, false)
    }
}

/// What the daemon found of every Harness in `scene`.
fn check(scene: Scene) -> SetupCheck {
    let mut codex = match scene {
        Scene::SignedOut
        | Scene::CodexSignedOut
        | Scene::CodexSigningIn
        | Scene::MuseGettingCode
        | Scene::MuseSigningIn
        | Scene::MuseTooOld
        | Scene::MuseTooOldFromHomebrew
        | Scene::MuseUpdating
        | Scene::MuseTooOldOnLinux => codex(HarnessStatus::LoggedOut, false),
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
                code: None,
            });
        }
        _ => {}
    }
    SetupCheck {
        claude: claude_check(scene),
        harnesses: vec![old_codex(scene).unwrap_or(codex), muse_check(scene)],
    }
}

/// What the daemon says while a sign-in to Muse Code waits for the user and
/// Claude Code is ready.
pub(super) fn muse_signing_in() -> SetupCheck {
    SetupCheck {
        claude: ClaudeCheck {
            status: ClaudeStatus::Ready,
            ..claude_check(Scene::MuseSigningIn)
        },
        harnesses: vec![muse_check(Scene::MuseSigningIn)],
    }
}

/// What the daemon found of Claude Code in `scene`. Returns that check.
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
        Scene::SignedOut
        | Scene::CodexSigningIn
        | Scene::MuseGettingCode
        | Scene::MuseSigningIn
        | Scene::MuseTooOld
        | Scene::MuseTooOldFromHomebrew
        | Scene::MuseUpdating
        | Scene::MuseTooOldOnLinux
        | Scene::CodexTooOld
        | Scene::CodexTooOldFromHomebrew
        | Scene::CodexUpdating
        | Scene::CodexUpdateFailed
        | Scene::CodexTooOldOnLinux => found,
        Scene::SignInFailed => ClaudeCheck {
            sign_in: Some(SignInProgress::Failed {
                method: SignInMethod::Subscription,
                message: String::new(),
                why: Some(ClaudeSignInFailure::Ended {
                    code: Some(1),
                    said: "Error: the browser didn't answer".to_owned(),
                }),
                lines: vec!["Error: the browser didn't answer".to_owned()],
            }),
            ..found
        },
        Scene::Waiting => ClaudeCheck {
            sign_in: Some(SignInProgress::Waiting {
                method: SignInMethod::Subscription,
                lines: Vec::new(),
                code: None,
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

/// Writes `scene`'s window, `width` by `height`, in `mode`'s theme to `path`,
/// scrolled to Muse Code's code where the window is too short to show it.
fn render((scene, (width, height)): (Scene, (f32, f32)), mode: ThemeMode, path: &Path) {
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
    let (main, window) = open_root(&mut cx, size(px(width), px(height)), |window, cx| {
        cx.new(|cx| MainWindow::new(app.clone(), window, cx))
    });
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
        main.update(cx, |_, cx| cx.notify());
    });
    if scene == Scene::MuseSigningIn {
        let _measured = cx.capture_screenshot(window).unwrap();
        cx.update(|cx| {
            main.update(cx, |main, cx| {
                main.scroll_setup_to_end();
                cx.notify();
            });
        });
    }
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// Writes the Quick panel with a failure, in `mode`'s theme, to `path`. A
/// headless window draws again only when a view it shows notifies.
fn render_quick_panel(mode: ThemeMode, path: &Path) {
    let (mut cx, app, _runtime) = headless_app();
    cx.update(|cx| {
        app.update(cx, |app, cx| {
            app.setup_checked(Ok(check(Scene::Missing)), cx);
        });
    });
    let (panel, window) = open_root(
        &mut cx,
        size(px(WIDTH), px(COMPACT_HEIGHT + ERROR_HEIGHT)),
        |window, cx| cx.new(|cx| QuickPanel::new(app.clone(), window, cx)),
    );
    cx.update(|cx| {
        Theme::change(mode, None, cx);
        cx.refresh_windows();
        panel.update(cx, |_, cx| cx.notify());
    });
    cx.run_until_parked();
    let image = cx.capture_screenshot(window).unwrap();
    super::save(&image, path);
}

/// Renders the Setup screen's scenes, at each window size listed, to
/// snapshot images. Takes nothing and returns nothing.
#[cfg_attr(test, test)]
#[cfg_attr(
    test,
    ignore = "needs a GPU; run `just ui-snapshots` and look at target/ui-snapshots"
)]
pub(super) fn render_the_setup_screen() {
    let window = |(scene, name)| ((scene, (1280., 820.)), name);
    let smallest = |(scene, name)| ((scene, crate::app::MIN_SIZE), name);
    let narrow = |(scene, name)| ((scene, (crate::app::MIN_SIZE.0, 1000.)), name);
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
            (Scene::MuseGettingCode, "setup-muse-getting-code"),
            (Scene::MuseSigningIn, "setup-muse-signing-in"),
            (Scene::MuseTooOld, "setup-muse-too-old"),
            (Scene::MuseUpdating, "setup-muse-updating"),
            (Scene::MuseTooOldOnLinux, "setup-muse-too-old-linux"),
            (Scene::CodexTooOld, "setup-codex-too-old"),
            (Scene::CodexUpdating, "setup-codex-updating"),
            (Scene::CodexUpdateFailed, "setup-codex-update-failed"),
            (Scene::CodexTooOldOnLinux, "setup-codex-too-old-linux"),
        ]
        .map(window),
        render,
    );
    super::render_scenes(
        &[
            (Scene::Missing, "setup-missing-small"),
            (Scene::MuseSigningIn, "setup-muse-signing-in-small"),
        ]
        .map(smallest),
        render,
    );
    super::render_scenes(
        &[
            (Scene::Missing, "setup-missing-narrow"),
            (Scene::MuseSigningIn, "setup-muse-signing-in-narrow"),
            (Scene::MuseTooOld, "setup-muse-too-old-narrow"),
            (
                Scene::MuseTooOldFromHomebrew,
                "setup-muse-too-old-homebrew-narrow",
            ),
            (Scene::CodexTooOld, "setup-codex-too-old-narrow"),
            (
                Scene::CodexTooOldFromHomebrew,
                "setup-codex-too-old-homebrew-narrow",
            ),
        ]
        .map(narrow),
        render,
    );
    super::render_scenes(&[((), "quick-setup")], |(), mode, path| {
        render_quick_panel(mode, path);
    });
}
