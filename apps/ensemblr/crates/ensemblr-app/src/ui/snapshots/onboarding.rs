//! Builder C's scenes: the wizard's steps (plan §3.6 #27–32).

use ensemblr_client::integrations::{IntegrationsInfo, KeyringState};
use ensemblr_core::setup::{CheckState, SetupReport};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Context, Window};

use super::fixtures::empty;
use super::{Chromes, Scene};
use crate::model::fix_row::testing::{gitlab, glab_signed_out, with};
use crate::model::linear::LinearModel;
use crate::model::onboarding::testing::{all_but_linear, codex_only, none_ready, snapshot};
use crate::model::onboarding::{Forges, Start};
use crate::state::layout::Layout;
use crate::state::onboarding::Onboarding;
use crate::state::prefs::Prefs;
use crate::ui::main_window::MainWindow;

/// Every wizard scene.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("wizard-welcome", welcome),
        scene("wizard-welcome-picked", welcome_picked),
        scene("wizard-harness-none", harness_none),
        scene("wizard-harness-codex-only", harness_codex_only),
        scene("wizard-github-signed-out", github_signed_out),
        scene("onboarding-gitlab-forge-choice", gitlab_forge_choice),
        scene("onboarding-gitlab-both-forges", gitlab_both_forges),
        scene("onboarding-gitlab-ready", gitlab_ready),
        scene("wizard-linear", linear),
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
    let app = cx.new(|_| empty());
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

/// codex ready, `glab` installed and signed out of gitlab.com, in the report.
fn with_glab() -> SetupReport {
    let rows = gitlab(
        CheckState::Passed,
        CheckState::Passed,
        glab_signed_out(&["gitlab.com"]),
        (false, &["gitlab.com"]),
    );
    with(codex_only(), rows, Vec::new())
}

/// The forge step with GitLab picked: glab's rows lead and the title and
/// line name GitLab.
fn gitlab_forge_choice(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        with_glab(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::Github), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.pick_forges(Forges::Gitlab, cx);
        },
        chrome,
        window,
        cx,
    )
}

/// The forge step with both picked: neutral words, glab's rows then gh's.
fn gitlab_both_forges(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        with_glab(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::Github), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.pick_forges(Forges::Both, cx);
        },
        chrome,
        window,
        cx,
    )
}

/// Ready with GitLab picked and still signed out: its merge requests
/// consequence and "Open a GitLab Project".
fn gitlab_ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        with_glab(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::Github), cx);
            onboarding.proceed(cx);
            onboarding.proceed(cx);
            onboarding.pick_forges(Forges::Gitlab, cx);
            onboarding.defer(cx);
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
                app.set_linear_fixture(
                    LinearModel {
                        info: Some(IntegrationsInfo {
                            keyring: KeyringState::Memory,
                            linear_client_id: true,
                            linear: Vec::new(),
                            infisical: Vec::new(),
                        }),
                        ..LinearModel::default()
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
