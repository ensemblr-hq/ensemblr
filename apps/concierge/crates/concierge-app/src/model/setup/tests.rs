use concierge_client::{
    AuthMethod, ClaudeAccount, ClaudeCheck, ClaudeStatus, Fixes, HarnessCheck, HarnessStatus,
    InstallProgress, InstallWay, SignInCode, SignInMethod, SignInProgress,
};
use concierge_core::Harness;

use super::{Card, Mark, Setup, fix_of, setup};
use crate::model::fix::Fix;
use crate::model::status::Connection;

/// Returns Claude Code's check in `status`: found on disk unless it is
/// missing.
pub(crate) fn check(status: ClaudeStatus) -> ClaudeCheck {
    let found = status != ClaudeStatus::Missing;
    ClaudeCheck {
        status,
        program: found.then(|| "/home/ada/.local/bin/claude".into()),
        version: found.then(|| "2.1.296".to_owned()),
        oldest_supported: "2.1.290".to_owned(),
        outdated: false,
        account: None,
        sign_in: None,
        fixes: Fixes::default(),
        restarting: false,
    }
}

fn other(harness: Harness, status: HarnessStatus) -> HarnessCheck {
    let found = status != HarnessStatus::Missing;
    HarnessCheck {
        harness,
        status,
        program: found.then(|| format!("/home/ada/.local/bin/{harness}").into()),
        version: found.then(|| "0.169.0".to_owned()),
        oldest_supported: "0.163.0".to_owned(),
        outdated: false,
        sign_in: None,
        fixes: Fixes::default(),
        restarting: false,
    }
}

fn shown(claude: &ClaudeCheck, harnesses: &[HarnessCheck]) -> Option<Setup> {
    setup(&Connection::Ready, Some(claude), harnesses)
}

/// Returns a check of Codex, Pi and Muse Code, each missing.
fn nothing_installed() -> Vec<HarnessCheck> {
    vec![
        other(Harness::Codex, HarnessStatus::Missing),
        other(Harness::Pi, HarnessStatus::Missing),
        other(Harness::Muse, HarnessStatus::Missing),
    ]
}

#[test]
fn nothing_shows_before_the_first_check_or_once_claude_is_ready() {
    assert_eq!(setup(&Connection::Ready, None, &[]), None);
    let mut ready = check(ClaudeStatus::Ready);
    ready.account = Some(ClaudeAccount {
        method: AuthMethod::ClaudeAi,
        email: Some("ada@example.com".to_owned()),
        organization: None,
        subscription: Some("max".to_owned()),
    });
    assert_eq!(shown(&ready, &[]), None);
}

#[test]
fn an_unknown_status_or_an_old_version_leaves_the_main_window_alone() {
    let unknown = check(ClaudeStatus::Unknown {
        message: "claude auth status timed out".to_owned(),
    });
    let mut outdated = check(ClaudeStatus::Ready);
    outdated.outdated = true;

    assert_eq!(shown(&unknown, &[]), None);
    assert_eq!(shown(&outdated, &[]), None);
}

#[test]
fn an_unreachable_daemon_hides_the_screen_but_a_restart_keeps_it() {
    let missing = check(ClaudeStatus::Missing);

    assert_eq!(
        setup(
            &Connection::Unreachable {
                message: "Nothing answers".to_owned()
            },
            Some(&missing),
            &nothing_installed()
        ),
        None
    );
    assert!(
        setup(
            &Connection::Reconnecting,
            Some(&missing),
            &nothing_installed()
        )
        .is_some()
    );
}

#[test]
fn no_harness_at_all_shows_every_card_with_an_install_each() {
    let screen = shown(&check(ClaudeStatus::Missing), &nothing_installed()).unwrap();

    assert_eq!(
        screen.cards.each_ref().map(|card| card.harness),
        [Harness::ClaudeCode, Harness::Codex, Harness::Muse]
    );
    for card in &screen.cards {
        assert_eq!(card.mark, Mark::Problem);
        assert_eq!(card.status, "Not installed");
        assert!(matches!(card.fix, Some(Fix::Install { .. })));
    }
}

#[test]
fn a_mac_offers_the_installs_the_daemon_listed_and_linux_offers_none() {
    let mut claude = check(ClaudeStatus::Missing);
    claude.fixes.install_ways = vec![InstallWay::Vendor, InstallWay::Homebrew];

    let screen = shown(&claude, &nothing_installed()).unwrap();

    let [on_mac, on_linux, _] = screen.cards;
    assert!(matches!(
        on_mac.fix,
        Some(Fix::Install { ways, .. }) if ways == [InstallWay::Vendor, InstallWay::Homebrew]
    ));
    assert!(matches!(
        on_linux.fix,
        Some(Fix::Install { ways, .. }) if ways.is_empty()
    ));
}

#[test]
fn a_running_install_waits_and_a_failed_one_says_why() {
    let mut claude = check(ClaudeStatus::Missing);
    claude.fixes.install = Some(InstallProgress::Running {
        way: InstallWay::Vendor,
        lines: vec!["Downloading".to_owned()],
    });
    let mut codex = other(Harness::Codex, HarnessStatus::Missing);
    codex.fixes.install = Some(InstallProgress::Failed {
        way: InstallWay::Vendor,
        message: "The installer failed (exit code 22).".to_owned(),
        lines: vec!["curl: (22) 404".to_owned()],
        command: "curl -fsSL https://chatgpt.com/codex/install.sh | sh".to_owned(),
    });

    let screen = shown(&claude, &[codex]).unwrap();

    let [claude, codex, _] = screen.cards;
    assert_eq!(claude.mark, Mark::Waiting);
    assert!(matches!(claude.fix, Some(Fix::Installing { .. })));
    assert!(matches!(
        codex.fix,
        Some(Fix::Install {
            failure: Some(_),
            ..
        })
    ));
}

#[test]
fn a_signed_out_claude_offers_the_console_and_codex_does_not() {
    let screen = shown(
        &check(ClaudeStatus::LoggedOut),
        &[other(Harness::Codex, HarnessStatus::LoggedOut)],
    )
    .unwrap();

    let [claude, codex, _] = screen.cards;
    assert_eq!(claude.status, "Not signed in");
    assert_eq!(claude.detail.as_deref(), Some("Version 2.1.296"));
    assert!(matches!(
        claude.fix,
        Some(Fix::SignIn { console: true, .. })
    ));
    assert!(matches!(
        codex.fix,
        Some(Fix::SignIn { console: false, .. })
    ));
}

#[test]
fn a_sign_in_in_the_browser_waits_for_it() {
    let mut codex = other(Harness::Codex, HarnessStatus::LoggedOut);
    codex.sign_in = Some(SignInProgress::Waiting {
        method: SignInMethod::Browser,
        lines: vec!["Starting local login server on http://localhost:1455".to_owned()],
        code: None,
    });

    let screen = shown(&check(ClaudeStatus::LoggedOut), &[codex]).unwrap();

    let [_, codex, _] = screen.cards;
    assert_eq!(codex.mark, Mark::Waiting);
    assert!(matches!(
        codex.fix,
        Some(Fix::SigningIn {
            method: SignInMethod::Browser,
            ..
        })
    ));
}

#[test]
fn a_muse_sign_in_shows_the_code_to_enter() {
    let mut muse = other(Harness::Muse, HarnessStatus::LoggedOut);
    muse.sign_in = Some(SignInProgress::Waiting {
        method: SignInMethod::DeviceCode,
        lines: Vec::new(),
        code: Some(SignInCode {
            code: "WXYZ-1234".to_owned(),
            url: "https://auth.meta.com/device".to_owned(),
        }),
    });
    let harnesses = [muse];

    let screen = shown(&check(ClaudeStatus::Missing), &harnesses).unwrap();

    let [_, codex, muse] = screen.cards;
    assert_eq!(codex.status, "Not installed");
    assert_eq!(muse.mark, Mark::Waiting);
    assert!(matches!(
        &muse.fix,
        Some(Fix::SigningIn { code: Some(code), .. }) if code.code == "WXYZ-1234"
    ));
    assert_eq!(
        fix_of(Harness::Muse, None, &harnesses),
        muse.fix,
        "Diagnostics offers what the card does"
    );
}

/// The Harnesses Concierge doesn't start once they are too old, each with an
/// old version and the oldest one it runs.
pub(crate) const GATED: [(Harness, &str, &str); 2] = [
    (Harness::Codex, "0.165.0", "0.166.0"),
    (Harness::Muse, "1.4.0", "1.5.5"),
];

/// Returns a check of the [`GATED`] Harness `harness` in `status`, older than
/// Concierge can run, on a Mac that installs it with its vendor's installer
/// or Homebrew.
pub(crate) fn too_old_to_run(
    (harness, version, oldest): (Harness, &str, &str),
    status: HarnessStatus,
) -> HarnessCheck {
    HarnessCheck {
        version: Some(version.to_owned()),
        oldest_supported: oldest.to_owned(),
        outdated: true,
        fixes: Fixes {
            install_ways: vec![InstallWay::Vendor, InstallWay::Homebrew],
            install: None,
        },
        ..other(harness, status)
    }
}

/// Returns the card the Setup screen shows for `found`'s Harness, with no
/// other Harness installed.
fn card_of(found: &HarnessCheck) -> Card {
    let screen = shown(&check(ClaudeStatus::Missing), std::slice::from_ref(found)).unwrap();
    screen
        .cards
        .into_iter()
        .find(|card| card.harness == found.harness)
        .unwrap()
}

#[test]
fn a_harness_too_old_to_run_offers_the_update_whatever_its_sign_in_says() {
    for gated in GATED {
        let (harness, version, oldest) = gated;
        for status in [
            HarnessStatus::Ready,
            HarnessStatus::LoggedOut,
            HarnessStatus::Unknown {
                message: "it didn't answer".to_owned(),
            },
        ] {
            let old = too_old_to_run(gated, status);

            let card = card_of(&old);

            assert_eq!(card.mark, Mark::Problem);
            assert_eq!(card.status, "Too old");
            assert_eq!(
                card.detail,
                Some(format!(
                    "Version {version}. Concierge needs {oldest} or later."
                ))
            );
            assert_eq!(
                card.fix,
                Some(Fix::Install {
                    harness,
                    ways: vec![InstallWay::Vendor, InstallWay::Homebrew],
                    update: true,
                    failure: None,
                })
            );
            assert_eq!(
                fix_of(harness, None, &[old]),
                card.fix,
                "Diagnostics offers what the card does"
            );
        }
    }
}

#[test]
fn a_harness_that_updates_waits_for_its_installer() {
    for gated in GATED {
        let mut old = too_old_to_run(gated, HarnessStatus::Ready);
        old.fixes.install = Some(InstallProgress::Running {
            way: InstallWay::Vendor,
            lines: Vec::new(),
        });

        let card = card_of(&old);

        assert_eq!(card.mark, Mark::Waiting);
        assert!(matches!(
            card.fix,
            Some(Fix::Installing { update: true, .. })
        ));
    }
}

#[test]
fn an_update_that_failed_says_why_and_offers_the_command() {
    let mut codex = too_old_to_run(GATED[0], HarnessStatus::Ready);
    codex.fixes.install = Some(InstallProgress::Failed {
        way: InstallWay::Homebrew,
        message: "The installer failed (exit code 1).".to_owned(),
        lines: vec!["Error: no network".to_owned()],
        command: "brew install --cask codex".to_owned(),
    });

    let card = card_of(&codex);

    assert_eq!(card.mark, Mark::Problem);
    assert!(matches!(
        card.fix,
        Some(Fix::Install { update: true, failure: Some(failure), .. })
            if failure.message == "The installer failed (exit code 1)."
                && failure.command == "brew install --cask codex"
    ));
}

#[test]
fn a_harness_too_old_to_run_on_linux_offers_the_guide() {
    for gated in GATED {
        let on_linux = HarnessCheck {
            fixes: Fixes::default(),
            ..too_old_to_run(gated, HarnessStatus::Ready)
        };

        assert!(matches!(
            card_of(&on_linux).fix,
            Some(Fix::Install { update: true, ways, .. }) if ways.is_empty()
        ));
    }
}

#[test]
fn a_harness_too_old_to_run_doesnt_block_beside_one_that_can() {
    for gated in GATED {
        let old = too_old_to_run(gated, HarnessStatus::Ready);
        let pi = other(Harness::Pi, HarnessStatus::Ready);

        assert_eq!(
            shown(&check(ClaudeStatus::Ready), std::slice::from_ref(&old)),
            None
        );
        assert_eq!(shown(&check(ClaudeStatus::Missing), &[old, pi]), None);
    }
}

#[test]
fn a_codex_whose_version_cant_be_read_still_opens_the_main_window() {
    let unread = HarnessCheck {
        version: None,
        ..other(Harness::Codex, HarnessStatus::Ready)
    };

    assert_eq!(shown(&check(ClaudeStatus::Missing), &[unread]), None);
}

#[test]
fn an_old_pi_still_opens_the_main_window() {
    let old = HarnessCheck {
        outdated: true,
        ..other(Harness::Pi, HarnessStatus::Ready)
    };

    assert_eq!(shown(&check(ClaudeStatus::Missing), &[old]), None);
}

#[test]
fn a_ready_muse_alone_opens_the_main_window() {
    let ready = other(Harness::Muse, HarnessStatus::Ready);

    assert_eq!(shown(&check(ClaudeStatus::Missing), &[ready]), None);
}

#[test]
fn a_claude_found_after_the_start_waits_for_the_restart() {
    let mut found = check(ClaudeStatus::Missing);
    found.restarting = true;

    let screen = shown(&found, &nothing_installed()).unwrap();

    assert_eq!(screen.restarting, Some(Harness::ClaudeCode));
    let [claude, ..] = screen.cards;
    assert_eq!(claude.mark, Mark::Waiting);
    assert_eq!(claude.fix, None);
}

#[test]
fn a_codex_found_after_the_start_waits_for_the_restart_and_is_named() {
    let mut codex = other(Harness::Codex, HarnessStatus::Missing);
    codex.restarting = true;

    let screen = shown(&check(ClaudeStatus::Missing), &[codex]).unwrap();

    assert_eq!(screen.restarting, Some(Harness::Codex));
}

#[test]
fn a_ready_codex_opens_the_main_window_without_claude() {
    let ready = other(Harness::Codex, HarnessStatus::Ready);

    assert_eq!(shown(&check(ClaudeStatus::Missing), &[ready]), None);
}

#[test]
fn a_ready_pi_alone_opens_the_main_window() {
    let harnesses = vec![
        other(Harness::Codex, HarnessStatus::Missing),
        other(Harness::Pi, HarnessStatus::Ready),
    ];

    assert_eq!(shown(&check(ClaudeStatus::Missing), &harnesses), None);
}

#[test]
fn a_harness_that_wont_say_keeps_the_main_window_open() {
    let harnesses = vec![
        other(
            Harness::Codex,
            HarnessStatus::Unknown {
                message: "codex login status timed out".to_owned(),
            },
        ),
        other(Harness::Pi, HarnessStatus::Missing),
    ];

    assert_eq!(shown(&check(ClaudeStatus::Missing), &harnesses), None);
}

#[test]
fn a_signed_out_claude_beside_a_ready_codex_doesnt_block() {
    let harnesses = vec![other(Harness::Codex, HarnessStatus::Ready)];

    assert_eq!(shown(&check(ClaudeStatus::LoggedOut), &harnesses), None);
}
