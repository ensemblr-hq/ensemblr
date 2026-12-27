//! Deterministic states of the Release cutover ledger.

#![cfg_attr(
    any(test, feature = "ui-snapshots"),
    expect(clippy::unwrap_used, reason = "literal snapshot fixtures are valid")
)]

use std::path::Path;

use ensemblr_core::HarnessId;
use ensemblr_core::cutover::{
    ConfigDigest, CutoverConfig, CutoverConfigImport, CutoverConfigSkip, CutoverConfigSkipReason,
    CutoverFacts, CutoverNotMigrated, CutoverPath, CutoverPlaces, CutoverPlan, CutoverProject,
    CutoverSession, CutoverSkip, CutoverSkipReason, CutoverVerdict, CutoverWorkspace,
    NotMigratedKind,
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

/// The deterministic cutover scenes available to the snapshot runner.
pub(super) fn scenes() -> Vec<Scene> {
    let scene = |name, build| Scene {
        name,
        sizes: &SIZES,
        chromes: Chromes::Both,
        build,
    };
    vec![
        scene("cutover-root", |chrome, window, cx| {
            main(root_model(None), chrome, window, cx)
        }),
        scene("cutover-settings", settings),
        scene("cutover-shared-config", shared_config),
        scene("cutover-decline", |chrome, window, cx| {
            let mut model = root_model(None);
            model.confirm_decline(true);
            main(model, chrome, window, cx)
        }),
        scene("cutover-scanning", |chrome, window, cx| {
            let mut model = CutoverModel::default();
            model.begin_scan(places().source_root.as_str().into());
            main(model, chrome, window, cx)
        }),
        scene("cutover-ready", ready),
        scene("cutover-blocked-running", blocked_running),
        scene("cutover-empty", empty),
        scene("cutover-failed", |chrome, window, cx| {
            let line = crate::strings::cutover::ROOT_CHANGED.get().to_owned();
            let mut model = root_model(Some(line));
            model.mark_interrupted();
            main(model, chrome, window, cx)
        }),
        scene("cutover-applied", applied),
        scene("cutover-repeated", repeated),
    ]
}

fn path(value: &str) -> CutoverPath {
    CutoverPath::from_path(Path::new(value)).unwrap()
}

/// Builds the reviewed fixture with Projects, Workspaces, Sessions and omissions.
fn plan() -> CutoverPlan {
    CutoverPlan::from_facts(CutoverFacts {
        places: places(),
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
        config_digest: ConfigDigest::of(b"cutover snapshot"),
        config: CutoverConfig::default(),
        projects: vec![
            CutoverProject {
                name: "concierge".to_owned(),
                source: path("/home/p/Ensemblr/repos/concierge"),
                destination: path("/home/p/Ensemblr/repos/concierge"),
                remote: Some("ensemblr-hq/ensemblr".to_owned()),
                branch: Some("master".to_owned()),
                head: Some("01234567".to_owned()),
                common_dir: path("/home/p/Ensemblr/repos/concierge/.git"),
                verdict: CutoverVerdict::AlreadyPresent,
            },
            CutoverProject {
                name: "website".to_owned(),
                source: path("/home/p/Ensemblr/repos/website"),
                destination: path("/home/p/Ensemblr/repos/website"),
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
            destination: path("/home/p/Ensemblr/workspaces/concierge/new-york"),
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

/// Builds the reviewed fixture with no records or settings to add.
pub(crate) fn empty_plan() -> CutoverPlan {
    CutoverPlan::from_facts(CutoverFacts {
        places: places(),
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
        config_digest: ConfigDigest::of(b"empty cutover snapshot"),
        config: CutoverConfig::default(),
        projects: Vec::new(),
        workspaces: Vec::new(),
        sessions: Vec::new(),
        skips: Vec::new(),
        not_migrated: Vec::new(),
    })
    .unwrap()
}

/// The fixture directories used by the reviewed source and destination.
fn places() -> CutoverPlaces {
    CutoverPlaces {
        source_root: path("/home/p/Ensemblr"),
        source_config: path("/home/p/.config/ensemblr"),
        destination_root: path("/home/p/Ensemblr"),
        destination_config: path("/home/p/.config/ensemblr"),
        destination_data: path("/home/p/.local/share/dev.ensemblr.app"),
    }
}

/// Builds the cutover model after the supplied scan result.
pub(crate) fn scanned(result: Result<CutoverPlan, CutoverProblem>) -> CutoverModel {
    let mut model = CutoverModel::default();
    let root = result.as_ref().map_or_else(
        |_| places().source_root.as_str().into(),
        |plan| plan.facts.places.source_root.as_str().into(),
    );
    let request = model.begin_scan(root);
    assert!(model.finish_scan(request, result));
    model
}

/// Builds the cutover model after applying the fixture plan with the supplied adoption counts.
fn applied_model(reviewed: CutoverPlan, counts: (u32, u32, u32)) -> CutoverModel {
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

/// The review of a plan that is ready to apply, in `chrome`, in `window`
/// through `cx`.
pub(super) fn ready(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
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

/// Renders adoption totals in the fixture `window` with the selected `chrome`.
fn applied(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    main(applied_model(plan(), (1, 1, 1)), chrome, window, cx)
}

/// The daemon has all reviewed records already and creates no new ones.
fn repeated(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut facts = plan().facts;
    for project in &mut facts.projects {
        project.verdict = CutoverVerdict::AlreadyPresent;
    }
    for workspace in &mut facts.workspaces {
        workspace.verdict = CutoverVerdict::AlreadyPresent;
    }
    for session in &mut facts.sessions {
        session.verdict = CutoverVerdict::AlreadyPresent;
    }
    let reviewed = CutoverPlan::from_facts(facts).unwrap();
    main(applied_model(reviewed, (0, 0, 0)), chrome, window, cx)
}

/// The suggested root, optionally showing why it needs reconfirmation.
fn root_model(refusal: Option<String>) -> CutoverModel {
    let mut model = CutoverModel::default();
    model.choose_root(places().source_root.as_str().into(), false, refusal);
    model
}

/// Settings-only plan with a long command, a redacted value and refused entries.
fn settings(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let config = CutoverConfig {
        imported: vec![
            CutoverConfigImport {
                pointer: "/repositoryDefaults/scripts/setup".to_owned(),
                value: serde_json::json!(format!(
                    "cd fixtures && printf '%s\n' '{}'",
                    "a-very-long-fixture-path/".repeat(18)
                )),
            },
            CutoverConfigImport {
                pointer: "/repositoryDefaults/environment".to_owned(),
                value: serde_json::json!({"EXAMPLE": "[redacted]"}),
            },
        ],
        kept: vec!["/defaultBranch".to_owned()],
        skipped: vec![
            CutoverConfigSkip {
                pointer: "/managed".to_owned(),
                reason: CutoverConfigSkipReason::Managed,
            },
            CutoverConfigSkip {
                pointer: "/uiMode".to_owned(),
                reason: CutoverConfigSkipReason::Invalid,
            },
            CutoverConfigSkip {
                pointer: "/repositoryDefaults/scripts/run".to_owned(),
                reason: CutoverConfigSkipReason::Conflict,
            },
        ],
        ..CutoverConfig::default()
    };
    let mut facts = empty_plan().facts;
    facts.places = CutoverPlaces {
        source_root: path("/Users/p/Ensemblr"),
        source_config: path("/Users/p/.config/ensemblr"),
        destination_root: path("/Users/p/Ensemblr"),
        destination_config: path("/Users/p/Library/Application Support/Ensemblr"),
        destination_data: path("/Users/p/Library/Application Support/Ensemblr"),
    };
    facts.config = config;
    main(
        scanned(Ok(CutoverPlan::from_facts(facts).unwrap())),
        chrome,
        window,
        cx,
    )
}

/// An empty plan whose existing settings already apply.
fn shared_config(chrome: Chrome, window: &mut Window, cx: &mut App) -> AnyView {
    let mut facts = empty_plan().facts;
    facts.config.shared = true;
    main(
        scanned(Ok(CutoverPlan::from_facts(facts).unwrap())),
        chrome,
        window,
        cx,
    )
}
