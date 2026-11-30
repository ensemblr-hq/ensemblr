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
    assert!(cx.debug_bounds("cutover-close").is_some());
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

/// The root always needs confirmation. Only an unfixed root offers another folder.
#[gpui::test]
fn a_suggested_root_requires_confirmation(cx: &mut TestAppContext) {
    for fixed in [false, true] {
        let mut model = CutoverModel::default();
        model.choose_root("/fixtures/Legacy Workspaces".into(), fixed, None);
        assert!(model.begin_apply().is_none());
        let window = opened(model, cx);
        assert!(window.debug_bounds("cutover-confirm-root").is_some());
        assert_eq!(window.debug_bounds("cutover-change-root").is_some(), !fixed);
        assert!(window.debug_bounds("cutover-run").is_none());
    }
}

/// The desktop claims only once a window exists and acknowledges the shown root step.
/// Apply sends the confirmed root and fingerprint even when the plan is empty.
#[gpui::test]
fn first_launch_opens_before_acknowledging_and_can_apply_an_empty_plan(cx: &mut TestAppContext) {
    use crate::state::fake_daemon::wait_until;
    let (_runtime, fake, app) = connected_cutover(true, cx);
    wait_until(cx, |cx| {
        app.read_with(cx, |app, _| app.cutover_connection().is_some())
    });
    assert_eq!(fake.requests("cutover"), [] as [serde_json::Value; 0]);
    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    assert_eq!(
        fake.requests("cutover").len(),
        1,
        "no acknowledgement before the first review frame"
    );
    settle(window, |_| fake.requests("cutover").len() == 2);
    assert_eq!(fake.requests("cutover")[0]["action"], "claim");
    assert_eq!(fake.requests("cutover")[1]["action"], "acknowledge");
    assert_eq!(fake.requests("cutover")[1]["token"], "fixture-token");
    click(window, "cutover-confirm-root");
    settle(window, |window| {
        window.debug_bounds("cutover-run").is_some()
    });
    click(window, "cutover-run");
    settle(window, |_| fake.requests("cutover").len() == 4);
    let requests = fake.requests("cutover");
    assert_eq!(requests[2]["action"], "review");
    assert_eq!(requests[2]["confirmed_root"], "/home/p/Ensemblr");
    assert_eq!(requests[3]["action"], "apply_review");
    assert_eq!(requests[3]["confirmed_root"], "/home/p/Ensemblr");
    assert_eq!(
        requests[3]["fingerprint"],
        reviewed_nothing()
            .reviewed_fingerprint()
            .unwrap()
            .to_string()
    );
    settle(window, |window| {
        app.read_with(window, |app, _| app.cutover().ran())
    });
}

/// Another window's claim leaves the Main window where it was.
#[gpui::test]
fn a_refused_claim_leaves_the_window_without_a_review(cx: &mut TestAppContext) {
    let (_runtime, fake, app) = connected_cutover(false, cx);
    let window = open_window(app, cx);
    settle(window, |_| fake.requests("cutover").len() == 1);
    assert_eq!(fake.requests("cutover")[0]["action"], "claim");
    assert!(window.debug_bounds("cutover-root").is_none());
}

/// A decline sends no request until the second, permanent-decline action.
#[gpui::test]
fn permanently_declining_requires_its_own_confirmation(cx: &mut TestAppContext) {
    let (_runtime, fake, app) = connected_cutover(true, cx);
    let window = open_window(app, cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    settle(window, |_| fake.requests("cutover").len() == 2);
    click(window, "cutover-decline");
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-decline").is_some()
    });
    assert_eq!(fake.requests("cutover").len(), 2);
    click(window, "cutover-confirm-decline");
    settle(window, |_| fake.requests("cutover").len() == 3);
    assert_eq!(fake.requests("cutover")[2]["action"], "decline");
    settle(window, |window| {
        window.debug_bounds("cutover-root").is_none()
    });
}

/// Connects an app to a fixture daemon which may deny the advertised claim.
fn connected_cutover(
    claimable: bool,
    cx: &mut TestAppContext,
) -> (
    tokio::runtime::Runtime,
    crate::state::fake_daemon::FakeDaemon,
    gpui::Entity<AppState>,
) {
    use crate::runtime::{self, Io};
    use crate::state::app::tests::places;
    use crate::state::fake_daemon::{FakeDaemon, done, subscribed};
    use serde_json::json;

    FakeDaemon::allow(cx);
    cx.update(|cx| theme::init_with(Look::Ensemblr, cx));
    let empty = reviewed_nothing();
    let plan = empty.plan().unwrap().clone();
    let fake = FakeDaemon::start_with_offer(true, move |request| match request["type"].as_str() {
        Some("subscribe_workspaces") => subscribed(&json!([]), &json!([])),
        Some("subscribe_config") => json!({"ok": {"type": "config_subscribed", "snapshot": {
            "revision": 0, "path": "/fixtures/settings.json", "file": {"state": "missing"},
            "values": [], "diagnostics": [], "root": {"path": "/home/p/Ensemblr", "source": "default"},
        }}}),
        Some("cutover") => cutover_answer(request, claimable, &plan),
        _ => done(),
    });
    let runtime = runtime::start().unwrap();
    let io = Io::new(runtime.handle().clone());
    let app = cx.new(|cx| AppState::connect(&io, places(fake.socket()), cx));
    (runtime, fake, app)
}

/// Answers only the wire operations used by the Main window test.
fn cutover_answer(
    request: &serde_json::Value,
    claimable: bool,
    plan: &ensemblr_core::cutover::CutoverPlan,
) -> serde_json::Value {
    use crate::state::fake_daemon::done;
    use serde_json::json;

    match request["action"].as_str() {
        Some("claim") => json!({"ok": {"type": "cutover", "result": "offer",
            "claim": claimable.then(|| json!({
                "token": "fixture-token", "offer": {"suggested_root": "/home/p/Ensemblr"}
            })),
        }}),
        Some("review") => json!({"ok": {"type": "cutover", "result": "plan", "plan": plan}}),
        Some("apply_review") => json!({"ok": {"type": "cutover", "result": "applied",
            "plan": plan, "adopted_projects": 0, "adopted_workspaces": 0, "adopted_sessions": 0
        }}),
        _ => done(),
    }
}

/// Opens a test Main window for the given app.
fn open_window(
    app: gpui::Entity<AppState>,
    cx: &mut TestAppContext,
) -> &mut gpui::VisualTestContext {
    let chrome = Chrome::Linux {
        controls: WindowControls::default(),
        decorated: true,
    };
    let layout = cx.new(|_| Layout::in_memory());
    cx.add_window_view(|window, cx| MainWindow::new(app, layout, chrome, window, cx))
        .1
}

/// Draws frames until the daemon or the view reaches the specified condition.
fn settle(
    cx: &mut gpui::VisualTestContext,
    mut done: impl FnMut(&mut gpui::VisualTestContext) -> bool,
) {
    let start = std::time::Instant::now();
    loop {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        cx.update(gpui::Window::simulate_next_frame);
        assert!(
            start.elapsed() < std::time::Duration::from_secs(10),
            "cutover did not settle"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// Clicks the center of the visible control with the given debug selector.
fn click(cx: &mut gpui::VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .expect("the cutover action is visible");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
}

/// A daemon restart while the review is visible keeps the current review open.
#[gpui::test]
fn reconnect_keeps_the_visible_review(cx: &mut TestAppContext) {
    let (_runtime, fake, app) = connected_cutover(true, cx);
    let window = open_window(app.clone(), cx);
    settle(window, |window| {
        window.debug_bounds("cutover-confirm-root").is_some()
    });
    settle(window, |_| fake.requests("cutover").len() == 2);
    let connected = app
        .read_with(window, |app, _| app.cutover_connection())
        .unwrap();
    fake.drop_connections();
    settle(window, |window| {
        app.read_with(window, |app, _| {
            app.cutover_connection()
                .is_some_and(|epoch| epoch != connected)
        })
    });
    window.update(gpui::Window::simulate_next_frame);
    assert!(window.debug_bounds("cutover-confirm-root").is_some());
    assert_eq!(fake.requests("cutover").len(), 2);
}

/// Replacing the root clears the fingerprint and requires explicit confirmation again.
#[gpui::test]
fn a_replaced_root_invalidates_the_review(_cx: &mut TestAppContext) {
    let mut model = reviewed_nothing();
    let (applying, root, _) = model.begin_apply().unwrap();
    assert!(model.begin_apply().is_none());
    model.choose_root(
        root,
        false,
        Some(crate::strings::cutover::ROOT_CHANGED.get().to_owned()),
    );
    assert!(!model.current(applying));
    assert!(model.reviewed_fingerprint().is_none());
    assert!(model.begin_apply().is_none());
}
