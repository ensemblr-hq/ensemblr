//! Claude Code at a version newer than any Ensemblr was tested with
//! (ADR 0228): the quiet mark beside its Ready pill in Settings ›
//! Harnesses, in Diagnostics and on the wizard's card, and its tooltip.

use ensemblr_client::{HarnessInfo, Readiness, VersionFit, WorkspacesEvent};
use ensemblr_core::HarnessId;
use ensemblr_core::setup::{Check, Fact, SetupReport};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::crowded;
use super::onboarding::wizard;
use super::settings::{on_settings_in, snapshot, usual};
use super::surface::Surface;
use super::{Chromes, Scene};
use crate::model::fix_row::testing::with;
use crate::model::onboarding::Start;
use crate::model::onboarding::testing::{none_ready, ready};
use crate::model::settings::Pane;
use crate::state::app::Feed;
use crate::state::prefs::Prefs;

/// The version Claude Code reports.
const VERSION: &str = "2.9.0";
/// Its program.
const PROGRAM: &str = "/Users/you/.local/bin/claude";
/// How long the pointer rests on the mark, in ms: past the half second
/// after which GPUI shows a tooltip.
const REST: u64 = 600;

/// Returns the scenes with the mark: each place that shows it.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("settings-harnesses-newer", in_harnesses),
        scene("settings-diagnostics-newer", in_diagnostics),
        scene("wizard-harness-newer", in_wizard),
    ]
}

/// Returns the scene with the pointer resting on the mark until its tooltip
/// shows.
pub(super) fn surfaces() -> Vec<Surface> {
    vec![Surface {
        name: "tooltip-harness-newer",
        sizes: &SIZES,
        chromes: Chromes::Both,
        build: in_harnesses,
        act: Some(|driver| {
            driver.move_onto("newer-ClaudeCode");
            driver.wait(REST);
        }),
    }]
}

/// The daemon's report with that Claude Code.
///
/// Returns the report: Claude Code ready, every other check as
/// [`none_ready`] has it, with the roles and the verdict the daemon gives.
fn report() -> SetupReport {
    let claude = Check {
        facts: vec![
            Fact::NewerVersion(VERSION.to_owned()),
            Fact::Program(PROGRAM.into()),
        ],
        ..ready(HarnessId::ClaudeCode, VERSION, PROGRAM)
    };
    ensemblr_core::setup::report(with(none_ready(), vec![claude], Vec::new()).checks, &[])
}

/// Builds Settings on `pane`, with that Claude Code, in `window` with
/// `chrome`, through `cx`. Returns the view.
fn settings(pane: Pane, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| {
        let mut app = crowded();
        app.fold(Feed::Event(WorkspacesEvent::HarnessesChanged(vec![
            HarnessInfo {
                harness: HarnessId::ClaudeCode,
                readiness: Readiness::Ready {
                    version: VERSION.to_owned(),
                    fit: VersionFit::Newer,
                },
                program: Some(PROGRAM.into()),
                can_branch: true,
            },
        ])));
        app
    });
    let view = on_settings_in(
        &app,
        pane,
        snapshot(&usual()),
        |_, _| {},
        chrome,
        window,
        cx,
    );
    if let Some(setup) = Prefs::get(cx).map(|prefs| prefs.setup.clone()) {
        setup.update(cx, |setup, cx| setup.receive(report(), cx));
    }
    view
}

/// Builds Settings › Harnesses on Claude Code's tab, in `window` with
/// `chrome`, through `cx`. Returns the view.
fn in_harnesses(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings(Pane::Harnesses, chrome, window, cx)
}

/// Builds Diagnostics, with its Claude Code row, in `window` with
/// `chrome`, through `cx`. Returns the view.
fn in_diagnostics(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    settings(Pane::Diagnostics, chrome, window, cx)
}

/// Builds the wizard's Harness step, in `window` with `chrome`, through
/// `cx`. Returns the view.
fn in_wizard(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    wizard(
        report(),
        |onboarding, cx| {
            onboarding.pick(Some(Start::New), cx);
            onboarding.proceed(cx);
        },
        chrome,
        window,
        cx,
    )
}
