//! Builder C's scenes: the wizard's steps (plan §3.6 #27–32).

use ensemblr_client::integrations::{IntegrationsInfo, KeyringState};
use ensemblr_core::setup::{CheckState, SetupReport};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Context, Window};

use super::fixtures::empty;
use super::{Scene, scene};
use crate::model::fix_row::testing::{gitlab, glab_missing, glab_signed_out, with};
use crate::model::issues::IssuesModel;
use crate::model::onboarding::Start;
use crate::model::onboarding::testing::{all_but_linear, codex_only, none_ready, snapshot};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::state::onboarding::Onboarding;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

/// Every wizard scene.
pub(super) fn scenes() -> Vec<Scene> {
    vec![
        scene("wizard-welcome", welcome),
        scene("wizard-welcome-picked", welcome_picked),
        scene("wizard-harness-none", harness_none),
        scene("wizard-harness-codex-only", harness_codex_only),
        scene("wizard-github-signed-out", github_signed_out),
        scene("onboarding-forge-gitlab-only", forge_gitlab_only),
        scene("onboarding-forge-github-only", forge_github_only),
        scene(
            "onboarding-forge-gitlab-only-opened",
            forge_gitlab_only_opened,
        ),
        scene("onboarding-gitlab-ready", gitlab_ready),
        scene("wizard-trackers", linear),
        scene("fleet-share-wizard", linear_waiting),
        scene("wizard-ready", ready),
    ]
}

/// The Main window with the wizard over it, its checks `report`, after
/// `then`.
pub(super) fn wizard(
    report: SetupReport,
    then: impl FnOnce(&mut Onboarding, &mut Context<'_, Onboarding>),
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    wizard_over(empty(), report, then, chrome, window, cx)
}

/// [`wizard`] over `state`, such as one with a Workspace selected, as when the
/// wizard is run again from Diagnostics.
pub(super) fn wizard_over(
    state: AppState,
    report: SetupReport,
    then: impl FnOnce(&mut Onboarding, &mut Context<'_, Onboarding>),
    chrome: Chrome,
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let app = cx.new(|_| state);
    Prefs::offline(&app, cx);
    if let Some(prefs) = Prefs::get(cx) {
        let (config, onboarding) = (prefs.config.clone(), prefs.onboarding.clone());
        config.update(cx, |config, cx| config.receive(snapshot(None), cx));
        onboarding.update(cx, |onboarding, cx| {
            onboarding.set_report(report, cx);
            onboarding.first_run(cx);
            then(onboarding, cx);
        });
    }
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}

/// Welcome: three ways to start, none picked yet.
pub(super) fn welcome(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(none_ready(), |_, _| {}, chrome, window, cx)
}

/// Welcome with a start picked: Continue joins the footer.
fn welcome_picked(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        none_ready(),
        |onboarding, cx| onboarding.pick(Some(Start::Folder), cx),
        chrome,
        window,
        cx,
    )
}

/// No agent ready: every card says what to run.
fn harness_none(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        none_ready(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}

/// Codex ready: Claude Code and Pi optional and dimmed, Continue on.
fn harness_codex_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        codex_only(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}

/// GitHub: gh installed, signed out.
fn github_signed_out(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        codex_only(),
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

/// codex ready, `glab` installed and signed in, `gh` installed and signed
/// out: GitLab alone is enough.
fn with_glab() -> SetupReport {
    let rows = gitlab(
        CheckState::Passed,
        CheckState::Passed,
        CheckState::Passed,
        (false, &["gitlab.com"]),
    );
    with(codex_only(), rows, Vec::new())
}

/// codex ready and `gh` signed in, `glab` not installed: GitHub alone is
/// enough.
fn with_gh_only() -> SetupReport {
    let rows = gitlab(
        CheckState::Passed,
        glab_missing(),
        glab_signed_out(&["gitlab.com"]),
        (false, &["gitlab.com"]),
    );
    with(all_but_linear(), rows, Vec::new())
}

/// The forge step with only `glab` ready: its rows lead, `gh`'s are optional
/// and quiet, and Continue is on.
fn forge_gitlab_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        with_glab(),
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

/// The forge step as [`forge_gitlab_only`], after the user opened GitHub's
/// folded rows to set it up on purpose.
fn forge_gitlab_only_opened(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        with_glab(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::Remote), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.open_forge(ensemblr_core::forge::Forge::Github, cx);
        },
        chrome,
        window,
        cx,
    )
}

/// The GitHub twin: only `gh` ready, `glab`'s rows optional and quiet.
fn forge_github_only(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        with_gh_only(),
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

/// Ready with GitLab alone set up: "GitLab is ready." and Clone a Project.
fn gitlab_ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        with_glab(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::Remote), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}

/// Linear, not connected yet.
fn linear(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        all_but_linear(),
        |onboarding, cx| {
            onboarding.app().update(cx, |app, cx| {
                app.set_issues_fixture(
                    IssuesModel {
                        info: Some(IntegrationsInfo {
                            kaneo: Vec::new(),
                            keyring: KeyringState::Memory,
                            linear_client_id: true,
                            linear: Vec::new(),
                            infisical: Vec::new(),
                            fleet: None,
                        }),
                        ..IssuesModel::default()
                    },
                    cx,
                );
            });
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}

/// The Trackers step of a Fleet member whose Linear account waits.
fn linear_waiting(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        all_but_linear(),
        |onboarding, cx| {
            onboarding.app().update(cx, |app, cx| {
                let mut model = super::fleet_share::shared_model();
                if let Some(info) = model.info.as_mut() {
                    info.linear.retain(|account| {
                        account.state
                            == ensemblr_client::integrations::TrackerAccountState::WaitingForFleet
                    });
                }
                app.set_issues_fixture(model, cx);
            });
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}

/// Ready: GitHub left for later with what that costs; Create a project….
fn ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        codex_only(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.defer(cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}
