//! The Diagnostics section's scenes for Settings: what the daemon would have
//! said for each, and the Setup check behind the fixes it offers.

use std::path::PathBuf;

use concierge_client::{
    AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, Diagnostics, Fixes, GrantAvailability,
    GrantStatus, HarnessCheck, HarnessStatus, InstallWay, LogSink, SetupCheck, SignInCode,
    SignInMethod, SignInProgress, StorageKind, StorageUsage, Support,
};
use concierge_core::{Grant, Harness};

use super::{HOUR, Scene};
use crate::state::now_ms;

/// What Diagnostics says in `scene`: Claude Code isn't installed, and Codex
/// and Muse Code are signed out in the one that offers fixes. Pi works there:
/// with no Harness ready, the Setup screen would show instead. Codex or Muse
/// Code is older than Concierge can run in the scenes of that name.
pub(super) fn diagnostics_for(scene: Scene) -> Diagnostics {
    let mut shown = diagnostics();
    if matches!(scene, Scene::DiagnosticsFixes) {
        shown.claude.status = ClaudeStatus::Missing;
        shown.claude.program = None;
        shown.claude.version = None;
        shown.claude.account = None;
        for check in &mut shown.harnesses {
            if check.harness == Harness::Pi {
                check.status = HarnessStatus::Ready;
                check.program = Some(PathBuf::from("/home/me/.local/bin/pi"));
                check.version = Some("1.3.0".to_owned());
            } else {
                check.status = HarnessStatus::LoggedOut;
            }
        }
    }
    if matches!(scene, Scene::DiagnosticsMuseTooOld) {
        for check in &mut shown.harnesses {
            if check.harness == Harness::Muse {
                check.version = Some("1.4.0".to_owned());
                check.outdated = true;
                check.fixes.install_ways = vec![InstallWay::Vendor, InstallWay::Homebrew];
            }
        }
    }
    if matches!(scene, Scene::DiagnosticsCodexTooOld) {
        for check in &mut shown.harnesses {
            if check.harness == Harness::Codex {
                check.status = HarnessStatus::LoggedOut;
                check.program = Some(PathBuf::from("/opt/homebrew/bin/codex"));
                check.version = Some("0.165.0".to_owned());
                "0.166.0".clone_into(&mut check.oldest_supported);
                check.outdated = true;
                check.fixes.install_ways = vec![InstallWay::Homebrew, InstallWay::Vendor];
            }
        }
    }
    shown
}

/// The Setup check behind the fixes Diagnostics offers: Claude Code can be
/// installed, with Homebrew too, Codex's sign-in waits for the browser and Muse
/// Code's for its code.
pub(super) fn fixes_check() -> SetupCheck {
    let diagnostics = diagnostics_for(Scene::DiagnosticsFixes);
    let mut claude = diagnostics.claude;
    claude.fixes = Fixes {
        install_ways: vec![InstallWay::Vendor, InstallWay::Homebrew],
        install: None,
    };
    let mut harnesses = diagnostics.harnesses;
    let waiting = |method, line: &str, code| {
        Some(SignInProgress::Waiting {
            method,
            lines: vec![line.to_owned()],
            code,
        })
    };
    for check in &mut harnesses {
        check.sign_in = match check.harness {
            Harness::Codex => waiting(
                SignInMethod::Browser,
                "Starting local login server on http://localhost:1455.",
                None,
            ),
            Harness::Muse => waiting(
                SignInMethod::DeviceCode,
                "Waiting for approval.",
                Some(SignInCode {
                    code: "WXYZ-1234".to_owned(),
                    url: "https://auth.meta.com/device".to_owned(),
                }),
            ),
            Harness::ClaudeCode | Harness::Pi => None,
        };
    }
    SetupCheck { claude, harnesses }
}

/// Returns the made-up daemon Diagnostics the Settings scenes show.
fn diagnostics() -> Diagnostics {
    let data = PathBuf::from("/home/me/.local/share/concierge");
    Diagnostics {
        version: env!("CARGO_PKG_VERSION").to_owned(),
        pid: 4242,
        started: now_ms() - 26 * HOUR - 17 * 60 * 1000,
        socket: PathBuf::from("/run/user/1000/concierge/daemon.sock"),
        log: LogSink::Journal {
            identifier: "concierge-daemon".to_owned(),
        },
        claude: ClaudeCheck {
            status: ClaudeStatus::Ready,
            program: Some(PathBuf::from("/home/me/.local/bin/claude")),
            version: Some("2.1.296".to_owned()),
            oldest_supported: "2.1.290".to_owned(),
            outdated: false,
            account: Some(ClaudeAccount {
                method: AuthMethod::ClaudeAi,
                email: None,
                organization: None,
                subscription: Some("max".to_owned()),
            }),
            sign_in: None,
            fixes: Fixes::default(),
            restarting: false,
        },
        harnesses: vec![
            HarnessCheck {
                harness: Harness::Codex,
                status: HarnessStatus::Ready,
                program: Some(PathBuf::from("/home/me/.nix-profile/bin/codex")),
                version: Some("0.163.0".to_owned()),
                oldest_supported: "0.163.0".to_owned(),
                outdated: false,
                sign_in: None,
                fixes: Fixes::default(),
                restarting: false,
            },
            HarnessCheck {
                harness: Harness::Pi,
                status: HarnessStatus::Missing,
                program: None,
                version: None,
                oldest_supported: "1.3.0".to_owned(),
                outdated: false,
                sign_in: None,
                fixes: Fixes::default(),
                restarting: false,
            },
            HarnessCheck {
                harness: Harness::Muse,
                status: HarnessStatus::Ready,
                program: Some(PathBuf::from("/home/me/.local/bin/muse")),
                version: Some("1.5.5".to_owned()),
                oldest_supported: "1.5.5".to_owned(),
                outdated: false,
                sign_in: None,
                fixes: Fixes::default(),
                restarting: false,
            },
        ],
        path: Some(
            "/home/me/.local/bin:/home/me/.nix-profile/bin:/run/current-system/sw/bin:/usr/bin"
                .to_owned(),
        ),
        sandbox: Support::Available {
            detail: Some("bwrap 0.11.0".to_owned()),
        },
        grants: vec![
            GrantStatus {
                grant: Grant::BrowserControl,
                availability: GrantAvailability::Available,
            },
            GrantStatus {
                grant: Grant::ComputerUse,
                availability: GrantAvailability::Unavailable {
                    reason: "This desktop has no RemoteDesktop portal.".to_owned(),
                },
            },
        ],
        storage: vec![
            StorageUsage {
                kind: StorageKind::Database,
                path: data.join("concierge.db"),
                bytes: Some(18_350_080),
            },
            StorageUsage {
                kind: StorageKind::Projects,
                path: data.join("projects"),
                bytes: Some(734_003_200),
            },
            StorageUsage {
                kind: StorageKind::Scratch,
                path: data.join("scratch"),
                bytes: None,
            },
        ],
    }
}
