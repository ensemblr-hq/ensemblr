//! Phase 23's scenes for a Harness whose models couldn't be read: Setup's
//! Diagnostics row with its sentence and Retry. The footer popover's scene
//! (`footer-setup-popover`, in `open_in`) takes its Harnesses from here.

use ensemblr_client::{HarnessInfo, Readiness, WorkspacesEvent};
use ensemblr_core::HarnessId;
use ensemblr_core::setup::{CheckProblem, CheckState, HarnessProblem, SetupReport};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::crowded;
use super::settings::{on_settings_in, snapshot, usual};
use super::{Chromes, Scene};
use crate::model::fix_row::testing::{harness, with};
use crate::model::onboarding::testing::{none_ready, ready};
use crate::model::settings::Pane;
use crate::state::app::{AppState, Feed};
use crate::state::prefs::Prefs;

/// Every scene of this part.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![scene(
        "settings-diagnostics-models-unreadable",
        diagnostics_models_unreadable,
    )]
}

/// Codex answered, but its list of models didn't read; Claude Code runs.
pub(super) fn unreadable_harnesses() -> Vec<HarnessInfo> {
    let info = |harness, readiness| HarnessInfo {
        harness,
        readiness,
        program: None,
        can_branch: false,
    };
    vec![
        info(
            HarnessId::ClaudeCode,
            Readiness::Ready {
                version: "2.4.1".to_owned(),
                fit: ensemblr_client::VersionFit::Tested,
            },
        ),
        info(HarnessId::Codex, Readiness::ModelsUnreadable),
        info(HarnessId::Pi, Readiness::NotInstalled),
    ]
}

/// The crowded app with those Harnesses.
fn unreadable_app() -> AppState {
    let mut app = crowded();
    app.fold(Feed::Event(WorkspacesEvent::HarnessesChanged(
        unreadable_harnesses(),
    )));
    app
}

/// What the daemon's report says of that Codex: models it couldn't read.
/// Returns the report.
fn unreadable_report() -> SetupReport {
    let codex = harness(
        HarnessId::Codex,
        CheckState::Failed(CheckProblem::Harness {
            problem: HarnessProblem::ModelsUnreadable,
        }),
        Vec::new(),
    );
    with(
        none_ready(),
        vec![
            ready(
                HarnessId::ClaudeCode,
                "2.4.1",
                "/Users/you/.local/bin/claude",
            ),
            codex,
        ],
        Vec::new(),
    )
}

/// Diagnostics with Codex's row: its sentence and Retry.
fn diagnostics_models_unreadable(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| unreadable_app());
    let view = on_settings_in(
        &app,
        Pane::Diagnostics,
        snapshot(&usual()),
        |_, _| {},
        chrome,
        window,
        cx,
    );
    if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
        setup.update(cx, |setup, cx| setup.receive(unreadable_report(), cx));
    }
    view
}
