//! GitHub and GitLab as equals: Settings' Git and Diagnostics with each
//! forge's state, version, executable, git protocol and signed-in hosts, and
//! the wizard's forge step with both ready.

use ensemblr_core::setup::{
    Check, CheckId, CheckState, Fact, HostAccount, SetupReport, TokenSource,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, Window};
use gpui_component::WindowExt as _;
use gpui_component::notification::Notification;

use super::fix_scenes::settings_with;
use super::fixtures::{crowded, empty};
use super::onboarding::wizard_over;
use super::{Chromes, Scene};
use crate::model::fix_row::testing::{
    gh_missing, gh_signed_out, github, gitlab, glab_missing, glab_signed_out, with,
};
use crate::model::onboarding::Start;
use crate::model::onboarding::testing::all_but_linear;
use crate::model::settings::Pane;
use crate::state::app::AppState;
use crate::strings::setup as words;

/// Every scene of the forges.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("settings-git-forges-both", git_both),
        scene("settings-git-forges-github-only", git_github_only),
        scene("settings-git-forges-gitlab-token", git_gitlab_token),
        scene("settings-git-forges-none", git_none),
        scene(
            "settings-git-forges-gitlab-signed-out",
            git_gitlab_signed_out,
        ),
        scene("diagnostics-gitlab-terminal-started", diagnostics_terminal),
        scene("setup-gitlab-terminal-started", wizard_terminal),
        scene("settings-diagnostics-forges-both", diagnostics_both),
        scene(
            "settings-diagnostics-forges-github-only",
            diagnostics_github_only,
        ),
        scene("onboarding-forge-both-ready", wizard_both_ready),
        scene("onboarding-forge-one-folded", wizard_one_folded),
    ]
}

/// A host `user` is signed in to, its token `source`.
fn account(host: &str, user: &str, source: TokenSource) -> HostAccount {
    HostAccount {
        host: host.to_owned(),
        user: Some(user.to_owned()),
        source,
    }
}

/// `checks` with `facts` on the one of `id`.
fn facts_on(checks: Vec<Check>, id: CheckId, facts: &[Fact]) -> Vec<Check> {
    checks
        .into_iter()
        .map(|check| {
            if check.id == id {
                Check {
                    facts: facts.to_vec(),
                    ..check
                }
            } else {
                check
            }
        })
        .collect()
}

/// `checks` with those of `ids` marked as no Project's.
fn unused(checks: Vec<Check>, ids: [CheckId; 2]) -> Vec<Check> {
    checks
        .into_iter()
        .map(|check| Check {
            relevant: !ids.contains(&check.id) && check.relevant,
            ..check
        })
        .collect()
}

/// git and `gh` ready: signed in as `ada` on github.com, `gh`'s own token.
fn gh_ready() -> Vec<Check> {
    let checks = github(
        CheckState::Passed,
        CheckState::Passed,
        CheckState::Passed,
        true,
    );
    let checks = facts_on(checks, CheckId::Git, &[Fact::Version("2.47.1".to_owned())]);
    let checks = facts_on(
        checks,
        CheckId::GhInstalled,
        &[
            Fact::Version("2.62.0".to_owned()),
            Fact::Program("/opt/homebrew/bin/gh".into()),
            Fact::GitProtocol("https".to_owned()),
        ],
    );
    facts_on(
        checks,
        CheckId::GhSignedIn,
        &[Fact::Accounts(vec![account(
            "github.com",
            "ada",
            TokenSource::Stored,
        )])],
    )
}

/// `glab` ready: `accounts` signed in, over SSH.
fn glab_ready(accounts: Vec<HostAccount>) -> Vec<Check> {
    let hosts: Vec<&str> = accounts
        .iter()
        .map(|account| account.host.as_str())
        .collect();
    let checks = gitlab(
        CheckState::Passed,
        CheckState::Passed,
        CheckState::Passed,
        (true, &hosts),
    );
    let checks = facts_on(
        checks,
        CheckId::GlabInstalled,
        &[
            Fact::Version("1.122.0".to_owned()),
            Fact::Program("/opt/homebrew/bin/glab".into()),
            Fact::GitProtocol("ssh".to_owned()),
        ],
    );
    facts_on(checks, CheckId::GlabSignedIn, &[Fact::Accounts(accounts)])
}

/// `glab` not installed.
fn glab_absent() -> Vec<Check> {
    gitlab(
        CheckState::Passed,
        glab_missing(),
        glab_signed_out(&["gitlab.com"]),
        (true, &["gitlab.com"]),
    )
}

/// `gh` not installed.
fn gh_absent() -> Vec<Check> {
    github(CheckState::Passed, gh_missing(), gh_signed_out(), true)
}

/// The checks of `forges` over a report where Codex is ready.
fn report(forges: Vec<Check>) -> SetupReport {
    let mut report = with(all_but_linear(), forges, Vec::new());
    report.forge_ready = report.checks.iter().any(|check| {
        matches!(check.id, CheckId::GhSignedIn | CheckId::GlabSignedIn)
            && check.state == CheckState::Passed
    });
    report
}

/// The checks of both forges ready: GitHub with its own token, GitLab with
/// two hosts, one of them with its token from the environment.
fn both_ready() -> Vec<Check> {
    let gitlab = glab_ready(vec![
        account(
            "gitlab.com",
            "ada",
            TokenSource::Environment {
                variable: "GITLAB_TOKEN".to_owned(),
            },
        ),
        account("gitlab.example.com", "ada.lovelace", TokenSource::Stored),
    ]);
    gh_ready().into_iter().chain(gitlab).collect()
}

/// GitHub only: `gh` ready, `glab` absent and no Project's.
fn github_only() -> Vec<Check> {
    let rows = gh_ready().into_iter().chain(glab_absent()).collect();
    unused(rows, [CheckId::GlabInstalled, CheckId::GlabSignedIn])
}

/// GitLab only, its token from the environment: `glab` ready, `gh` absent
/// and no Project's.
fn gitlab_token_only() -> Vec<Check> {
    let gitlab = glab_ready(vec![account(
        "gitlab.com",
        "ada",
        TokenSource::Environment {
            variable: "GITLAB_TOKEN".to_owned(),
        },
    )]);
    let rows = gh_absent().into_iter().chain(gitlab).collect();
    unused(rows, [CheckId::GhInstalled, CheckId::GhSignedIn])
}

/// Git with `gh` ready and `glab` signed out of two hosts, with a Workspace
/// selected: each host's Run in a terminal and command.
fn git_gitlab_signed_out(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings_with(Pane::Git, signed_out_of_two(gh_ready()), chrome, window, cx)
}

/// The report of `github` and of `glab` signed out of two hosts.
fn signed_out_of_two(github: Vec<Check>) -> SetupReport {
    let hosts = ["gitlab.com", "git.acme.dev:8443"];
    let signed_out = gitlab(
        CheckState::Passed,
        CheckState::Passed,
        glab_signed_out(&hosts),
        (true, &hosts),
    );
    report(github.into_iter().chain(signed_out).collect())
}

/// `view` with the toast a sign-in's terminal leaves, in `window` through
/// `cx`. Returns the view.
fn started_terminal(view: AnyView, window: &mut Window, cx: &mut App) -> AnyView {
    window.defer(cx, |window, cx| {
        let text = words::terminal_started("Fix the login redirect for deep links");
        window.push_notification(Notification::info(text), cx);
    });
    view
}

/// Diagnostics after Run in a terminal, two hosts signed out.
fn diagnostics_terminal(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let view = settings_with(
        Pane::Diagnostics,
        signed_out_of_two(gh_ready()),
        chrome,
        window,
        cx,
    );
    started_terminal(view, window, cx)
}

/// The wizard's forge step after Run in a terminal, two hosts signed out and
/// no `gh`, so GitLab's rows are unfolded. A Workspace is selected, so that
/// the button that leaves the toast is there.
fn wizard_terminal(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let report = signed_out_of_two(gh_absent());
    let view = wizard_at_forges(crowded(), report, chrome, window, cx);
    started_terminal(view, window, cx)
}

/// Git with both forges ready.
fn git_both(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings_with(Pane::Git, report(both_ready()), chrome, window, cx)
}

/// Git with GitHub ready and GitLab quiet.
fn git_github_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings_with(Pane::Git, report(github_only()), chrome, window, cx)
}

/// Git with GitLab ready on a token from the environment and GitHub quiet.
fn git_gitlab_token(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings_with(Pane::Git, report(gitlab_token_only()), chrome, window, cx)
}

/// Git with neither forge installed: both ask to be set up, neither is red
/// before the other.
fn git_none(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let rows = gh_absent().into_iter().chain(glab_absent()).collect();
    let mut report = report(rows);
    report.ready = false;
    settings_with(Pane::Git, report, chrome, window, cx)
}

/// Diagnostics with both forges ready: a Forges section, both Ready.
fn diagnostics_both(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings_with(Pane::Diagnostics, report(both_ready()), chrome, window, cx)
}

/// Diagnostics with GitHub ready and GitLab quiet: both rows are there.
fn diagnostics_github_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings_with(Pane::Diagnostics, report(github_only()), chrome, window, cx)
}

/// The wizard's forge step with both forges ready: both rows, no button. In
/// `chrome` and `window`, through `cx`.
fn wizard_both_ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard_at_forges(empty(), report(both_ready()), chrome, window, cx)
}

/// The wizard's forge step with GitHub ready and GitLab folded behind its
/// "Set up GitLab too" button, in `chrome` and `window` through `cx`.
fn wizard_one_folded(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard_at_forges(empty(), report(github_only()), chrome, window, cx)
}

/// Returns the wizard over `state` at its forge step, its checks `report`, in
/// `chrome` and `window` through `cx`.
fn wizard_at_forges(
    state: AppState,
    report: SetupReport,
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    wizard_over(
        state,
        report,
        |onboarding, cx| {
            onboarding.pick(Some(Start::Remote), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}

#[cfg(test)]
mod tests {
    use super::{both_ready, report};
    use crate::model::onboarding::forge_quiet;
    use ensemblr_core::forge::Forge;

    /// Both forges ready: neither folds behind a button.
    #[test]
    fn the_fixture_with_both_ready_folds_neither() {
        let report = report(both_ready());
        assert!(!forge_quiet(Forge::Github, &report));
        assert!(!forge_quiet(Forge::Gitlab, &report));
    }
}
