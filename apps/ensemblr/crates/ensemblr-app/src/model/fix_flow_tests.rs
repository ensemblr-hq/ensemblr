//! The wizard's Harness cards and GitHub rows from nothing installed to
//! ready, as the daemon's reports would walk them (phase 20 §D): what each
//! row offers and shows at every report, and when the step's gate opens.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{Check, CheckState, FixKind, FixRun, Program, RunState, SetupReport};

use crate::model::fix_row::testing::{
    claude_install, claude_sign_in, failure, gh_missing, gh_signed_out, github, harness, missing,
    not_installed, run, signed_out,
};
use crate::model::fix_row::{Plan, plan};
use crate::model::onboarding::{self, Step};

const CLAUDE: Program = Program::Harness(HarnessId::ClaudeCode);

fn claude(state: CheckState, fixes: Vec<ensemblr_core::setup::Fix>) -> Check {
    harness(HarnessId::ClaudeCode, state, fixes)
}

fn report(checks: Vec<Check>, runs: Vec<FixRun>) -> SetupReport {
    SetupReport {
        ready: false,
        forge_ready: false,
        checks,
        runs,
    }
}

fn offer_labels(check: &Check, runs: &[FixRun]) -> Vec<String> {
    match plan(check, runs, true) {
        Plan::Offer { choices, .. } => choices.into_iter().map(|choice| choice.label).collect(),
        other => panic!("expected buttons, got {other:?}"),
    }
}

#[test]
fn a_harness_card_goes_from_install_to_sign_in_to_ready() {
    let missing_claude = claude(not_installed(), vec![claude_install()]);
    assert_eq!(
        offer_labels(&missing_claude, &[]),
        ["Install", "Use Homebrew"]
    );
    assert!(!onboarding::gate(
        Step::Harness,
        &report(vec![missing_claude.clone()], Vec::new())
    ));

    // Install goes on.
    let installing = vec![run(CLAUDE, FixKind::Install, RunState::Running)];
    let Plan::Run { run: shown, .. } = plan(&missing_claude, &installing, true) else {
        panic!("a run in progress shows");
    };
    assert_eq!(shown.state, RunState::Running);
    assert!(!onboarding::gate(
        Step::Harness,
        &report(vec![missing_claude], installing)
    ));

    // It ended well: the program is there, the account isn't.
    let signed_out = claude(signed_out(), vec![claude_sign_in()]);
    assert_eq!(
        offer_labels(&signed_out, &[]),
        ["Sign in", "Use a Console account"],
        "Claude Code offers its Console account as a second choice"
    );

    // The browser opens.
    let waiting = vec![run(CLAUDE, FixKind::SignIn, RunState::WaitingForBrowser)];
    assert!(matches!(
        plan(&signed_out, &waiting, true),
        Plan::Run { .. }
    ));

    // Signed in: nothing left to offer, and the gate opens.
    let ready = claude(CheckState::Passed, Vec::new());
    assert_eq!(plan(&ready, &[], true), Plan::Taken);
    assert!(onboarding::gate(
        Step::Harness,
        &report(vec![ready], Vec::new())
    ));
}

#[test]
fn a_failed_install_shows_its_last_lines_and_the_command_to_copy() {
    let missing_claude = claude(not_installed(), vec![claude_install()]);
    let failed = FixRun {
        state: failure(
            "The install didn't finish.",
            &["curl: (6) Could not resolve host"],
        ),
        ..run(CLAUDE, FixKind::Install, RunState::Running)
    };

    let Plan::Run {
        run: shown, copy, ..
    } = plan(&missing_claude, std::slice::from_ref(&failed), true)
    else {
        panic!("a failure shows on its row");
    };

    assert!(!shown.is_active());
    assert_eq!(
        copy.as_deref(),
        Some("curl -fsSL https://claude.ai/install.sh | bash")
    );
    assert_eq!(shown.details.len(), 2, "Show details keeps the output");
}

#[test]
fn the_github_rows_go_from_install_to_sign_in_to_ready_and_the_gate_needs_all_three() {
    let gate = |checks: Vec<Check>| onboarding::gate(Step::Forge, &report(checks, Vec::new()));
    let start = github(missing(), gh_missing(), gh_signed_out(), true);
    assert!(!gate(start.clone()));
    for row in &start {
        assert!(
            matches!(plan(row, &[], true), Plan::Offer { .. }),
            "{:?}",
            row.id
        );
    }

    // git installs (the macOS installer's window), then gh, then the sign-in.
    let passed = || CheckState::Passed;
    assert!(!gate(github(passed(), gh_missing(), gh_signed_out(), true)));
    let gh_done = github(passed(), passed(), gh_signed_out(), true);
    assert!(!gate(gh_done.clone()), "signed out still blocks");
    // Only the sign-in row offers anything now.
    assert!(matches!(
        plan(&gh_done[2], &[], true),
        Plan::Offer {
            kind: FixKind::SignIn,
            ..
        }
    ));
    assert_eq!(plan(&gh_done[0], &[], true), Plan::Taken);

    assert!(gate(github(passed(), passed(), passed(), true)));
    // gh signed in with git still missing doesn't open it.
    assert!(!gate(github(missing(), passed(), passed(), true)));
}

#[test]
fn ghs_code_shows_on_the_signed_in_row_while_it_waits_and_is_gone_once_it_is_signed_in() {
    let signed_out_rows = github(
        CheckState::Passed,
        CheckState::Passed,
        gh_signed_out(),
        false,
    );
    let state = RunState::Code {
        code: "ABCD-1234".to_owned(),
        url: "https://github.com/login/device".to_owned(),
    };
    let waiting = run(Program::Gh, FixKind::SignIn, state.clone());

    let Plan::Run { run: shown, .. } =
        plan(&signed_out_rows[2], std::slice::from_ref(&waiting), true)
    else {
        panic!("the code shows while gh waits");
    };
    assert_eq!(shown.state, state);
    // The same run doesn't draw on the install row.
    assert_eq!(
        plan(&signed_out_rows[1], std::slice::from_ref(&waiting), true),
        Plan::Taken
    );

    // Signed in: the daemon drops the run and the check passes.
    let done = github(
        CheckState::Passed,
        CheckState::Passed,
        CheckState::Passed,
        false,
    );
    assert_eq!(plan(&done[2], &[], true), Plan::Taken);
}

#[test]
fn another_environments_rows_show_only_the_fixes_the_user_takes() {
    let rows = github(missing(), gh_missing(), gh_signed_out(), true);
    let installing = run(Program::Git, FixKind::Install, RunState::Running);
    for row in &rows {
        assert_eq!(
            plan(row, std::slice::from_ref(&installing), false),
            Plan::Taken,
            "{:?}",
            row.id
        );
    }
    let missing_claude = claude(not_installed(), vec![claude_install()]);
    assert_eq!(plan(&missing_claude, &[], false), Plan::Taken);
}
