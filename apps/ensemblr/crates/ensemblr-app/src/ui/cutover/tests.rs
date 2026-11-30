//! The cutover overlay stays inside the body below the title band.

use ensemblr_ui::theme::{self, Look};
use ensemblr_ui::title_bar::Chrome;
use gpui::{AppContext as _, TestAppContext, WindowControls};

use crate::model::cutover::CutoverModel;
use crate::state::app::AppState;
use crate::state::layout::Layout;
use crate::ui::main_window::MainWindow;

#[gpui::test]
fn the_footer_and_its_actions_stay_inside_the_overlay(cx: &mut TestAppContext) {
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let app = cx.new(|_| AppState::offline());
    let mut model = CutoverModel::default();
    model.begin_scan("/home/p/Ensemblr".into());
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    let chrome = Chrome::Linux {
        controls: WindowControls {
            fullscreen: true,
            maximize: true,
            minimize: true,
            window_menu: true,
        },
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let (_, cx) = cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx));
    cx.run_until_parked();

    let root = cx.debug_bounds("cutover-root").expect("the overlay");
    let footer = cx.debug_bounds("cutover-footer").expect("the footer");
    let actions = cx.debug_bounds("cutover-actions").expect("the actions");
    let bottom = |bounds: gpui::Bounds<gpui::Pixels>| bounds.origin.y + bounds.size.height;

    assert!(
        bottom(footer) <= bottom(root),
        "the footer stays in the body"
    );
    assert!(
        bottom(actions) <= bottom(footer),
        "the actions stay in the footer"
    );
}

/// Escape closes a cutover review with keyboard focus.
#[gpui::test]
fn dismiss_esc_closes_the_cutover_review(cx: &mut TestAppContext) {
    cx.update(|cx| {
        theme::init_with(Look::Ensemblr, cx);
        crate::command::keys::bind(cx);
    });
    let app = cx.new(|_| AppState::offline());
    let mut model = CutoverModel::default();
    model.begin_scan("/home/p/Ensemblr".into());
    app.update(cx, |app, cx| {
        app.set_cutover_fixture(model, cx);
        if app.view() != crate::model::View::Cutover {
            app.show(crate::model::View::Cutover, cx);
        }
    });
    let chrome = Chrome::Linux {
        controls: WindowControls::default(),
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let shown = app.clone();
    let (_, cx) =
        cx.add_window_view(|window, cx| MainWindow::new(shown, layout, chrome, window, cx));
    cx.run_until_parked();
    cx.update(gpui::Window::focus_next);
    cx.run_until_parked();
    assert!(
        cx.update(|window, cx| window.focused(cx).is_some()),
        "something has the keyboard"
    );

    let root = cx.debug_bounds("cutover-root").expect("the overlay");
    cx.simulate_click(root.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.dispatch_action(crate::command::Dismiss);
    cx.run_until_parked();
    assert_ne!(
        app.read_with(cx, |app, _| app.view()),
        crate::model::View::Cutover
    );
}

/// A review with `model` in a Main window.
fn opened(model: CutoverModel, cx: &mut TestAppContext) -> &mut gpui::VisualTestContext {
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    let chrome = Chrome::Linux {
        controls: WindowControls::default(),
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    let (_, cx) = cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx));
    cx.run_until_parked();
    cx
}

/// The close button is available while the review scans.
#[gpui::test]
fn close_stays_while_there_is_something_to_run(cx: &mut TestAppContext) {
    let mut scanning = CutoverModel::default();
    scanning.begin_scan("/home/p/Ensemblr".into());
    let cx = opened(scanning, cx);
    assert!(cx.debug_bounds("cutover-close").is_some());
}

/// A review whose plan, of nothing to move, is on screen and may run.
fn reviewed_nothing() -> CutoverModel {
    use ensemblr_core::cutover::{
        ConfigDigest, CutoverFacts, CutoverPath, CutoverPlaces, CutoverPlan,
    };
    let path = |path: &str| CutoverPath::from_path(std::path::Path::new(path)).unwrap();
    let plan = CutoverPlan::from_facts(CutoverFacts {
        places: CutoverPlaces {
            source_root: path("/home/p/Ensemblr"),
            source_config: path("/home/p/.config/ensemblr"),
            destination_root: path("/home/p/Ensemblr-release"),
            destination_config: path("/home/p/.config/ensemblr-release"),
            destination_data: path("/home/p/.local/share/ensemblr"),
        },
        root_identity: ensemblr_core::cutover::CutoverRootIdentity::default(),
        config_digest: ConfigDigest::of(b"nothing to move"),
        config: ensemblr_core::cutover::CutoverConfig::default(),
        projects: Vec::new(),
        workspaces: Vec::new(),
        sessions: Vec::new(),
        skips: Vec::new(),
        not_migrated: Vec::new(),
    })
    .unwrap();
    let mut model = CutoverModel::default();
    let request = model.begin_scan("/home/p/Ensemblr".into());
    assert!(model.finish_scan(request, Ok(plan)));
    model
}

#[gpui::test]
fn close_stays_once_nothing_is_left_to_run(cx: &mut TestAppContext) {
    let cx = opened(reviewed_nothing(), cx);
    assert!(
        cx.debug_bounds("cutover-close").is_some(),
        "Close shows in every state"
    );
}

#[gpui::test]
fn reopening_while_an_apply_runs_keeps_that_apply(cx: &mut TestAppContext) {
    use crate::model::cutover::CutoverStage;
    let mut model = reviewed_nothing();
    assert!(model.begin_apply().is_some());
    let app = cx.new(|_| AppState::offline());
    app.update(cx, |app, cx| app.set_cutover_fixture(model, cx));
    cx.update(|cx| crate::state::cutover::open(&app, cx));
    let stage = app.read_with(cx, |app, _| app.cutover().stage());
    assert_eq!(stage, CutoverStage::Applying);
}

#[gpui::test]
fn a_failed_apply_offers_check_again_beside_its_plan(cx: &mut TestAppContext) {
    use crate::model::cutover::CutoverProblem;
    let mut model = reviewed_nothing();
    let (request, _, _) = model.begin_apply().unwrap();
    let stale = CutoverProblem::Message("The plan changed.".to_owned());
    assert!(model.finish_apply(request, Err(stale)));
    assert!(model.plan().is_some());
    let cx = opened(model, cx);
    assert!(cx.debug_bounds("cutover-check-again").is_some());
}
