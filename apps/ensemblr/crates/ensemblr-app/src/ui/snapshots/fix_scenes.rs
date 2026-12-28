//! Phase 20 §D's scenes: the wizard's Harness cards and GitHub rows with
//! Install and Sign in, a run going on, a failure with its last lines,
//! `gh`'s code, and Settings' Diagnostics and Harnesses with the same rows.

use ensemblr_core::HarnessId;
use ensemblr_core::setup::{
    Check, CheckState, Fact, FixKind, FixRun, Program, RunState, SetupReport,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};

use super::fixtures::{crowded, empty};
use super::onboarding::{wizard, wizard_over};
use super::settings::on_settings;
use super::{Chromes, Scene};
use crate::model::fix_row::testing::{
    claude_install, claude_sign_in, codex_install, codex_sign_in, failure, gh_missing,
    gh_signed_out, github, gitlab, glab_missing, glab_signed_out, harness, missing, not_installed,
    run, signed_out, with,
};
use crate::model::onboarding::Start;
use crate::model::onboarding::testing::{none_ready, ready};
use crate::model::settings::Pane;
use crate::state::app::AppState;
use crate::state::prefs::Prefs;
use crate::ui::settings::row::scenes as row_scenes;

/// Every scene of Install and Sign-in.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("wizard-harness-install", harness_install),
        scene("wizard-harness-sign-in", harness_sign_in),
        scene("wizard-harness-install-running", harness_install_running),
        scene("wizard-harness-install-details", harness_install_details),
        scene("wizard-harness-install-failed", harness_install_failed),
        scene("wizard-harness-waiting-for-browser", harness_waiting),
        scene("wizard-github-three-rows", github_three_rows),
        scene("wizard-github-git-installing", github_git_installing),
        scene("wizard-github-code", github_code),
        scene("setup-gitlab-install", gitlab_install),
        scene("setup-gitlab-sign-in-hosts", gitlab_sign_in_hosts),
        scene("setup-gitlab-sign-in-any-host", gitlab_sign_in_any_host),
        scene("setup-gitlab-sign-in-hosts-terminal", gitlab_terminal_hosts),
        scene(
            "setup-gitlab-sign-in-any-host-terminal",
            gitlab_terminal_any_host,
        ),
        scene("settings-diagnostics-fixes", diagnostics_fixes),
        scene("settings-harnesses-sign-in-again", harnesses_sign_in_again),
        scene("settings-harnesses-signing-in", harnesses_signing_in),
    ]
}

const CLAUDE: HarnessId = HarnessId::ClaudeCode;
const CODEX: HarnessId = HarnessId::Codex;

/// The three Harnesses as `claude` and `codex` say; Pi has its page only.
fn harnesses(claude: Check, codex: Check) -> SetupReport {
    with(none_ready(), vec![claude, codex], Vec::new())
}

/// Nothing installed: each card offers its Install.
fn installs() -> SetupReport {
    harnesses(
        harness(CLAUDE, not_installed(), vec![claude_install()]),
        harness(CODEX, not_installed(), vec![codex_install()]),
    )
}

/// The wizard on its Harness step with `report`, `details` open for the
/// runs it names.
fn harness_step(
    report: SetupReport,
    details: &[Program],
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let view = wizard(
        report,
        |onboarding, cx| {
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    );
    open_details(details, cx);
    view
}

/// Opens the output of the runs of `programs`.
fn open_details(programs: &[Program], cx: &mut App) {
    let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) else {
        return;
    };
    for program in programs {
        setup.update(cx, |setup, cx| setup.toggle_details(*program, cx));
    }
}

/// Install on each card, Homebrew a second choice for Claude Code.
fn harness_install(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    harness_step(installs(), &[], chrome, window, cx)
}

/// Installed, signed out: Sign in, and Claude Code's Console account.
fn harness_sign_in(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let report = harnesses(
        harness(CLAUDE, signed_out(), vec![claude_sign_in()]),
        harness(CODEX, signed_out(), vec![codex_sign_in()]),
    );
    harness_step(report, &[], chrome, window, cx)
}

/// Claude Code's Install goes on, with Stop.
fn harness_install_running(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    install_running(&[], chrome, window, cx)
}

/// The same with Show details open.
fn harness_install_details(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    install_running(&[Program::Harness(CLAUDE)], chrome, window, cx)
}

/// Claude Code's Install goes on, `open` being the rows whose details show.
fn install_running(open: &[Program], chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let program = Program::Harness(CLAUDE);
    let report = with(
        installs(),
        Vec::new(),
        vec![run(program, FixKind::Install, RunState::Running)],
    );
    harness_step(report, open, chrome, window, cx)
}

/// The install failed: its last lines, the command, Try again.
fn harness_install_failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let program = Program::Harness(CLAUDE);
    let mut failed = run(
        program,
        FixKind::Install,
        failure(
            "The install didn't finish.",
            &[
                "curl: (6) Could not resolve host: claude.ai",
                "The installer stopped before it unpacked anything.",
            ],
        ),
    );
    failed.details = Vec::new();
    let report = with(installs(), Vec::new(), vec![failed]);
    harness_step(report, &[], chrome, window, cx)
}

/// Signed out, the browser open: what to do there, and Stop.
fn harness_waiting(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let report = with(
        harnesses(
            harness(CLAUDE, signed_out(), vec![claude_sign_in()]),
            harness(CODEX, signed_out(), vec![codex_sign_in()]),
        ),
        Vec::new(),
        vec![run(
            Program::Harness(CLAUDE),
            FixKind::SignIn,
            RunState::WaitingForBrowser,
        )],
    );
    harness_step(report, &[], chrome, window, cx)
}

/// [`gitlab_sign_in_hosts`] with a Workspace selected: Run in a terminal on
/// each.
fn gitlab_terminal_hosts(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    github_step_over(crowded(), glab_signed_out_on(&HOSTS), chrome, window, cx)
}

/// [`gitlab_sign_in_any_host`] with a Workspace selected: one Run in a
/// terminal.
fn gitlab_terminal_any_host(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    github_step_over(crowded(), glab_signed_out_on(&[]), chrome, window, cx)
}

/// The wizard on its forge step with `report`, with no Workspace yet.
fn github_step(report: SetupReport, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    github_step_over(empty(), report, chrome, window, cx)
}

/// The wizard on its forge step with `report`, over `state`.
fn github_step_over(
    state: AppState,
    report: SetupReport,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    // A Harness is ready, so the wizard's second step is the forge step.
    let runs = report.runs.clone();
    let report = with(
        report,
        vec![ready(CLAUDE, "2.4.1", "/Users/you/.local/bin/claude")],
        runs,
    );
    wizard_over(
        state,
        report,
        |onboarding, cx| {
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}

/// git and `gh` missing, GitHub signed out: three rows, three buttons.
fn github_three_rows(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    nothing_on_github(true, Vec::new(), chrome, window, cx)
}

/// The Command Line Tools installer's window is open: git waits for it.
fn github_git_installing(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let runs = vec![run(Program::Git, FixKind::Install, RunState::Running)];
    nothing_on_github(false, runs, chrome, window, cx)
}

/// `glab` missing and no forge ready: Install through Homebrew and the link.
fn gitlab_install(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = gitlab(
        CheckState::Passed,
        glab_missing(),
        glab_signed_out(&[]),
        (true, &[]),
    );
    github_step(with(none_ready(), rows, Vec::new()), chrome, window, cx)
}

/// Two GitLab hosts `glab` may sign in to.
const HOSTS: [&str; 2] = ["gitlab.com", "git.acme.dev:8443"];

/// `glab` installed and signed out, `hosts` being those the Projects name.
fn glab_signed_out_on(hosts: &[&str]) -> SetupReport {
    let rows = gitlab(
        CheckState::Passed,
        CheckState::Passed,
        glab_signed_out(hosts),
        (false, hosts),
    );
    with(none_ready(), rows, Vec::new())
}

/// GitLab chosen, `glab` installed and signed in to neither of two hosts, with
/// no Workspace yet: a command to copy for each.
fn gitlab_sign_in_hosts(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    github_step(glab_signed_out_on(&HOSTS), chrome, window, cx)
}

/// GitLab chosen, `glab` installed and signed out, and no Project names a
/// host, with no Workspace yet: one command to copy.
fn gitlab_sign_in_any_host(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    github_step(glab_signed_out_on(&[]), chrome, window, cx)
}

/// The GitHub step with git and `gh` missing and GitHub signed out.
fn nothing_on_github(
    brew: bool,
    runs: Vec<FixRun>,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let rows = github(missing(), gh_missing(), gh_signed_out(), brew);
    github_step(with(none_ready(), rows, runs), chrome, window, cx)
}

/// `gh` signed out and waiting on its code: Copy code, Open page, Stop.
fn github_code(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = github(
        CheckState::Passed,
        CheckState::Passed,
        gh_signed_out(),
        false,
    );
    let runs = vec![run(
        Program::Gh,
        FixKind::SignIn,
        RunState::Code {
            code: "ABCD-1234".to_owned(),
            url: "https://github.com/login/device".to_owned(),
        },
    )];
    github_step(with(none_ready(), rows, runs), chrome, window, cx)
}

/// Settings on `pane`, its checks `report`.
pub(super) fn settings_with(
    pane: Pane,
    report: SetupReport,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let view = on_settings(
        pane,
        super::settings::snapshot(&super::settings::usual()),
        |_, _| {},
        chrome,
        window,
        cx,
    );
    if let Some(onboarding) = Prefs::get(cx).map(|prefs| prefs.onboarding.clone()) {
        onboarding.update(cx, |onboarding, cx| onboarding.set_report(report, cx));
    }
    view
}

/// Diagnostics with Claude Code ready, git installing and `gh` to install,
/// the same rows as the wizard's, drawn with `chrome` in `window` and built
/// with `cx`. Returns the view.
fn diagnostics_fixes(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = github(missing(), gh_missing(), gh_signed_out(), true);
    let runs = vec![run(Program::Git, FixKind::Install, RunState::Running)];
    let checks = rows
        .into_iter()
        .chain([ready(CLAUDE, "2.4.1", "/Users/you/.local/bin/claude")])
        .collect();
    let merged = with(none_ready(), checks, Vec::new());
    let report = SetupReport {
        runs,
        ..ensemblr_core::setup::report(merged.checks, &[])
    };
    settings_with(Pane::Diagnostics, report, chrome, window, cx)
}

/// Claude Code's tab, signed in as someone: the account and Sign in again.
fn harnesses_sign_in_again(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let signed_in = Check {
        facts: vec![
            Fact::Version("2.4.1".to_owned()),
            Fact::Account("you@example.com".to_owned()),
        ],
        ..ready(CLAUDE, "2.4.1", "/Users/you/.local/bin/claude")
    };
    let report = with(none_ready(), vec![signed_in], Vec::new());
    settings_with(Pane::Harnesses, report, chrome, window, cx)
}

/// Codex's tab, its sign-in waiting on the browser.
fn harnesses_signing_in(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    cx.set_global(row_scenes::StartTab(CODEX));
    let report = with(
        none_ready(),
        vec![harness(CODEX, signed_out(), vec![codex_sign_in()])],
        vec![run(
            Program::Harness(CODEX),
            FixKind::SignIn,
            RunState::WaitingForBrowser,
        )],
    );
    settings_with(Pane::Harnesses, report, chrome, window, cx)
}
