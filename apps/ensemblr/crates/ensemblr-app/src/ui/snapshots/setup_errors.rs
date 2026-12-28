//! Phase 23's scenes for a Harness whose models couldn't be read: Setup's
//! Diagnostics row with its sentence and Retry. The footer popover's scene
//! (`footer-setup-popover`, in `open_in`) takes its Harnesses from here.

use ensemblr_client::{HarnessInfo, Readiness, WorkspacesEvent};
use ensemblr_core::HarnessId;
use ensemblr_core::setup::{CheckProblem, CheckState, HarnessProblem, SetupReport};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::{crowded, harnesses};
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

/// Returns the fixtures' Harnesses with a Codex that answered but whose list
/// of models didn't read; Claude Code runs.
pub(super) fn unreadable_harnesses() -> Vec<HarnessInfo> {
    harnesses()
        .into_iter()
        .map(|info| match info.harness {
            HarnessId::Codex => HarnessInfo {
                readiness: Readiness::ModelsUnreadable,
                ..info
            },
            _ => info,
        })
        .collect()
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
    let merged = with(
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
    );
    ensemblr_core::setup::report(merged.checks, &[])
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
