use std::os::unix::process::ExitStatusExt as _;
use std::process::ExitStatus;
use std::time::Duration;

use concierge_core::Harness;
use concierge_protocol::InstallWay;
use ensemblr_harness::{ChildEnd, EndKind};

use super::{HarnessSignIn, InstallState, codex_ended, install_ended};

fn ended(kind: EndKind) -> ChildEnd {
    ChildEnd {
        kind,
        lines: vec!["last line".to_owned()],
    }
}

#[test]
fn a_codex_sign_in_that_hits_the_time_limit_says_so_and_keeps_the_lines() {
    let state = codex_ended(ended(EndKind::TimedOut(Duration::from_mins(15))));

    let HarnessSignIn::Failed { message, lines } = state else {
        panic!("a timed out sign-in fails");
    };
    assert_eq!(
        message,
        "codex login didn't finish within 15 minutes, so it was stopped."
    );
    assert_eq!(lines, ["last line"]);
}

#[test]
fn a_lost_codex_sign_in_is_a_failure_but_a_successful_one_leaves_nothing() {
    assert!(matches!(
        codex_ended(ended(EndKind::Lost("its task is gone".to_owned()))),
        HarnessSignIn::Failed { .. }
    ));
    assert!(matches!(
        codex_ended(ended(EndKind::Exited(ExitStatus::from_raw(0)))),
        HarnessSignIn::None
    ));
}

#[test]
fn an_install_that_hits_the_time_limit_offers_the_command_to_copy() {
    let state = install_ended(
        Harness::Codex,
        InstallWay::Vendor,
        ended(EndKind::TimedOut(Duration::from_mins(15))),
    );

    let Some(InstallState::Failed {
        message, command, ..
    }) = state
    else {
        panic!("a timed out install fails");
    };
    assert_eq!(
        message,
        "The installer didn't finish within 15 minutes, so it was stopped."
    );
    assert_eq!(
        command,
        "curl -fsSL https://chatgpt.com/codex/install.sh | sh"
    );
}

#[test]
fn pi_has_no_install_command() {
    let lost = ended(EndKind::Lost("its task is gone".to_owned()));
    let state = install_ended(Harness::Pi, InstallWay::Homebrew, lost);

    let Some(InstallState::Failed { command, .. }) = state else {
        panic!("a lost install fails");
    };
    assert_eq!(command, "");
}
