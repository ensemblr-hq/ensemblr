//! The seven deterministic states of the Release cutover ledger.

#![cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]

use std::path::Path;

use ensemblr_core::HarnessId;
use ensemblr_core::cutover::{
    ConfigDigest, CutoverFacts, CutoverNotMigrated, CutoverPath, CutoverPlaces, CutoverPlan,
    CutoverProject, CutoverSession, CutoverSkip, CutoverSkipReason, CutoverVerdict,
    CutoverWorkspace, NotMigratedKind,
};
use ensemblr_ui::snapshots::SIZES;
use ensemblr_ui::title_bar::Chrome;
use gpui::{AnyView, App, AppContext as _, Window};

use super::fixtures::crowded;
use super::{Chromes, Scene};
use crate::model::cutover::{AppliedCutover, CutoverModel, CutoverProblem};
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("cutover-scanning", scanning),
        scene("cutover-ready", ready),
        scene("cutover-blocked-running", blocked_running),
        scene("cutover-empty", empty),
        scene("cutover-failed", failed),
        scene("cutover-applied", applied),
        scene("cutover-repeated", repeated),
    ]
}

fn path(value: &str) -> CutoverPath {
    CutoverPath::from_path(Path::new(value)).unwrap()
}

fn plan() -> CutoverPlan {
    CutoverPlan::from_facts(CutoverFacts {
        places: places(),
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
        config_digest: ConfigDigest::of(b"cutover snapshot"),
        config: ensemblr_core::cutover::CutoverConfig::default(),
        projects: vec![
            CutoverProject {
                name: "concierge".to_owned(),
                source: path("/home/p/Ensemblr/repos/concierge"),
                destination: path("/home/p/Ensemblr-release/repos/concierge"),
                remote: Some("ensemblr-hq/ensemblr".to_owned()),
                branch: Some("master".to_owned()),
                head: Some("01234567".to_owned()),
                common_dir: path("/home/p/Ensemblr/repos/concierge/.git"),
                verdict: CutoverVerdict::AlreadyPresent,
            },
            CutoverProject {
                name: "website".to_owned(),
                source: path("/home/p/Ensemblr/repos/website"),
                destination: path("/home/p/Ensemblr-release/repos/website"),
                remote: Some("psoldunov/website".to_owned()),
                branch: Some("main".to_owned()),
                head: Some("89abcdef".to_owned()),
                common_dir: path("/home/p/Ensemblr/repos/website/.git"),
                verdict: CutoverVerdict::Adopt,
            },
        ],
        workspaces: vec![CutoverWorkspace {
            project: "concierge".to_owned(),
            name: "new-york".to_owned(),
            source: path("/home/p/Ensemblr/workspaces/concierge/new-york"),
            destination: path("/home/p/Ensemblr-release/workspaces/concierge/new-york"),
            branch: "psoldunov/tsc-312".to_owned(),
            head: "fedcba98".to_owned(),
            common_dir: path("/home/p/Ensemblr/repos/concierge/.git"),
            verdict: CutoverVerdict::Adopt,
        }],
        sessions: vec![CutoverSession {
            project: "concierge".to_owned(),
            workspace: "new-york".to_owned(),
            harness: HarnessId::ClaudeCode,
            harness_session: "4e26eb7f-871a-4ca2-b9d0-5e17678259e7".to_owned(),
            verdict: CutoverVerdict::Adopt,
        }],
        skips: vec![CutoverSkip {
            item: Some("workspaces/archive/broken-worktree".to_owned()),
            reason: CutoverSkipReason::BrokenWorktree,
        }],
        not_migrated: [
            (NotMigratedKind::Board, Some(4)),
            (NotMigratedKind::Pins, Some(7)),
            (NotMigratedKind::ChatTabs, Some(12)),
            (NotMigratedKind::UiPreferences, None),
        ]
        .into_iter()
        .map(|(kind, count)| CutoverNotMigrated { kind, count })
        .collect(),
    })
    .unwrap()
}

fn empty_plan() -> CutoverPlan {
    CutoverPlan::from_facts(CutoverFacts {
        places: places(),
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
        config_digest: ConfigDigest::of(b"empty cutover snapshot"),
        config: ensemblr_core::cutover::CutoverConfig::default(),
        projects: Vec::new(),
        workspaces: Vec::new(),
        sessions: Vec::new(),
        skips: Vec::new(),
        not_migrated: Vec::new(),
    })
    .unwrap()
}

fn places() -> CutoverPlaces {
    CutoverPlaces {
        source_root: path("/home/p/Ensemblr"),
        source_config: path("/home/p/.config/ensemblr"),
        destination_root: path("/home/p/Ensemblr-release"),
        destination_config: path("/home/p/.config/ensemblr-release"),
        destination_data: path("/home/p/.local/share/ensemblr"),
    }
}

/// Builds the cutover model after the supplied scan result.
fn scanned(result: Result<CutoverPlan, CutoverProblem>) -> CutoverModel {
    let mut model = CutoverModel::default();
    let request = model.begin_scan(places().source_root.as_str().into());
    assert!(model.finish_scan(request, result));
    model
}

/// Builds the cutover model after applying the fixture plan with the supplied adoption counts.
fn applied_model(counts: (u32, u32, u32)) -> CutoverModel {
    let reviewed = plan();
    let mut model = scanned(Ok(reviewed.clone()));
    let (request, _, _) = model.begin_apply().unwrap();
    assert!(model.finish_apply(
        request,
        Ok(AppliedCutover {
            plan: reviewed,
            projects: counts.0,
            workspaces: counts.1,
            sessions: counts.2,
        }),
    ));
    model
}

fn main(model: CutoverModel, chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let app = cx.new(|_| crowded());
    app.update(cx, |app: &mut AppState, cx| {
        app.set_cutover_fixture(model, cx);
    });
    let layout = cx.new(|_| Layout::in_memory());
    cx.new(|cx| MainWindow::new(app, layout, chrome, window, cx))
        .into()
}

fn scanning(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut model = CutoverModel::default();
    model.begin_scan(places().source_root.as_str().into());
    main(model, chrome, window, cx)
}

fn ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main(scanned(Ok(plan())), chrome, window, cx)
}

fn blocked_running(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main(
        scanned(Err(CutoverProblem::LegacyRunning)),
        chrome,
        window,
        cx,
    )
}

fn empty(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main(scanned(Ok(empty_plan())), chrome, window, cx)
}

fn failed(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main(
        scanned(Err(CutoverProblem::Message(
            "The legacy config could not be read. Check its permissions and try again.".to_owned(),
        ))),
        chrome,
        window,
        cx,
    )
}

fn applied(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main(applied_model((1, 1, 1)), chrome, window, cx)
}

fn repeated(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main(applied_model((0, 0, 0)), chrome, window, cx)
}
